//! The phone's LAN server, as the original's `mobile-preview-server.js` and
//! `reference/upstream-docs/mobile-protocol-v1.md`: the page under `/mobile/`, and a WebSocket at
//! `/ws` that only shows. Nothing a phone sends can decide, answer or change anything.
//!
//! It listens on every interface without TLS, as the original: Settings says so.

use super::pwa;
use super::store::{Refused, Store, hash, now_ms, valid_cid};
use crate::Lang;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::protocol::{CloseFrame, Role, WebSocketConfig, frame::coding::CloseCode};
use tungstenite::{Message, WebSocket};

pub const DEFAULT_PORT: u16 = 23334;
const PORTS: u16 = 5;
const MAX_CLIENTS: usize = 10;
const MAX_PAIRING: usize = 4;
const RATE_WINDOW: Duration = Duration::from_secs(60);
const RATE_MAX: u32 = 60;
const PAIR_FAILURES: usize = 20;
const PAIR_FAILURE_WINDOW_MS: u64 = 10 * 60 * 1000;
const MAX_HEAD: usize = 8 * 1024;
const MAX_CONNECTIONS: usize = 32;
const TICK: Duration = Duration::from_millis(100);

pub struct Options {
    /// `mobile-devices.json` in the app's own folder.
    pub devices: PathBuf,
    /// The first port tried; the next four follow.
    pub port: u16,
    pub lang: Lang,
    pub rotation: Duration,
    pub heartbeat: Duration,
    pub client_timeout: Duration,
    pub pair_timeout: Duration,
}

impl Options {
    pub fn new(devices: PathBuf, lang: Lang) -> Self {
        Self {
            devices,
            port: DEFAULT_PORT,
            lang,
            rotation: Duration::from_secs(24 * 60 * 60),
            heartbeat: Duration::from_secs(30),
            client_timeout: Duration::from_secs(90),
            pair_timeout: Duration::from_secs(60),
        }
    }
}

/// What Settings shows for pairing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub port: u16,
    pub lan_ip: String,
    pub pair_url: String,
    /// `K7Q2-9MXA`.
    pub pair_code: String,
    pub pair_expires_at: u64,
}

/// One session as the phone sees it: no prompts, tool input, paths or output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub session_id: String,
    pub agent_id: String,
    pub title: String,
    /// The folder's last part only.
    pub basename: String,
    pub state: String,
    pub updated_at: u64,
    /// Up to ten `(event, at, state)`.
    pub recent: Vec<(String, u64, String)>,
}

impl Preview {
    fn json(&self) -> Value {
        let none = |s: &str| if s.is_empty() { Value::Null } else { s.into() };
        let recent: Vec<Value> = (self.recent.iter().rev().take(10).rev())
            .map(|(event, at, state)| json!({"event": event, "at": at, "state": state}))
            .collect();
        json!({
            "sessionId": self.session_id,
            "agentId": none(&self.agent_id),
            "title": none(&self.title),
            "basename": none(&self.basename),
            "state": if self.state.is_empty() { "idle" } else { &self.state },
            "updatedAt": if self.updated_at == 0 { Value::Null } else { self.updated_at.into() },
            "recentEvents": recent,
        })
    }
}

/// One waiting permission as the phone sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// 32 random hex digits, not the app's own id.
    pub request_id: String,
    pub agent_id: String,
    pub tool_name: String,
    /// Already redacted.
    pub summary: String,
    pub folder: String,
    pub presented_at: u64,
}

impl Shown {
    fn json(&self) -> Value {
        json!({"requestId": self.request_id, "agentId": self.agent_id, "toolName": self.tool_name,
            "summary": self.summary, "folder": self.folder, "presentedAt": self.presented_at})
    }
}

/// A fresh random id for [`Shown::request_id`].
pub fn request_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn message(kind: &str, fields: Value) -> String {
    let mut out = json!({"version": "v1", "type": kind, "timestamp": now_ms()});
    for (key, value) in fields.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out.to_string()
}

