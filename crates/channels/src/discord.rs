//! Discord Rich Presence, as the original's `discord-presence-settings.js` and
//! `discord-presence-rpc.js`: the busiest session's agent and a coarse state (the project's
//! folder name only with its own consent), sent over Discord's local IPC socket. Offline Discord
//! is normal: it retries quietly.
//!
//! This app hosts no art, so the images are asset keys (`clawd`, and `clawd-<state>` for the
//! mirror) the owner uploads to their own Discord application; there is no built-in application.

use crate::discord_socket::Socket;
use serde_json::{Map, Value, json};
use std::io::{ErrorKind, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const OP_HANDSHAKE: i32 = 0;
pub const OP_FRAME: i32 = 1;
pub const OP_CLOSE: i32 = 2;
pub const OP_PING: i32 = 3;
pub const OP_PONG: i32 = 4;
/// Discord drops an activity whose text is longer.
const FIELD_MAX: usize = 128;

// ── Settings ──

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub application_id: String,
    pub show_project: bool,
    pub mirror: bool,
}

pub fn defaults() -> Value {
    json!({"enabled": false, "applicationId": "", "privacyShowProject": false, "mirrorPetAnimation": false})
}

fn digits(text: &str) -> String {
    text.trim()
        .chars()
        .filter(char::is_ascii_digit)
        .take(32)
        .collect()
}

pub fn normalize(value: &Value) -> Value {
    let Some(object) = value.as_object() else {
        return defaults();
    };
    let id = object
        .get("applicationId")
        .and_then(Value::as_str)
        .map(digits);
    json!({
        "enabled": object.get("enabled") == Some(&Value::Bool(true)),
        "applicationId": id.unwrap_or_default(),
        "privacyShowProject": object.get("privacyShowProject") == Some(&Value::Bool(true)),
        "mirrorPetAnimation": object.get("mirrorPetAnimation") == Some(&Value::Bool(true)),
    })
}

/// A Discord application id: 17 to 20 digits, or empty while not set.
pub fn validate(value: &Value) -> Result<(), &'static str> {
    let id = normalize(value)["applicationId"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if id.is_empty() || (17..=20).contains(&id.len()) {
        Ok(())
    } else {
        Err("Discord Application ID must be a 17-20 digit snowflake")
    }
}

pub fn settings(value: &Value) -> Settings {
    let value = normalize(value);
    let object: &Map<String, Value> = value.as_object().expect("normalized");
    let on = |key: &str| object.get(key) == Some(&Value::Bool(true));
    Settings {
        enabled: on("enabled"),
        application_id: value["applicationId"]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
        show_project: on("privacyShowProject"),
        mirror: on("mirrorPetAnimation"),
    }
}

/// Why presence cannot run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotReady {
    Disabled,
    NoAppId,
}

pub fn readiness(value: &Value) -> Result<Settings, NotReady> {
    let settings = settings(value);
    if !settings.enabled {
        Err(NotReady::Disabled)
    } else if settings.application_id.is_empty() || validate(value).is_err() {
        Err(NotReady::NoAppId)
    } else {
        Ok(settings)
    }
}

// ── Activity ──

/// What presence may read of a session: nothing else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub state: String,
    /// `done` or `interrupted`, when the session shows one.
    pub badge: String,
    pub completion_ack: bool,
    pub agent_id: String,
    /// The agent's display name, empty when unknown.
    pub agent_name: String,
    /// The folder as the app would show it; empty when hidden.
    pub folder: String,
    pub headless: bool,
    pub hidden: bool,
}

fn base(state: &str) -> &str {
    state.strip_prefix("mini-").unwrap_or(state)
}

/// The four states presence always used: juggling and the rest stay `working`.
pub fn coarse(state: &str) -> &'static str {
    match base(state) {
        "thinking" => "thinking",
        "working" | "executing" | "juggling" | "carrying" | "sweeping" => "working",
        "notification" | "attention" | "error" => "waiting",
        _ => "idle",
    }
}

