//! The ntfy bridge, as the original's `scripts/ntfy-bridge.js`: subscribes to an ntfy topic and
//! forwards messages tagged `clawd-<state>` to the app's `/state` endpoint as a custom agent's
//! state. State only: permissions never travel this way.
//!
//! The topic is private, so it never reaches a log line, and a token goes only in the
//! `Authorization` header.

use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const STATES: [(&str, &str); 7] = [
    ("idle", "SessionStart"),
    ("thinking", "UserPromptSubmit"),
    ("working", "PreToolUse"),
    ("juggling", "SubagentStart"),
    ("error", "PostToolUseFailure"),
    ("attention", "Stop"),
    ("notification", "Notification"),
];
const RECENT_LIMIT: usize = 1024;
pub const DEFAULT_SERVER: &str = "https://ntfy.sh";
const MAX_LINE: usize = 64 * 1024;
/// ntfy sends a keepalive about every 45 s; twice that in silence means the link is dead.
pub const IDLE: Duration = Duration::from_secs(90);
const BACKOFF_START: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(30);

fn safe_token(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// `custom-<name>-<12 hex>`, as the original's `isCustomApplicationId`.
pub fn custom_id(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("custom-") else {
        return false;
    };
    let Some((name, hex)) = rest.rsplit_once('-') else {
        return false;
    };
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && hex.len() == 12
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn message_id(text: &str) -> bool {
    text.len() == 12 && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// One ntfy message as a `/state` body, or `None` when it is not for Clawd.
pub fn message_to_state(message: &Value, agent: &str) -> Option<Value> {
    if message["event"] != "message" {
        return None;
    }
    let tags = message["tags"].as_array()?;
    let (mut state, mut session, mut event) = (None, None, None);
    for tag in tags {
        let tag = match tag {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let Some(rest) = tag.strip_prefix("clawd-") else {
            continue;
        };
        if let Some(value) = rest.strip_prefix("session-") {
            if safe_token(value) {
                session = Some(value.to_owned());
            }
        } else if let Some(value) = rest.strip_prefix("event-") {
            if safe_token(value) {
                event = Some(value.to_owned());
            }
        } else if state.is_none() {
            state = STATES.iter().find(|(name, _)| *name == rest).copied();
        }
    }
    let (state, default_event) = state?;
    let session = session.unwrap_or_else(|| "ntfy".into());
    Some(json!({
        "agent_id": agent,
        "session_id": session,
        "session_title": session,
        "state": state,
        "event": event.as_deref().unwrap_or(default_event),
    }))
}

/// Splits a stream into lines; a line over 64 KiB is dropped through its newline.
#[derive(Default)]
pub struct Lines {
    buffer: Vec<u8>,
    dropping: bool,
}

impl Lines {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = chunk;
        loop {
            let end = rest.iter().position(|b| *b == b'\n');
            let piece = &rest[..end.unwrap_or(rest.len())];
            if !self.dropping {
                self.buffer.extend_from_slice(piece);
                if self.buffer.len() > MAX_LINE {
                    self.buffer.clear();
                    self.dropping = true;
                }
            }
            let Some(end) = end else {
                return out;
            };
            let line = String::from_utf8_lossy(&self.buffer).trim().to_owned();
            self.buffer.clear();
            self.dropping = false;
            if !line.is_empty() {
                out.push(line);
            }
            rest = &rest[end + 1..];
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub server: String,
    pub topic: String,
    pub agent: String,
    pub token: String,
    pub help: bool,
}

/// Arguments over the environment (`NTFY_SERVER`, `NTFY_TOPIC`, `CLAWD_AGENT_ID`, `NTFY_TOKEN`).
pub fn parse_args(args: &[String], env: impl Fn(&str) -> Option<String>) -> Options {
    let mut options = Options {
        server: env("NTFY_SERVER")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_SERVER.into()),
        topic: env("NTFY_TOPIC").unwrap_or_default(),
        agent: env("CLAWD_AGENT_ID").unwrap_or_default(),
        token: env("NTFY_TOKEN").unwrap_or_default(),
        help: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--server" => options.server = args.next().cloned().unwrap_or_default(),
            "--topic" => options.topic = args.next().cloned().unwrap_or_default(),
            "--agent-id" => options.agent = args.next().cloned().unwrap_or_default(),
            "--help" | "-h" => options.help = true,
            _ => {}
        }
    }
    options
}

/// Where the server is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    /// Without the trailing slash.
    pub path: String,
}

fn server(text: &str) -> Result<Server, &'static str> {
    let bad = "--server must be an http(s) URL";
    let (tls, rest) = if let Some(rest) = text.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = text.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err(bad);
    };
    if text.contains('?') || text.contains('#') {
        return Err("--server must not include a query or fragment");
    }
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    if authority.contains('@') {
        return Err("--server must not include credentials; use NTFY_TOKEN");
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !host.ends_with(']') || authority.starts_with('[') => {
            (host, port.parse::<u16>().map_err(|_| bad)?)
        }
        _ => (authority, if tls { 443 } else { 80 }),
    };
    let valid_host = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-[]:".contains(&b));
    if !valid_host || port == 0 {
        return Err(bad);
    }
    Ok(Server {
        tls,
        host: host.to_ascii_lowercase(),
        port,
        path: path.trim_end_matches('/').into(),
    })
}

