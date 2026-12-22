//! This end of `hooks/clawd-native-relay.js`: the lines it writes, and the connections it
//! carries where SSH's own forwarding is forbidden.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A line longer than this ends the connection: nothing we wrote makes one.
pub const MAX_LINE: usize = 4 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 64;
const THREAD_STACK: usize = 128 * 1024;
/// The app reads at once; one that does not is stuck.
const WRITE_LIMIT: Duration = Duration::from_secs(5);

/// What the relay tells.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// It started, and this is its clock.
    Hello { now_ms: u64 },
    /// The names of Codex's threads.
    Names(HashMap<String, String>),
    /// Lines of a session log of Codex, already without what was said and run.
    Log {
        file: String,
        first: bool,
        last: bool,
        now_ms: u64,
        lines: Vec<String>,
    },
}

impl Told {
    pub fn read(message: &Value) -> Option<Self> {
        let now_ms = message["now"].as_u64().unwrap_or_default();
        if message.get("hello").is_some() {
            return Some(Self::Hello { now_ms });
        }
        if let Some(names) = message["names"].as_object() {
            let names = (names.iter()).filter_map(|(id, name)| {
                Some((id.clone(), name.as_str()?.chars().take(512).collect()))
            });
            return Some(Self::Names(names.collect()));
        }
        let lines = message["lines"].as_array()?.iter();
        Some(Self::Log {
            file: message["log"].as_str()?.to_owned(),
            first: message["first"] == true,
            last: message["last"] == true,
            now_ms,
            lines: lines.filter_map(|it| Some(it.as_str()?.into())).collect(),
        })
    }
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let pairs = text.as_bytes().chunks(2);
    pairs
        .map(|pair| match pair {
            [a, b] => u8::try_from(digit(*a)? * 16 + digit(*b)?).ok(),
            _ => None,
        })
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

type Shared<W> = Arc<Mutex<W>>;

/// Connects each connection made there to the profile's way in here, and only to it.
pub struct Carrier<W> {
    port: u16,
    back: Shared<W>,
    open: Arc<Mutex<HashMap<u64, TcpStream>>>,
}

fn lock<T>(it: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    it.lock().unwrap_or_else(PoisonError::into_inner)
}

fn send(back: &Shared<impl Write>, message: &Value) -> bool {
    let mut back = lock(back);
    writeln!(back, "{message}")
        .and_then(|()| back.flush())
        .is_ok()
}

impl<W: Write + Send + 'static> Carrier<W> {
    /// `back` is the relay's input.
    pub fn new(port: u16, back: Shared<W>) -> Self {
        Self {
            port,
            back,
            open: Arc::default(),
        }
    }

    /// Whether the message was about a connection.
    pub fn take(&self, message: &Value) -> bool {
        if let Some(id) = message["open"].as_u64() {
            if !self.connect(id) {
                send(&self.back, &json!({ "end": id }));
            }
            return true;
        }
        if let Some(id) = message["data"].as_u64() {
            let bytes = message["hex"].as_str().and_then(from_hex);
            let stream = (lock(&self.open).get(&id)).and_then(|it| it.try_clone().ok());
            if let (Some(bytes), Some(mut stream)) = (bytes, stream)
                && stream.write_all(&bytes).is_err()
            {
                let _ = stream.shutdown(Shutdown::Both);
            }
            return true;
        }
        if let Some(id) = message["end"].as_u64() {
            if let Some(stream) = lock(&self.open).remove(&id) {
                let _ = stream.shutdown(Shutdown::Both);
            }
            return true;
        }
        false
    }

    fn connect(&self, id: u64) -> bool {
        if lock(&self.open).len() >= MAX_CONNECTIONS {
            return false;
        }
        let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)) else {
            return false;
        };
        let _ = stream.set_write_timeout(Some(WRITE_LIMIT));
        let Ok(mut answers) = stream.try_clone() else {
            return false;
        };
        lock(&self.open).insert(id, stream);
        let (back, open) = (self.back.clone(), self.open.clone());
        let started = std::thread::Builder::new()
            .name("relay".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let mut bytes = [0; 16 * 1024];
                while let Ok(count @ 1..) = answers.read(&mut bytes) {
                    if !send(
                        &back,
                        &json!({ "data": id, "hex": to_hex(&bytes[..count]) }),
                    ) {
                        break;
                    }
                }
                // Gone already when the other end closed it.
                if lock(&open).remove(&id).is_some() {
                    send(&back, &json!({ "end": id }));
                }
            });
        if started.is_err() {
            lock(&self.open).remove(&id);
        }
        started.is_ok()
    }
}

impl<W> Drop for Carrier<W> {
    fn drop(&mut self) {
        for (_, stream) in lock(&self.open).drain() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}