/// The finer state the mirrored image follows.
pub fn image_state(session: Option<&Seen>) -> &'static str {
    let Some(session) = session else {
        return "idle";
    };
    match base(&session.state) {
        "thinking" => "thinking",
        "juggling" => "juggling",
        "working" | "executing" | "carrying" | "sweeping" => "working",
        _ if session.badge == "interrupted" => "error",
        _ if session.badge == "done" || session.completion_ack => "attention",
        "sleeping" => "sleeping",
        _ => "idle",
    }
}

fn label(coarse: &str) -> &'static str {
    match coarse {
        "thinking" => "Thinking",
        "working" => "Working",
        "waiting" => "Waiting for input",
        _ => "Idle",
    }
}

/// The last part of a folder, whichever separator it uses.
fn folder_name(folder: &str) -> &str {
    let trimmed = folder.trim_end_matches(['/', '\\']);
    trimmed.rsplit(['/', '\\']).next().unwrap_or_default()
}

fn priority(state: &str) -> u32 {
    match state {
        "error" => 80,
        "notification" => 70,
        "sweeping" => 60,
        "attention" => 50,
        "carrying" | "juggling" => 40,
        "executing" => 35,
        "working" => 30,
        "thinking" => 20,
        "idle" | "roam" => 10,
        _ => 0,
    }
}

/// The session presence shows: the highest state, first among equals, never a headless,
/// sleeping or hidden one.
pub fn dominant(sessions: &[Seen]) -> Option<&Seen> {
    let mut best: Option<(&Seen, i64)> = None;
    for session in sessions {
        if session.headless || session.state == "sleeping" || session.hidden {
            continue;
        }
        let rank = i64::from(priority(&session.state));
        if best.is_none_or(|(_, top)| rank > top) {
            best = Some((session, rank));
        }
    }
    best.map(|(session, _)| session)
}

/// The activity, without its timestamps. `visual` is the pet's current state, for the mirror.
pub fn activity(session: Option<&Seen>, settings: &Settings, visual: Option<&str>) -> Value {
    let coarse = coarse(session.map_or("", |s| s.state.as_str()));
    let mut state = label(coarse).to_owned();
    let details = match session {
        Some(s) if s.agent_id.to_lowercase().starts_with("custom-") => "Custom agent".to_owned(),
        Some(s) if !s.agent_name.is_empty() => s.agent_name.clone(),
        _ => "Clawd".to_owned(),
    };
    let folder = session.map_or("", |s| folder_name(&s.folder));
    if settings.show_project && !folder.is_empty() {
        state = format!("{state} · {folder}")
            .chars()
            .take(FIELD_MAX)
            .collect();
    }
    let image = if !settings.mirror {
        "clawd".to_owned()
    } else {
        let known = |v: &str| MIRRORED.contains(&v);
        match visual {
            Some(v) if known(v) => format!("clawd-{v}"),
            _ => format!("clawd-{}", image_state(session)),
        }
    };
    json!({"details": details, "state": state, "assets": {"large_image": image, "large_text": "Clawd"}})
}

/// The pet states with their own image in the owner's Discord application.
pub const MIRRORED: [&str; 14] = [
    "idle",
    "thinking",
    "working",
    "juggling",
    "attention",
    "error",
    "sleeping",
    "notification",
    "sweeping",
    "carrying",
    "mini-idle",
    "mini-alert",
    "mini-happy",
    "mini-peek",
];

// ── IPC ──

pub fn encode(op: i32, data: &Value) -> Vec<u8> {
    let body = data.to_string().into_bytes();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as i32).to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

/// A frame Discord would never send.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed;

/// Whole frames from the front of `buffer`, which keeps any partial one.
pub fn decode(buffer: &mut Vec<u8>) -> Result<Vec<(i32, Value)>, Malformed> {
    let mut frames = Vec::new();
    let mut at = 0;
    while buffer.len() - at >= 8 {
        let op = i32::from_le_bytes(buffer[at..at + 4].try_into().unwrap());
        let len = i32::from_le_bytes(buffer[at + 4..at + 8].try_into().unwrap());
        let len = usize::try_from(len).map_err(|_| Malformed)?;
        if len > 1 << 20 {
            return Err(Malformed);
        }
        if buffer.len() - at - 8 < len {
            break;
        }
        let data = serde_json::from_slice(&buffer[at + 8..at + 8 + len]).map_err(|_| Malformed)?;
        frames.push((op, data));
        at += 8 + len;
    }
    buffer.drain(..at);
    Ok(frames)
}