enum Out {
    Text(String),
    Close(u16, &'static str),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Data,
    Pair,
}

struct Client {
    id: u64,
    kind: Kind,
    device: Option<String>,
    token_hash: String,
    proto2: bool,
    sent_gen: Option<u64>,
    out: Sender<Out>,
}

struct Hub {
    store: Store,
    clients: Vec<Client>,
    sessions: BTreeMap<String, Value>,
    enabled: bool,
    permissions: Vec<Shown>,
    failures: HashMap<IpAddr, Vec<u64>>,
}

impl Hub {
    fn broadcast(&self, text: &str) -> usize {
        let mut sent = 0;
        for client in self.clients.iter().filter(|c| c.kind == Kind::Data) {
            if client.out.send(Out::Text(text.into())).is_ok() {
                sent += 1;
            }
        }
        sent
    }

    fn close(&mut self, which: impl Fn(&Client) -> bool, code: u16, reason: &'static str) {
        self.clients.retain(|client| {
            if which(client) {
                let _ = client.out.send(Out::Close(code, reason));
                false
            } else {
                true
            }
        });
    }

    fn permission_snapshot(&self) -> String {
        let records: Vec<Value> = if self.enabled {
            self.permissions.iter().map(Shown::json).collect()
        } else {
            Vec::new()
        };
        message(
            "permission_snapshot",
            json!({"feature": {"supported": true, "enabled": self.enabled}, "permissions": records}),
        )
    }

    fn snapshot(&self) -> String {
        message(
            "snapshot",
            json!({"features": {"permissionPreview": {"supported": true, "enabled": self.enabled}},
                "sessions": self.sessions}),
        )
    }

    /// Offers a device its next token once per generation.
    fn rotate(&mut self, client: u64, every: Duration) {
        let Some(at) = self.clients.iter().position(|c| c.id == client) else {
            return;
        };
        let (Some(device), true) = (self.clients[at].device.clone(), self.clients[at].proto2)
        else {
            return;
        };
        let Some((generation, token)) = self.store.rotation(&device, every.as_millis() as u64)
        else {
            return;
        };
        let client = &mut self.clients[at];
        if client.sent_gen == Some(generation) {
            return;
        }
        let text = message(
            "token_rotate",
            json!({"deviceId": device, "gen": generation, "newToken": token}),
        );
        if client.out.send(Out::Text(text)).is_ok() {
            client.sent_gen = Some(generation);
        }
    }
}

struct Shared {
    hub: Mutex<Hub>,
    options: Options,
    port: u16,
    stop: AtomicBool,
    next_id: AtomicU64,
    connections: AtomicU64,
}

/// Runs until dropped.
pub struct Phone {
    shared: Arc<Shared>,
}

/// The address a phone on the same network would use.
pub fn lan_ip() -> String {
    // Connecting a UDP socket sends nothing; it only picks the outgoing interface.
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("192.0.2.1:9")?;
            socket.local_addr()
        })
        .map(|address| address.ip())
        .ok()
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        .map_or_else(|| "127.0.0.1".into(), |ip| ip.to_string())
}

impl Phone {
    pub fn start(options: Options) -> std::io::Result<Self> {
        let mut bound = None;
        let mut last = None;
        for port in options.port..options.port.saturating_add(PORTS) {
            match TcpListener::bind(("0.0.0.0", port)) {
                Ok(listener) => {
                    bound = Some(listener);
                    break;
                }
                Err(error) => last = Some(error),
            }
        }
        let listener = bound.ok_or_else(|| last.unwrap_or_else(|| ErrorKind::AddrInUse.into()))?;
        let port = listener.local_addr()?.port();
        let store = Store::open(&options.devices, now_ms);
        let shared = Arc::new(Shared {
            hub: Mutex::new(Hub {
                store,
                clients: Vec::new(),
                sessions: BTreeMap::new(),
                enabled: false,
                permissions: Vec::new(),
                failures: HashMap::new(),
            }),
            options,
            port,
            stop: AtomicBool::new(false),
            next_id: AtomicU64::new(1),
            connections: AtomicU64::new(0),
        });
        let accept = shared.clone();
        std::thread::Builder::new()
            .name("phone".into())
            .spawn(move || accept_loop(&accept, &listener))?;
        Ok(Self { shared })
    }

