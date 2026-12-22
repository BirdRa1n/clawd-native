//! Session history and resume, as upstream `hooks/session-history.js`,
//! `src/session-history-loader.js` and the macOS command of `src/launch-claude.js`.
//!
//! One small file per session under `session-history-v1/`, holding pointers only: the session
//! id, its folder, the session's own title, the last working state and times. Never what was
//! typed. A file is dropped after 30 days or past 200 files, never because the process is gone:
//! a row whose session never ended and whose Mac has rebooted since is *interrupted*, and comes
//! first.

use crate::js;
use serde_json::{Value, json};
use sha2::Digest;
use std::fs;
use std::path::{Path, PathBuf};

pub const DIR_NAME: &str = "session-history-v1";
const FILE_PREFIX: &str = "session-history-v1-";
const VERSION: u64 = 2;
const MAX_BYTES: u64 = 16 * 1024;
pub const MAX_FILES: usize = 200;
pub const MAX_AGE_MS: f64 = 30.0 * 24.0 * 3_600_000.0;
const REFRESH_MS: f64 = 30_000.0;
const BOOT_TOLERANCE_MS: f64 = 5.0 * 60_000.0;
const SUSTAINED: [&str; 3] = ["thinking", "working", "juggling"];
const KEYS: [&str; 13] = [
    "version",
    "agentId",
    "sessionId",
    "cwd",
    "title",
    "lastState",
    "firstSeenAt",
    "lastEventAt",
    "endedAt",
    "bootApproxAt",
    "profile",
    "historyKey",
    "interrupted",
];

/// Which Claude Code folder the session belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Profile {
    Default,
    /// `CLAUDE_CONFIG_DIR`.
    Custom(String),
}

impl Profile {
    fn identity(&self) -> String {
        match self {
            Self::Default => "default".into(),
            Self::Custom(dir) => format!("custom\0{dir}"),
        }
    }

    pub fn to_value(&self) -> Value {
        match self {
            Self::Default => json!({ "kind": "default", "configDir": null }),
            Self::Custom(dir) => json!({ "kind": "custom", "configDir": dir }),
        }
    }

    fn read(value: &Value) -> Option<Self> {
        let object = value.as_object().filter(|o| o.len() == 2)?;
        match (object.get("kind")?.as_str()?, object.get("configDir")?) {
            ("default", Value::Null) => Some(Self::Default),
            ("custom", Value::String(dir)) => {
                let fine = !dir.trim().is_empty()
                    && dir.len() <= 1024
                    && dir.starts_with('/')
                    && dir.trim() == dir
                    && !has_controls(dir);
                fine.then(|| Self::Custom(dir.clone()))
            }
            _ => None,
        }
    }
}

fn has_controls(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c as u32, 0..=0x1f | 0x7f..=0x9f))
}

fn session_id(value: &str) -> Option<String> {
    let id = value.trim();
    let fine = !id.is_empty()
        && id != "default"
        && id.len() <= 256
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    fine.then(|| id.to_owned())
}

fn clean_cwd(value: Option<&str>) -> String {
    let cwd = value.unwrap_or_default().trim();
    if cwd.is_empty() || cwd.chars().count() > 1024 || has_controls(cwd) {
        return String::new();
    }
    cwd.to_owned()
}