/// Where Discord listens.
pub fn socket_paths() -> Vec<PathBuf> {
    if cfg!(windows) {
        let pipe = |n| format!(r"\\?\pipe\discord-ipc-{n}").into();
        return (0..10).map(pipe).collect();
    }
    let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(|name| std::env::var_os(name).filter(|v| !v.is_empty()))
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    let roots = [
        base.clone(),
        base.join("app/com.discordapp.Discord"),
        base.join("snap.discord"),
    ];
    (roots.iter())
        .flat_map(|root| (0..10).map(move |n| root.join(format!("discord-ipc-{n}"))))
        .collect()
}

fn nonce() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Timing {
    /// The least time between two activities.
    pub interval: Duration,
    pub ready: Duration,
    pub retry: Duration,
    pub retry_max: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(5),
            ready: Duration::from_secs(5),
            retry: Duration::from_secs(1),
            retry_max: Duration::from_secs(30),
        }
    }
}

enum Command {
    Configure(Settings),
    Sessions(Vec<Seen>),
    Visual(String),
    Stop,
}

/// Runs presence until dropped, which clears it.
pub struct Presence {
    commands: Sender<Command>,
    thread: Option<JoinHandle<()>>,
}

impl Presence {
    pub fn start(settings: Settings, paths: Vec<PathBuf>, timing: Timing) -> Self {
        let (commands, inbox) = channel();
        let thread = std::thread::Builder::new()
            .name("discord".into())
            .stack_size(256 * 1024)
            .spawn(move || Link::new(settings, paths, timing).run(&inbox))
            .ok();
        Self { commands, thread }
    }

    /// New settings; a changed application id reconnects at once.
    pub fn configure(&self, settings: Settings) {
        let _ = self.commands.send(Command::Configure(settings));
    }

    pub fn sessions(&self, sessions: Vec<Seen>) {
        let _ = self.commands.send(Command::Sessions(sessions));
    }