    pub fn port(&self) -> u16 {
        self.shared.port
    }

    pub fn info(&self) -> Info {
        let pairing = self.shared.hub.lock().unwrap().store.pairing();
        let lan_ip = lan_ip();
        let display = format!("{}-{}", &pairing.code[..4], &pairing.code[4..]);
        Info {
            port: self.shared.port,
            pair_url: format!(
                "http://{lan_ip}:{}/mobile/?pair={}",
                self.shared.port, pairing.code
            ),
            lan_ip,
            pair_code: display,
            pair_expires_at: pairing.expires_at,
        }
    }

    pub fn refresh_pairing(&self) -> std::io::Result<()> {
        self.shared
            .hub
            .lock()
            .unwrap()
            .store
            .refresh_pairing()
            .map(|_| ())
    }

    pub fn devices(&self) -> Vec<super::store::Listed> {
        self.shared.hub.lock().unwrap().store.devices()
    }

    /// Forgets one device and closes its connections.
    pub fn revoke(&self, id: &str) -> std::io::Result<()> {
        let mut hub = self.shared.hub.lock().unwrap();
        if hub.store.revoke(id)? {
            hub.close(|c| c.device.as_deref() == Some(id), 1008, "device-revoked");
        }
        Ok(())
    }

    /// Forgets every device, shows a new code, and closes every connection.
    pub fn reset(&self) -> std::io::Result<()> {
        let mut hub = self.shared.hub.lock().unwrap();
        hub.store.reset()?;
        hub.close(|_| true, 1008, "access-reset");
        Ok(())
    }

    /// The sessions now; phones get what changed.
    pub fn sessions(&self, sessions: &[Preview]) {
        let mut hub = self.shared.hub.lock().unwrap();
        let now: BTreeMap<String, Value> = (sessions.iter())
            .map(|s| (s.session_id.clone(), s.json()))
            .collect();
        for (id, data) in &now {
            if hub.sessions.get(id) != Some(data) {
                hub.broadcast(&message("state", json!({"sessionId": id, "data": data})));
            }
        }
        let gone: Vec<String> = (hub.sessions.keys())
            .filter(|id| !now.contains_key(*id))
            .cloned()
            .collect();
        for id in gone {
            hub.broadcast(&message("session_deleted", json!({"sessionId": id})));
        }
        hub.sessions = now;
    }

    /// Turns permission preview on or off. Turning it on reconnects every phone, so each gets
    /// snapshots made under the new consent.
    pub fn set_permissions_shown(&self, enabled: bool) {
        let mut hub = self.shared.hub.lock().unwrap();
        if hub.enabled == enabled {
            return;
        }
        hub.enabled = enabled;
        if enabled {
            hub.close(|_| true, 4001, "Permission preview consent changed");
        } else {
            let snapshot = hub.permission_snapshot();
            hub.broadcast(&snapshot);
        }
    }

    pub fn permission_shown(&self, shown: Shown) {
        let mut hub = self.shared.hub.lock().unwrap();
        hub.permissions.retain(|p| p.request_id != shown.request_id);
        let text = message("permission_request", json!({"permission": shown.json()}));
        hub.permissions.push(shown);
        if hub.enabled {
            hub.broadcast(&text);
        }
    }