/// Why the options cannot run, as the original's `validateOptions`.
pub fn validate(options: &Options) -> Result<Server, &'static str> {
    let topic_ok = (1..=64).contains(&options.topic.len())
        && (options.topic.bytes()).all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !topic_ok {
        return Err("a valid --topic is required");
    }
    if !custom_id(&options.agent) {
        return Err("--agent-id must be a registered custom agent ID from Settings");
    }
    server(&options.server)
}

/// The app's port from `~/.clawd-native/runtime.json`, when the app is running.
pub fn runtime_port(home: &Path) -> Option<u16> {
    let bytes = std::fs::read(home.join(".clawd-native/runtime.json")).ok()?;
    let runtime: Value = serde_json::from_slice(&bytes).ok()?;
    if runtime["app"] != "clawd-native" {
        return None;
    }
    let port = match &runtime["port"] {
        Value::Number(n) => n.as_u64()?,
        Value::String(s)
            if (1..=5).contains(&s.len())
                && !s.starts_with('0')
                && s.bytes().all(|b| b.is_ascii_digit()) =>
        {
            s.parse().ok()?
        }
        _ => return None,
    };
    u16::try_from(port).ok().filter(|p| *p > 0)
}

/// Posts a state to the app; the status, or 0 when it did not answer.
pub fn post_state(port: u16, body: &Value) -> u16 {
    let http = crate::http::Http::new();
    let url = format!("http://127.0.0.1:{port}/state");
    http.post_json(&url, &[], body, Duration::from_secs(3))
        .map_or(0, |reply| reply.status)
}

/// What a run needs besides its options; tests replace the parts.
pub struct Bridge<'a> {
    pub home: &'a Path,
    pub log: &'a dyn Fn(&str),
    pub forward: &'a dyn Fn(u16, &Value) -> u16,
    pub idle: Duration,
    pub stop: &'a AtomicBool,
}

trait Stream: Read + Write {}

/// The response's reader, its status, and whether it is chunked.
type Opened = (BufReader<Box<dyn Stream>>, u16, bool);
impl<T: Read + Write> Stream for T {}

/// Opens the subscription; the response's reader, its status, and whether it is chunked.
fn open(server: &Server, path: &str, token: &str, idle: Duration) -> std::io::Result<Opened> {
    use std::net::ToSocketAddrs;
    let address = (server.host.trim_matches(['[', ']']), server.port)
        .to_socket_addrs()?
        .next()
        .ok_or(std::io::ErrorKind::NotFound)?;
    let tcp = TcpStream::connect_timeout(&address, idle)?;
    tcp.set_read_timeout(Some(idle))?;
    tcp.set_write_timeout(Some(idle))?;
    let mut stream: Box<dyn Stream> = if server.tls {
        let connector = native_tls::TlsConnector::new().map_err(std::io::Error::other)?;
        Box::new(
            connector
                .connect(&server.host, tcp)
                .map_err(std::io::Error::other)?,
        )
    } else {
        Box::new(tcp)
    };
    let mut request = format!(
        "GET {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: clawd-native\r\nAccept: application/x-ndjson\r\nConnection: close\r\n",
        server.host
    );
    if !token.is_empty() {
        request.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes())?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let status = (line.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut chunked = false;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let header = line.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.trim().eq_ignore_ascii_case("transfer-encoding")
            && value.to_ascii_lowercase().contains("chunked")
        {
            chunked = true;
        }
    }
    Ok((reader, status, chunked))
}

/// Reads body bytes, undoing chunked encoding; `Ok(None)` at the end.
fn next_chunk(
    reader: &mut BufReader<Box<dyn Stream>>,
    chunked: bool,
    left: &mut usize,
) -> std::io::Result<Option<Vec<u8>>> {
    if !chunked {
        let mut buffer = vec![0; 8192];
        let n = reader.read(&mut buffer)?;
        buffer.truncate(n);
        return Ok((n > 0).then_some(buffer));
    }
    if *left == 0 {
        let mut size = String::new();
        loop {
            size.clear();
            if reader.read_line(&mut size)? == 0 {
                return Ok(None);
            }
            if !size.trim().is_empty() {
                break;
            }
        }
        let digits = size.trim().split(';').next().unwrap_or_default();
        *left = usize::from_str_radix(digits, 16).map_err(|_| std::io::ErrorKind::InvalidData)?;
        if *left == 0 {
            return Ok(None);
        }
    }
    let mut buffer = vec![0; (*left).min(8192)];
    let n = reader.read(&mut buffer)?;
    if n == 0 {
        return Ok(None);
    }
    buffer.truncate(n);
    *left -= n;
    Ok(Some(buffer))
}