    /// The pet's state now, for the mirror.
    pub fn visual(&self, state: &str) {
        let _ = self.commands.send(Command::Visual(state.to_owned()));
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Link {
    settings: Settings,
    paths: Vec<PathBuf>,
    timing: Timing,
    sessions: Vec<Seen>,
    visual: Option<String>,
    socket: Option<Socket>,
    ready: bool,
    buffer: Vec<u8>,
    /// The activity to show, and whether Discord already has it.
    wanted: Option<Value>,
    sent: bool,
    last_send: Option<Instant>,
    /// Minted once and kept across reconnects, as the original.
    started: Option<u64>,
    attempts: u32,
    next_try: Instant,
    handshake_at: Instant,
}

impl Link {
    fn new(settings: Settings, paths: Vec<PathBuf>, timing: Timing) -> Self {
        let mut link = Self {
            settings,
            paths,
            timing,
            sessions: Vec::new(),
            visual: None,
            socket: None,
            ready: false,
            buffer: Vec::new(),
            wanted: None,
            sent: false,
            last_send: None,
            started: None,
            attempts: 0,
            next_try: Instant::now(),
            handshake_at: Instant::now(),
        };
        link.reconcile();
        link
    }

    fn reconcile(&mut self) {
        let activity = activity(
            dominant(&self.sessions),
            &self.settings,
            self.visual.as_deref(),
        );
        if self.wanted.as_ref() != Some(&activity) {
            self.wanted = Some(activity);
            self.sent = false;
        }
    }

    fn drop_socket(&mut self) {
        if let Some(socket) = self.socket.take() {
            socket.close();
        }
        self.ready = false;
        self.buffer.clear();
        self.sent = false;
    }

    fn backoff(&mut self) {
        self.drop_socket();
        self.attempts += 1;
        let delay = self.timing.retry * 2u32.pow(self.attempts.min(5));
        self.next_try = Instant::now() + delay.min(self.timing.retry_max);
    }

    fn write(&mut self, op: i32, data: &Value) -> bool {
        let ok = self
            .socket
            .as_mut()
            .is_some_and(|s| s.write_all(&encode(op, data)).is_ok());
        if !ok {
            self.backoff();
        }
        ok
    }

    fn connect(&mut self) {
        if self.settings.application_id.is_empty() {
            self.next_try = Instant::now() + self.timing.retry_max;
            return;
        }
        let Some(socket) = self.paths.iter().find_map(|p| Socket::connect(p).ok()) else {
            return self.backoff();
        };
        let mut socket = socket;
        let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
        self.socket = Some(socket);
        self.handshake_at = Instant::now();
        let id = self.settings.application_id.clone();
        self.write(OP_HANDSHAKE, &json!({"v": 1, "client_id": id}));
    }

    fn send_activity(&mut self, activity: Option<&Value>) {
        let mut activity = activity.cloned();
        if let Some(activity) = activity.as_mut() {
            let now = crate::phone::store::now_ms();
            activity["timestamps"] = json!({"start": *self.started.get_or_insert(now)});
        }
        let frame = json!({"cmd": "SET_ACTIVITY",
            "args": {"pid": std::process::id(), "activity": activity}, "nonce": nonce()});
        if self.write(OP_FRAME, &frame) {
            self.last_send = Some(Instant::now());
        }
    }

    fn read(&mut self) {
        let mut chunk = [0u8; 4096];
        let Some(socket) = self.socket.as_mut() else {
            return;
        };
        match socket.read(&mut chunk) {
            Ok(0) => return self.backoff(),
            Ok(n) => self.buffer.extend_from_slice(&chunk[..n]),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return,
            Err(_) => return self.backoff(),
        }
        let Ok(frames) = decode(&mut self.buffer) else {
            return self.backoff();
        };
        for (op, data) in frames {
            match op {
                OP_PING => {
                    self.write(OP_PONG, &data);
                }
                OP_CLOSE => return self.backoff(),
                OP_FRAME if data["cmd"] == "DISPATCH" && data["evt"] == "READY" => {
                    self.ready = true;
                    self.attempts = 0;
                    self.last_send = None;
                    self.sent = false;
                }
                _ => {}
            }
        }
    }

    /// Takes every waiting command; `false` once told to stop.
    fn drain(&mut self, inbox: &Receiver<Command>) -> bool {
        while let Ok(command) = inbox.try_recv() {
            if !self.handle(command) {
                return false;
            }
        }
        true
    }

    fn handle(&mut self, command: Command) -> bool {
        match command {
            Command::Stop => {
                if self.ready {
                    self.send_activity(None);
                }
                self.drop_socket();
                return false;
            }
            Command::Configure(settings) => {
                let changed = settings.application_id != self.settings.application_id;
                self.settings = settings;
                if changed {
                    self.drop_socket();
                    self.attempts = 0;
                    self.next_try = Instant::now();
                }
            }
            Command::Sessions(sessions) => self.sessions = sessions,
            Command::Visual(state) => self.visual = Some(state),
        }
        self.reconcile();
        true
    }

    fn run(mut self, inbox: &Receiver<Command>) {
        loop {
            let wait = if self.socket.is_some() {
                Duration::ZERO
            } else {
                self.next_try.saturating_duration_since(Instant::now())
            };
            let first = match inbox.recv_timeout(wait) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => Some(Command::Stop),
            };
            if first.is_some_and(|c| !self.handle(c)) || !self.drain(inbox) {
                return;
            }
            if self.socket.is_none() {
                if Instant::now() >= self.next_try {
                    self.connect();
                }
                continue;
            }
            self.read();
            if self.socket.is_none() {
                continue;
            }
            if !self.ready {
                if self.handshake_at.elapsed() >= self.timing.ready {
                    self.backoff();
                }
                continue;
            }
            if !self.drain(inbox) {
                return;
            }
            let due = self
                .last_send
                .is_none_or(|at| at.elapsed() >= self.timing.interval);
            if !self.sent && due {
                let wanted = self.wanted.clone();
                self.send_activity(wanted.as_ref());
                self.sent = self.socket.is_some();
            }
        }
    }
}