    /// `reason`: resolved, timeout, agent_gone, handed_to_terminal, suppressed or cancelled.
    pub fn permission_gone(&self, request_id: &str, reason: &str, decided: bool) {
        let mut hub = self.shared.hub.lock().unwrap();
        let before = hub.permissions.len();
        hub.permissions.retain(|p| p.request_id != request_id);
        if hub.enabled && hub.permissions.len() != before {
            hub.broadcast(&message(
                "permission_dismissed",
                json!({"requestId": request_id, "reason": reason, "decided": decided}),
            ));
        }
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared
            .hub
            .lock()
            .unwrap()
            .close(|_| true, 1001, "Server shutting down");
        // Wakes the accept loop.
        let _ = TcpStream::connect(("127.0.0.1", self.shared.port));
    }
}

fn accept_loop(shared: &Arc<Shared>, listener: &TcpListener) {
    for stream in listener.incoming() {
        if shared.stop.load(Ordering::SeqCst) {
            return;
        }
        let Ok(stream) = stream else { continue };
        if shared.connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS as u64 {
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        }
        shared.connections.fetch_add(1, Ordering::SeqCst);
        let shared = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("phone-client".into())
            .stack_size(256 * 1024)
            .spawn(move || {
                connection(&shared, stream);
                shared.connections.fetch_sub(1, Ordering::SeqCst);
            });
        if spawned.is_err() {
            continue;
        }
    }
}

struct Request {
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                (Some(high), Some(low)) => {
                    out.push(high << 4 | low);
                    i += 2;
                }
                _ => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut reader = BufReader::new(stream.try_clone().ok()?.take(MAX_HEAD as u64));
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    let target = parts.next()?.to_owned();
    let mut headers = HashMap::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let header = line.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let query = (query.split('&'))
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            (!k.is_empty()).then(|| (decode(k), decode(v)))
        })
        .collect();
    Some(Request {
        path: path.to_owned(),
        query,
        headers,
    })
}

fn respond(stream: &mut TcpStream, status: &str, headers: &[(&str, &str)], body: &[u8]) {
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n",
        body.len()
    );
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn connection(shared: &Arc<Shared>, mut stream: TcpStream) {
    let Some(request) = read_request(&mut stream) else {
        respond(&mut stream, "400 Bad Request", &[], b"");
        return;
    };
    let upgrade =
        (request.headers.get("upgrade")).is_some_and(|u| u.eq_ignore_ascii_case("websocket"));
    if request.path == "/ws" && upgrade {
        websocket(shared, stream, &request);
        return;
    }
    match request.path.as_str() {
        "/api/connection-info" => {
            let body = json!({"status": "ok", "port": shared.port, "lanIp": lan_ip()}).to_string();
            respond(
                &mut stream,
                "200 OK",
                &[
                    ("Content-Type", "application/json"),
                    ("Cache-Control", "no-cache"),
                ],
                body.as_bytes(),
            );
        }
        "/" => respond(&mut stream, "302 Found", &[("Location", "/mobile/")], b""),
        path => match pwa::file(path, shared.options.lang) {
            Some((kind, body)) => {
                let cache = if kind.starts_with("text/html") {
                    "no-cache"
                } else {
                    "public, max-age=3600"
                };
                respond(
                    &mut stream,
                    "200 OK",
                    &[("Content-Type", kind), ("Cache-Control", cache)],
                    &body,
                );
            }
            None => respond(&mut stream, "404 Not Found", &[], b""),
        },
    }
}

fn close(socket: &mut WebSocket<TcpStream>, code: u16, reason: &'static str) {
    let _ = socket.close(Some(CloseFrame {
        code: CloseCode::from(code),
        reason: reason.into(),
    }));
    // Lets the close frame go out before the socket drops.
    let until = Instant::now() + Duration::from_millis(500);
    while Instant::now() < until {
        match socket.read() {
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                let _ = socket.flush();
            }
            Err(_) => return,
        }
    }
}