/// `normalizeTitle`: one line, 120 characters at most.
pub fn clean_title(value: Option<&str>) -> Option<String> {
    let mut out = String::new();
    let mut space = false;
    for c in value?.chars() {
        if c.is_whitespace() || matches!(c as u32, 0..=0x1f | 0x7f..=0x9f) {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    (!out.is_empty()).then(|| out.chars().take(120).collect())
}

/// The key the Dashboard sends back to resume a row.
pub fn history_key(agent: &str, session: &str, profile: &Profile) -> String {
    let input = format!("{agent}\0{session}\0{}", profile.identity());
    js::hex(&sha2::Sha256::digest(input.as_bytes()))[..32].to_owned()
}

fn file_name(agent: &str, session: &str, profile: &Profile) -> String {
    format!("{FILE_PREFIX}{}.json", history_key(agent, session, profile))
}

/// What arrived from a hook, as the original's state body.
#[derive(Clone, Debug, Default)]
pub struct Body<'a> {
    pub agent: &'a str,
    pub session: &'a str,
    pub event: &'a str,
    pub state: &'a str,
    pub cwd: Option<&'a str>,
    /// The session's own title.
    pub title: Option<&'a str>,
    /// The title was made from a prompt: never stored.
    pub title_from_prompt: bool,
    pub headless: bool,
    pub remote: bool,
    pub background_tasks: u32,
    pub background_subagents: Option<u32>,
    pub crons: u32,
    pub stop_hook_active: bool,
    pub final_text: bool,
}

struct Classified {
    active: bool,
    state: Option<&'static str>,
    terminal: bool,
    require_active_existing: bool,
    subagent_stop: bool,
}

fn classify(body: &Body) -> Option<Classified> {
    let plain = |active, state, terminal| Classified {
        active,
        state,
        terminal,
        require_active_existing: false,
        subagent_stop: false,
    };
    match body.event {
        "PostToolBatch" => return None,
        "Stop" => {
            let hold = body.background_subagents.unwrap_or(0) > 0
                || body.crons > 0
                || body.stop_hook_active
                || (body.background_tasks > 0 && !body.final_text);
            // A finished stop, or one that only waits for background tasks after the reply.
            return Some(if hold {
                plain(true, Some("working"), false)
            } else {
                plain(false, None, true)
            });
        }
        "SubagentStop" => {
            return Some(Classified {
                require_active_existing: true,
                subagent_stop: true,
                ..plain(true, Some("working"), false)
            });
        }
        _ => {}
    }
    if let Some(state) = SUSTAINED.iter().find(|s| **s == body.state) {
        return Some(plain(true, Some(state), false));
    }
    let tombstone = matches!(
        body.event,
        "SessionStart" | "SessionEnd" | "StopFailure" | "ApiError"
    );
    (tombstone || body.state == "idle" || body.state == "sleeping")
        .then(|| plain(false, None, body.event != "SessionStart"))
}

/// A history row.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub agent: String,
    pub session: String,
    pub profile: Profile,
    pub key: String,
    pub cwd: String,
    pub title: Option<String>,
    pub last_state: Option<String>,
    pub first_seen_at: f64,
    pub last_event_at: f64,
    pub ended_at: Option<f64>,
    pub boot_approx_at: Option<f64>,
    /// Never ended, and the Mac has booted since.
    pub interrupted: bool,
}

impl Row {
    pub fn to_value(&self) -> Value {
        let n = |v: Option<f64>| v.map_or(Value::Null, js::whole);
        json!({
            "version": VERSION, "agentId": self.agent, "sessionId": self.session,
            "profile": self.profile.to_value(), "historyKey": self.key, "cwd": self.cwd,
            "title": self.title, "lastState": self.last_state,
            "firstSeenAt": js::whole(self.first_seen_at), "lastEventAt": js::whole(self.last_event_at),
            "endedAt": n(self.ended_at), "bootApproxAt": n(self.boot_approx_at),
        })
    }

    fn read(value: &Value, file: &Path) -> Option<Self> {
        let object = value.as_object()?;
        if value["version"] != VERSION || object.keys().any(|k| !KEYS[..12].contains(&k.as_str())) {
            return None;
        }
        let agent = value["agentId"].as_str().filter(|a| *a == "claude-code")?;
        let session = value["sessionId"]
            .as_str()
            .and_then(session_id)
            .filter(|s| value["sessionId"] == *s)?;
        let first = js::finite(value.get("firstSeenAt")).filter(|t| *t > 0.0)?;
        let last = js::finite(value.get("lastEventAt")).filter(|t| *t >= first)?;
        let ended = match &value["endedAt"] {
            Value::Null => None,
            v => Some(js::finite(Some(v)).filter(|t| *t > 0.0)?),
        };
        let boot = match &value["bootApproxAt"] {
            Value::Null => None,
            v => Some(js::finite(Some(v))?),
        };
        let state = match &value["lastState"] {
            Value::Null => None,
            Value::String(s) if SUSTAINED.contains(&s.as_str()) => Some(s.clone()),
            _ => return None,
        };
        let cwd = value["cwd"].as_str()?;
        if clean_cwd(Some(cwd)) != cwd {
            return None;
        }
        let title = match &value["title"] {
            Value::Null => None,
            Value::String(t) if clean_title(Some(t)).as_deref() == Some(t.as_str()) => {
                Some(t.clone())
            }
            _ => return None,
        };
        let profile = Profile::read(&value["profile"])?;
        let key = history_key(agent, &session, &profile);
        let name = file.file_name()?.to_str()?;
        if value["historyKey"] != key || name != file_name(agent, &session, &profile) {
            return None;
        }
        Some(Self {
            agent: agent.into(),
            session,
            profile,
            key,
            cwd: cwd.into(),
            title,
            last_state: state,
            first_seen_at: first,
            last_event_at: last,
            ended_at: ended,
            boot_approx_at: boot,
            interrupted: false,
        })
    }
}