struct Cursor {
    since: Option<String>,
    recent: VecDeque<String>,
    seen: HashSet<String>,
}

impl Bridge<'_> {
    fn consume(&self, line: &str, options: &Options, cursor: &mut Cursor, backoff: &mut Duration) {
        let Ok(message) = serde_json::from_str::<Value>(line) else {
            return;
        };
        // An `open` frame comes the moment the socket connects and proves nothing.
        if message["event"].as_str().is_some_and(|e| e != "open") {
            *backoff = BACKOFF_START;
        }
        let Some(id) = message["id"].as_str().filter(|id| message_id(id)) else {
            return;
        };
        if self.stop.load(Ordering::SeqCst) || message["event"] != "message" {
            return;
        }
        // A replay from the cursor's second never moves the cursor back.
        if !cursor.seen.insert(id.to_owned()) {
            return;
        }
        cursor.recent.push_back(id.to_owned());
        if cursor.recent.len() > RECENT_LIMIT
            && let Some(old) = cursor.recent.pop_front()
        {
            cursor.seen.remove(&old);
        }
        cursor.since = Some(id.to_owned());
        let Some(body) = message_to_state(&message, &options.agent) else {
            return;
        };
        let Some(port) = runtime_port(self.home) else {
            (self.log)("clawd is offline, dropping event");
            return;
        };
        let status = (self.forward)(port, &body);
        if self.stop.load(Ordering::SeqCst) {
            return;
        }
        if status != 200 {
            let status = if status == 0 {
                "no response".to_owned()
            } else {
                status.to_string()
            };
            (self.log)(&format!(
                "clawd /state returned {status} for {}",
                body["state"].as_str().unwrap_or_default()
            ));
        }
    }

    /// One subscription until it ends; why it ended, or `None` when stopped.
    fn stream_once(
        &self,
        options: &Options,
        server: &Server,
        cursor: &mut Cursor,
        backoff: &mut Duration,
    ) -> Option<String> {
        let seconds = self.idle.as_secs();
        let mut path = format!("{}/{}/json", server.path, options.topic);
        if let Some(since) = &cursor.since {
            path.push_str(&format!("?since={since}"));
        }
        let (mut reader, status, chunked) = match open(server, &path, &options.token, self.idle) {
            Ok(opened) => opened,
            Err(error) if is_timeout(&error) => {
                return self.stopped_or(format!(
                    "ntfy connect timed out after {seconds}s, retrying in {}ms",
                    backoff.as_millis()
                ));
            }
            Err(_) => {
                return self.stopped_or(format!(
                    "ntfy stream error, retrying in {}ms",
                    backoff.as_millis()
                ));
            }
        };
        if !(200..300).contains(&status) {
            return self.stopped_or(format!(
                "ntfy subscription returned {status}, retrying in {}ms",
                backoff.as_millis()
            ));
        }
        let mut lines = Lines::default();
        let mut left = 0;
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return None;
            }
            match next_chunk(&mut reader, chunked, &mut left) {
                Ok(Some(chunk)) => {
                    for line in lines.push(&chunk) {
                        self.consume(&line, options, cursor, backoff);
                    }
                }
                Ok(None) => {
                    return self.stopped_or(format!(
                        "ntfy stream ended, retrying in {}ms",
                        backoff.as_millis()
                    ));
                }
                Err(error) if is_timeout(&error) => {
                    return self.stopped_or(format!(
                        "ntfy stream idle for {seconds}s, retrying in {}ms",
                        backoff.as_millis()
                    ));
                }
                Err(_) => {
                    return self.stopped_or(format!(
                        "ntfy stream error, retrying in {}ms",
                        backoff.as_millis()
                    ));
                }
            }
        }
    }

    fn stopped_or(&self, reason: String) -> Option<String> {
        (!self.stop.load(Ordering::SeqCst)).then_some(reason)
    }

    /// Runs until stopped.
    pub fn run(&self, options: &Options) -> Result<(), &'static str> {
        let server = validate(options)?;
        let mut cursor = Cursor {
            since: None,
            recent: VecDeque::new(),
            seen: HashSet::new(),
        };
        let mut backoff = BACKOFF_START;
        while !self.stop.load(Ordering::SeqCst) {
            let reason = self.stream_once(options, &server, &mut cursor, &mut backoff);
            if self.stop.load(Ordering::SeqCst) {
                return Ok(());
            }
            if let Some(reason) = reason {
                (self.log)(&reason);
            }
            let until = Instant::now() + backoff;
            while Instant::now() < until && !self.stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20).min(backoff));
            }
            backoff = (backoff * 2).min(BACKOFF_MAX);
        }
        Ok(())
    }
}

fn is_timeout(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    )
}