fn websocket(shared: &Arc<Shared>, mut stream: TcpStream, request: &Request) {
    let Some(key) = request.headers.get("sec-websocket-key") else {
        respond(&mut stream, "400 Bad Request", &[], b"");
        return;
    };
    let accept = tungstenite::handshake::derive_accept_key(key.as_bytes());
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let ip = stream.peer_addr().map(|a| a.ip()).ok();
    let _ = stream.set_read_timeout(Some(TICK));
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(4096);
    config.max_frame_size = Some(4096);
    let mut socket = WebSocket::from_raw_socket(stream, Role::Server, Some(config));
    let (out, inbox) = channel();
    let id = shared.next_id.fetch_add(1, Ordering::SeqCst);
    let q = |name: &str| request.query.get(name).cloned().unwrap_or_default();
    let proto2 = q("proto") == "2";
    let pwa_mode = q("mode") == "pwa";
    let agent = request
        .headers
        .get("user-agent")
        .cloned()
        .unwrap_or_default();
    let kind = {
        let mut hub = shared.hub.lock().unwrap();
        if shared.stop.load(Ordering::SeqCst) {
            drop(hub);
            close(&mut socket, 1001, "Server shutting down");
            return;
        }
        let refused = if request.query.contains_key("pair") {
            pair(
                shared,
                &mut hub,
                id,
                &q("pair"),
                &q("cid"),
                proto2,
                &agent,
                pwa_mode,
                ip,
                out,
            )
        } else {
            data(shared, &mut hub, id, &q("token"), proto2, out)
        };
        if let Err((code, reason)) = refused {
            drop(hub);
            close(&mut socket, code, reason);
            return;
        }
        if request.query.contains_key("pair") {
            Kind::Pair
        } else {
            Kind::Data
        }
    };
    serve(shared, &mut socket, id, kind, &inbox);
    let mut hub = shared.hub.lock().unwrap();
    hub.clients.retain(|c| c.id != id);
}

