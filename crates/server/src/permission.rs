//! Holding a permission request until the app answers it, lets it go, or the agent hangs up.

use clawd_core::permission::Request;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// Claude Code waits 600 seconds for the hook the original installs; a little longer here, so it
/// is always Claude Code that gives up first.
const MAX_WAIT: Duration = Duration::from_secs(610);
/// How often a closed connection is noticed.
const WATCH: Duration = Duration::from_millis(250);

static NEXT: AtomicU64 = AtomicU64::new(1);

/// What the server tells the app about permission requests.
#[derive(Debug)]
pub enum Permission {
    Asked(Box<Asked>),
    /// The agent stopped waiting: the request with this id needs no answer any more.
    Withdrawn(u64),
}

/// A request waiting for the app.
#[derive(Debug)]
pub struct Asked {
    pub id: u64,
    pub request: Request,
    pub reply: Reply,
}

/// The way back to the waiting agent. Dropping it is [`Reply::leave`].
#[derive(Debug)]
pub struct Reply(Sender<Option<String>>);

impl Reply {
    /// Sends this body back. Does nothing if the agent has gone.
    pub fn answer(self, body: String) {
        let _ = self.0.send(Some(body));
    }

    /// Closes the connection without an answer: the agent decides by itself.
    pub fn leave(self) {
        let _ = self.0.send(None);
    }
}

/// An id for a bubble that no server request waits for, never used by one.
pub fn next_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn ask(request: Request) -> (Asked, Receiver<Option<String>>) {
    let (send, receive) = channel();
    let id = next_id();
    let asked = Asked {
        id,
        request,
        reply: Reply(send),
    };
    (asked, receive)
}

pub(crate) enum Waited {
    Answer(String),
    /// The app let it go.
    Left,
    /// The agent hung up, or waited too long.
    Withdrawn,
}

pub(crate) fn wait(stream: &TcpStream, answers: &Receiver<Option<String>>) -> Waited {
    let started = Instant::now();
    loop {
        match answers.recv_timeout(WATCH) {
            Ok(Some(body)) => return Waited::Answer(body),
            Ok(None) | Err(RecvTimeoutError::Disconnected) => return Waited::Left,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if closed(stream) || started.elapsed() > MAX_WAIT {
            return Waited::Withdrawn;
        }
    }
}

/// Whether the other side closed the connection; any doubt is "open".
fn closed(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return false;
    }
    let peeked = stream.peek(&mut [0; 1]);
    let _ = stream.set_nonblocking(false);
    match peeked {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => !matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted),
    }
}
