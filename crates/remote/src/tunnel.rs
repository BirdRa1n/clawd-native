//! Keeps one `ssh` running for a profile until it is dropped.

use crate::profile::Profile;
use crate::relay::{Carrier, MAX_LINE, Told};
use crate::ssh::{self, Reason};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// `ConnectTimeout` covers the connection; this also covers signing in.
const READY_LIMIT: Duration = Duration::from_secs(40);
const MAX_ERRORS: u64 = 8 * 1024;
const THREAD_STACK: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Connecting,
    Connected,
    /// It tries again after this time.
    Waiting(Reason, Duration),
    /// The owner has something to fix; it does not try again.
    Failed(Reason),
}

enum Message {
    Stop,
    /// Now, instead of at the end of the wait: the Mac woke up, or the network changed.
    Again,
    /// From the `ssh` with this number.
    Ready(u64),
    Ended(u64),
}

pub struct Tunnel {
    messages: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

/// What a tunnel runs.
pub struct Setup {
    /// `/usr/bin/ssh`, except in tests.
    pub program: PathBuf,
    pub profile: Profile,
    /// The ingress of this profile.
    pub local_port: u16,
    pub wait: fn(usize) -> Duration,
    /// What our program there tells, on a thread of the tunnel's.
    pub on_told: Arc<dyn Fn(Told) + Send + Sync>,
}

impl Tunnel {
    /// `on_state` runs on the tunnel's thread.
    pub fn start(setup: Setup, on_state: impl Fn(State) + Send + 'static) -> std::io::Result<Self> {
        let (messages, inbox) = channel();
        let back = messages.clone();
        let thread = std::thread::Builder::new()
            .name("tunnel".into())
            .stack_size(THREAD_STACK)
            .spawn(move || run(&setup, &inbox, &back, &on_state))?;
        Ok(Self {
            messages,
            thread: Some(thread),
        })
    }

    pub fn try_now(&self) {
        let _ = self.messages.send(Message::Again);
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.messages.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Ends the `ssh` it holds, whatever happens.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run(setup: &Setup, inbox: &Receiver<Message>, back: &Sender<Message>, on_state: &dyn Fn(State)) {
    let mut failures = 0;
    let mut has_worked = false;
    let mut number = 0;
    loop {
        number += 1;
        on_state(State::Connecting);
        let (reason, was_open) = match connect(setup, number, inbox, back, on_state) {
            Some(end) => end,
            None => return,
        };
        // One that worked starts the waits over.
        failures = if was_open { 0 } else { failures };
        has_worked |= was_open;
        // The other computer may hold the port of a lost connection for a while, and names are
        // not found without a network: once it worked, those fix themselves.
        let passes = has_worked && matches!(reason, Reason::PortTaken | Reason::UnknownHost);
        if reason.is_final() && !was_open && !passes {
            on_state(State::Failed(reason));
            loop {
                match inbox.recv() {
                    Ok(Message::Again) => break,
                    Ok(Message::Stop) | Err(_) => return,
                    Ok(_) => {}
                }
            }
            failures = 0;
            continue;
        }
        let wait = (setup.wait)(failures);
        failures += 1;
        on_state(State::Waiting(reason, wait));
        let until = std::time::Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(std::time::Instant::now());
            match inbox.recv_timeout(left) {
                Err(RecvTimeoutError::Timeout) | Ok(Message::Again) => break,
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(_) => {}
            }
        }
    }
}

/// Runs one `ssh` to its end. Gives why it ended and whether it had connected, or `None` when
/// the tunnel must stop.
fn connect(
    setup: &Setup,
    number: u64,
    inbox: &Receiver<Message>,
    back: &Sender<Message>,
    on_state: &dyn Fn(State),
) -> Option<(Reason, bool)> {
    let mut command = Command::new(&setup.program);
    agents::without_window(&mut command);
    let child = command
        .args(ssh::tunnel_arguments(&setup.profile, setup.local_port))
        // Its errors are read below.
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let Ok(child) = child else {
        return Some((Reason::Configuration, false));
    };
    // Dropped with it: its open input is what keeps the other end waiting.
    let mut running = Running(child);
    let (output, errors) = (running.0.stdout.take()?, running.0.stderr.take()?);
    // Held until the end: without it the other end stops.
    let input = Arc::new(Mutex::new(running.0.stdin.take()?));
    let carrier = (setup.profile.stdio).then(|| Carrier::new(setup.local_port, input.clone()));
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        let mut errors = errors;
        let _ = (&mut errors).take(MAX_ERRORS).read_to_end(&mut text);
        // Or `ssh` would stop at a full pipe.
        let _ = std::io::copy(&mut errors, &mut std::io::sink());
        String::from_utf8_lossy(&text).into_owned()
    });
    let back = back.clone();
    let on_told = setup.on_told.clone();
    std::thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut is_ready = false;
        let mut line = Vec::new();
        loop {
            line.clear();
            match (&mut output)
                .take(MAX_LINE as u64)
                .read_until(b'\n', &mut line)
            {
                Ok(1..) if line.ends_with(b"\n") => {}
                _ => break,
            }
            // A host may greet first.
            if !is_ready {
                if line.trim_ascii() == ssh::READY.as_bytes() {
                    is_ready = true;
                    let _ = back.send(Message::Ready(number));
                }
                continue;
            }
            let Ok(message) = serde_json::from_slice::<serde_json::Value>(&line) else {
                continue;
            };
            if carrier.as_ref().is_some_and(|it| it.take(&message)) {
                continue;
            }
            if let Some(told) = Told::read(&message) {
                on_told(told);
            }
        }
        let _ = back.send(Message::Ended(number));
    });

    let mut is_open = false;
    let started = std::time::Instant::now();
    loop {
        let message = if is_open {
            inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            inbox.recv_timeout(READY_LIMIT.saturating_sub(started.elapsed()))
        };
        match message {
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return None,
            Ok(Message::Ready(from)) if from == number && !is_open => {
                is_open = true;
                on_state(State::Connected);
            }
            Ok(Message::Ended(from)) if from == number => break,
            Err(RecvTimeoutError::Timeout) => break,
            Ok(_) => {}
        }
    }
    drop(running);
    drop(input);
    let errors = errors.join().unwrap_or_default();
    Some((ssh::reason(&errors), is_open))
}