type Refusal = (u16, &'static str);

#[allow(clippy::too_many_arguments)]
fn pair(
    shared: &Shared,
    hub: &mut Hub,
    id: u64,
    code: &str,
    cid: &str,
    proto2: bool,
    agent: &str,
    pwa_mode: bool,
    ip: Option<IpAddr>,
    out: Sender<Out>,
) -> Result<(), Refusal> {
    if !proto2 || !valid_cid(cid) {
        return Err((4004, "pair-rejected"));
    }
    let pairing = hub.clients.iter().filter(|c| c.kind == Kind::Pair).count();
    if pairing >= MAX_PAIRING {
        return Err((4003, "retry-later"));
    }
    let now = now_ms();
    if let Some(ip) = ip {
        for times in hub.failures.values_mut() {
            times.retain(|t| *t + PAIR_FAILURE_WINDOW_MS > now);
        }
        hub.failures.retain(|_, times| !times.is_empty());
        if hub
            .failures
            .get(&ip)
            .is_some_and(|t| t.len() >= PAIR_FAILURES)
        {
            return Err((4003, "retry-later"));
        }
    }
    let device = match hub.store.claim(code, cid, agent, pwa_mode) {
        Ok(device) => device,
        Err(Refused::Rejected) => {
            if let Some(ip) = ip {
                hub.failures.entry(ip).or_default().push(now);
            }
            return Err((4004, "pair-rejected"));
        }
        Err(Refused::Full) => return Err((4005, "device-limit")),
        Err(Refused::RetryLater) => return Err((4003, "retry-later")),
    };
    hub.clients.push(Client {
        id,
        kind: Kind::Pair,
        device: Some(device.id.clone()),
        token_hash: String::new(),
        proto2: true,
        sent_gen: None,
        out,
    });
    hub.rotate(id, shared.options.rotation);
    Ok(())
}

fn data(
    shared: &Shared,
    hub: &mut Hub,
    id: u64,
    token: &str,
    proto2: bool,
    out: Sender<Out>,
) -> Result<(), Refusal> {
    let (device, promoted) = match hub.store.authenticate(token) {
        Ok(Some(found)) => found,
        Ok(None) => return Err((1008, "invalid-token")),
        Err(_) => return Err((4003, "retry-later")),
    };
    let token_hash = hash(token);
    if promoted {
        let device_id = device.id.clone();
        let current = token_hash.clone();
        hub.close(
            |c| {
                c.kind == Kind::Data
                    && c.device.as_deref() == Some(&device_id)
                    && c.proto2
                    && c.token_hash != current
            },
            4002,
            "token-rotated",
        );
        // The pairing socket's work is done.
        hub.close(
            |c| c.kind == Kind::Pair && c.device.as_deref() == Some(&device_id),
            1000,
            "paired",
        );
    }
    if hub.clients.iter().filter(|c| c.kind == Kind::Data).count() >= MAX_CLIENTS {
        return Err((1013, "server-busy"));
    }
    hub.store.seen(&device.id);
    // Both snapshots go first, before anything broadcast later.
    let _ = out.send(Out::Text(hub.snapshot()));
    let _ = out.send(Out::Text(hub.permission_snapshot()));
    hub.clients.push(Client {
        id,
        kind: Kind::Data,
        device: Some(device.id),
        token_hash,
        proto2,
        sent_gen: None,
        out,
    });
    hub.rotate(id, shared.options.rotation);
    Ok(())
}

fn serve(
    shared: &Shared,
    socket: &mut WebSocket<TcpStream>,
    id: u64,
    kind: Kind,
    inbox: &Receiver<Out>,
) {
    let started = Instant::now();
    let mut last_pong = Instant::now();
    let mut next_ping = Instant::now() + shared.options.heartbeat;
    let (mut window, mut count) = (Instant::now(), 0u32);
    loop {
        while let Ok(out) = inbox.try_recv() {
            match out {
                Out::Text(text) => {
                    if socket.send(Message::Text(text.into())).is_err() {
                        return;
                    }
                }
                Out::Close(code, reason) => return close(socket, code, reason),
            }
        }
        if shared.stop.load(Ordering::SeqCst) {
            return close(socket, 1001, "Server shutting down");
        }
        if kind == Kind::Pair && started.elapsed() >= shared.options.pair_timeout {
            shared.hub.lock().unwrap().clients.retain(|c| c.id != id);
            return close(socket, 1000, "");
        }
        if Instant::now() >= next_ping {
            if last_pong.elapsed() > shared.options.client_timeout {
                return;
            }
            if socket.send(Message::Ping(Vec::new().into())).is_err() {
                return;
            }
            if kind == Kind::Data {
                shared
                    .hub
                    .lock()
                    .unwrap()
                    .rotate(id, shared.options.rotation);
            }
            next_ping = Instant::now() + shared.options.heartbeat;
        }
        match socket.read() {
            Ok(Message::Pong(_)) => {
                last_pong = Instant::now();
                let mut hub = shared.hub.lock().unwrap();
                let device = hub
                    .clients
                    .iter()
                    .find(|c| c.id == id)
                    .and_then(|c| c.device.clone());
                if let Some(device) = device {
                    hub.store.seen(&device);
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(Message::Text(_) | Message::Binary(_)) => {
                if window.elapsed() > RATE_WINDOW {
                    (window, count) = (Instant::now(), 0);
                }
                count += 1;
                if count > RATE_MAX {
                    shared.hub.lock().unwrap().clients.retain(|c| c.id != id);
                    return close(socket, 4003, "rate-limit");
                }
                // `token_rotate_ack` is only informational; everything else is ignored.
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(tungstenite::Error::Capacity(_)) => {
                shared.hub.lock().unwrap().clients.retain(|c| c.id != id);
                return close(socket, 1009, "too-large");
            }
            Err(_) => return,
        }
    }
}