fn read_file(path: &Path) -> Option<Row> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_BYTES {
        return None;
    }
    Row::read(&js::read_json(path)?, path)
}

/// Makes the folder, refusing links.
fn ensure_dir(dir: &Path) -> Option<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let _ = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir);
    let meta = fs::symlink_metadata(dir).ok()?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return None;
    }
    let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    Some(())
}

/// What a write did, and why not.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub written: bool,
    pub reason: Option<&'static str>,
    pub row: Option<Row>,
}

fn no(reason: &'static str) -> Written {
    Written {
        written: false,
        reason: Some(reason),
        row: None,
    }
}

/// Adds or refreshes the row of the session `body` speaks of. `boot_approx_at` is when this Mac
/// booted, in epoch milliseconds.
pub fn record(
    dir: &Path,
    body: &Body,
    profile: &Profile,
    now_ms: f64,
    boot_approx_at: Option<f64>,
) -> Written {
    if body.remote {
        return no("remote-filesystem");
    }
    if body.headless {
        return no("headless");
    }
    let Some(session) = session_id(body.session).filter(|_| body.agent == "claude-code") else {
        return no("unsupported");
    };
    let Some(classified) = classify(body) else {
        return no("unclassified");
    };
    if ensure_dir(dir).is_none() {
        return no("path");
    }
    let path = dir.join(file_name(body.agent, &session, profile));
    if let Ok(meta) = fs::symlink_metadata(&path)
        && !meta.is_file()
    {
        return no("unsafe-file");
    }
    let existing = read_file(&path);
    if existing.is_none() && path.exists() {
        return no("invalid-record");
    }
    if classified.require_active_existing && existing.as_ref().is_none_or(|e| e.ended_at.is_some())
    {
        return no("no-active-evidence");
    }
    let terminal = classified.terminal;
    let active = classified.active;
    let event_at = now_ms + if terminal { 0.5 } else { 0.0 };
    if existing
        .as_ref()
        .is_some_and(|e| e.last_event_at > event_at)
    {
        return no("older-event");
    }
    if classified.subagent_stop
        && existing
            .as_ref()
            .is_some_and(|e| e.last_state.as_deref() != Some("juggling"))
    {
        return no("nothing-to-settle");
    }
    let old = existing.as_ref();
    let cwd = Some(clean_cwd(body.cwd))
        .filter(|c| !c.is_empty())
        .or_else(|| old.map(|e| e.cwd.clone()))
        .unwrap_or_default();
    let title = if body.title_from_prompt {
        old.and_then(|e| e.title.clone())
    } else {
        clean_title(body.title).or_else(|| old.and_then(|e| e.title.clone()))
    };
    let last_state = match (active, classified.state) {
        (true, Some(state)) => Some(state.to_owned()),
        _ => old.and_then(|e| e.last_state.clone()),
    };
    let ended_at = if active {
        None
    } else if terminal {
        Some(now_ms)
    } else {
        old.and_then(|e| e.ended_at)
    };
    let last_event_at = match old {
        Some(e) if classified.subagent_stop => e.last_event_at,
        _ => event_at,
    };
    if let Some(e) = old {
        let same = e.cwd == cwd
            && e.title == title
            && e.last_state == last_state
            && e.ended_at == ended_at;
        if same && event_at - e.last_event_at < REFRESH_MS {
            return Written {
                written: false,
                reason: Some("debounced"),
                row: Some(e.clone()),
            };
        }
    }
    let row = Row {
        agent: body.agent.into(),
        session: session.clone(),
        profile: profile.clone(),
        key: history_key(body.agent, &session, profile),
        cwd,
        title,
        last_state,
        first_seen_at: old.map_or(event_at, |e| e.first_seen_at),
        last_event_at,
        ended_at,
        boot_approx_at: boot_approx_at.map(js::round),
        interrupted: false,
    };
    if js::write_private(&path, row.to_value().to_string().as_bytes()).is_err() {
        return no("write-failed");
    }
    prune(dir, now_ms, Some(&path));
    Written {
        written: true,
        reason: None,
        row: Some(row),
    }
}

/// Drops rows older than 30 days, then the oldest past 200. Foreign files are left alone.
pub fn prune(dir: &Path, now_ms: f64, keep: Option<&Path>) -> Vec<(PathBuf, Row)> {
    let mut rows: Vec<(PathBuf, Row)> = (fs::read_dir(dir).into_iter().flatten().flatten())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with(FILE_PREFIX) && name.ends_with(".json")
        })
        .filter_map(|e| Some((e.path(), read_file(&e.path())?)))
        .collect();
    rows.retain(|(path, row)| {
        let old = now_ms - row.last_event_at > MAX_AGE_MS && Some(path.as_path()) != keep;
        !(old && fs::remove_file(path).is_ok())
    });
    if rows.len() > MAX_FILES {
        rows.sort_by(|a, b| a.1.last_event_at.total_cmp(&b.1.last_event_at));
        let mut extra = rows.len() - MAX_FILES;
        rows.retain(|(path, _)| {
            if extra > 0 && Some(path.as_path()) != keep && fs::remove_file(path).is_ok() {
                extra -= 1;
                return false;
            }
            true
        });
    }
    rows
}

/// The rows, interrupted first, then the newest.
pub fn load(dir: &Path, now_ms: f64, current_boot: Option<f64>) -> Vec<Row> {
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return Vec::new();
    };
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Vec::new();
    }
    let mut rows: Vec<Row> = (prune(dir, now_ms, None).into_iter())
        .map(|(_, row)| row)
        .filter(|row| row.last_event_at <= now_ms + 60_000.0)
        .map(|mut row| {
            let same_boot = matches!((row.boot_approx_at, current_boot), (Some(a), Some(b)) if (a - b).abs() <= BOOT_TOLERANCE_MS);
            row.interrupted = row.ended_at.is_none() && !same_boot;
            row
        })
        .collect();
    rows.sort_by(|a, b| {
        (b.interrupted.cmp(&a.interrupted)).then(b.last_event_at.total_cmp(&a.last_event_at))
    });
    rows
}

/// Claude Code's folder for a working folder's transcripts.
pub fn project_dir_name(cwd: &str) -> Option<String> {
    (!cwd.is_empty()).then(|| {
        cwd.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                }
            })
            .collect()
    })
}

/// Whether Claude Code still holds the session's transcript: `None` when it cannot be told.
pub fn transcript_present(projects: &Path, row: &Row) -> Option<bool> {
    let name = format!("{}.jsonl", row.session);
    let found = |dir: &Path| {
        fs::symlink_metadata(dir.join(&name)).is_ok_and(|m| m.is_file() && m.len() > 0)
    };
    let project = projects.join(project_dir_name(&row.cwd)?);
    let elsewhere = || {
        (fs::read_dir(projects).ok()?.flatten())
            .find(|e| found(&e.path()))
            .map(|_| true)
    };
    match fs::symlink_metadata(&project) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
            if found(&project) {
                Some(true)
            } else {
                Some(elsewhere().unwrap_or(false))
            }
        }
        Ok(_) => None,
        Err(_) => elsewhere(),
    }
}

/// The row a resume may start from: a known key whose folder still exists.
pub fn resume_target(dir: &Path, key: &str, now_ms: f64, boot: Option<f64>) -> Option<Row> {
    if key.len() != 32 || !key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let row = load(dir, now_ms, boot).into_iter().find(|r| r.key == key)?;
    let folder = Path::new(&row.cwd);
    let fine = folder.is_absolute() && fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir());
    fine.then_some(row)
}

fn posix_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The `osascript` arguments that open Terminal on `claude --resume <id>` in the row's folder.
pub fn resume_command(claude: &str, row: &Row) -> Option<Vec<String>> {
    let id = session_id(&row.session)?;
    let prefix = match &row.profile {
        Profile::Default => "env -u CLAUDE_CONFIG_DIR ".to_owned(),
        Profile::Custom(dir) => format!("env CLAUDE_CONFIG_DIR={} ", posix_quote(dir)),
    };
    let words = [claude, "--resume", &id].map(posix_quote).join(" ");
    let command = if row.cwd.is_empty() {
        format!("{prefix}{words}")
    } else {
        format!("cd -- {} && {prefix}{words}", posix_quote(&row.cwd))
    };
    Some(in_terminal(&command))
}

/// The `osascript` arguments that open Terminal on a program with these arguments.
pub fn terminal_script(words: &[String]) -> Vec<String> {
    let words: Vec<_> = words.iter().map(|word| posix_quote(word)).collect();
    in_terminal(&words.join(" "))
}

fn in_terminal(command: &str) -> Vec<String> {
    let script = command.replace('\\', "\\\\").replace('"', "\\\"");
    vec![
        "-e".into(),
        format!("tell application \"Terminal\" to do script \"{script}\""),
    ]
}
