//! Reads what Codex writes to its session logs (`~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`),
//! for the turns its hooks do not report, as the original's `agents/codex-log-monitor.js`.
//!
//! Only new lines count: what was written before the reader started is not replayed. A line is
//! read once it is whole. Nothing written in the log leaves this module but the session's id,
//! its folder's name, the record's name and the state: no text, no commands.

use crate::registry;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How often the original looks.
pub const POLL: Duration = Duration::from_millis(1500);
/// A file not written for this long is not looked at.
const ACTIVE: Duration = Duration::from_secs(5 * 60);
/// Lines a little older than the start still count: the clocks of two writers.
const START_SLACK_MS: i64 = 1500;
/// At most this much of a file is read at first sight, and per look.
const MAX_READ: u64 = 1 << 20;
const MAX_FILES: usize = 50;
/// The log's records the hooks already report, as the original's
/// `CODEX_LOG_EVENTS_COVERED_BY_OFFICIAL_HOOKS`.
const COVERED_BY_HOOKS: &[&str] = &[
    "session_meta",
    "event_msg:task_started",
    "event_msg:user_message",
    "event_msg:guardian_assessment",
    "response_item:function_call",
    "response_item:custom_tool_call",
    "event_msg:exec_command_end",
    "event_msg:patch_apply_end",
    "event_msg:custom_tool_call_output",
    "event_msg:task_complete",
];
/// How long the hooks speak for a session after its last hook event.
pub const HOOKS_COVER: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEvent {
    /// `codex:<thread>`, as the hooks name it.
    pub session: String,
    pub state: String,
    /// The record, such as `event_msg:task_complete`.
    pub record: String,
    pub folder: Option<String>,
    pub turn: Option<String>,
    /// A web search, which the hooks do not report.
    pub web_search: bool,
}

#[derive(Default)]
struct Tracked {
    offset: u64,
    folder: Option<String>,
    had_tool: bool,
    had_answer: bool,
    turn: Option<String>,
    last: Option<String>,
}

pub struct Reader {
    sessions: PathBuf,
    started_ms: i64,
    files: HashMap<PathBuf, Tracked>,
}

impl Reader {
    /// `sessions` is Codex's `sessions` folder. Lines older than `started` are not reported.
    pub fn new(sessions: PathBuf, started: SystemTime) -> Self {
        Self {
            sessions,
            started_ms: millis(started),
            files: HashMap::new(),
        }
    }

    /// Looks at the files written lately.
    pub fn poll(&mut self, now: SystemTime) -> Vec<LogEvent> {
        let mut found = Vec::new();
        for day in recent_days(&self.sessions) {
            let Ok(items) = fs::read_dir(&day) else {
                continue;
            };
            for item in items.flatten() {
                let name = item.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with("rollout-") || !name.ends_with(".jsonl") {
                    continue;
                }
                let fresh = item
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .is_ok_and(|at| now.duration_since(at).unwrap_or_default() <= ACTIVE);
                if fresh {
                    found.extend(self.read(&item.path()));
                }
            }
        }
        self.forget_old();
        found
    }

    /// Reads what was added to a file since the last look.
    pub fn read(&mut self, path: &Path) -> Vec<LogEvent> {
        let Some(session) = path
            .file_name()
            .and_then(|name| session_id(&name.to_string_lossy()))
        else {
            return Vec::new();
        };
        let Ok(mut file) = fs::File::open(path) else {
            return Vec::new();
        };
        let size = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        let tracked = self.files.entry(path.to_owned()).or_default();
        if tracked.offset > size {
            // Rewritten from the start.
            *tracked = Tracked::default();
        }
        // At first sight, only the end of a long file: what is older is history.
        let mut skip_first = false;
        if tracked.offset == 0 && size > MAX_READ {
            tracked.offset = size - MAX_READ;
            skip_first = true;
        }
        let length = (size - tracked.offset).min(MAX_READ);
        let mut bytes = Vec::with_capacity(length as usize);
        if file.seek(SeekFrom::Start(tracked.offset)).is_err()
            || file.take(length).read_to_end(&mut bytes).is_err()
        {
            return Vec::new();
        }
        // Only whole lines; the rest is read again next time.
        let Some(end) = bytes.iter().rposition(|byte| *byte == b'\n') else {
            return Vec::new();
        };
        tracked.offset += end as u64 + 1;
        let mut lines = bytes[..end].split(|byte| *byte == b'\n');
        if skip_first {
            lines.next();
        }
        let started_ms = self.started_ms;
        lines
            .filter_map(|line| std::str::from_utf8(line).ok())
            .filter_map(|line| tracked.line(&session, line, started_ms))
            .collect()
    }

    fn forget_old(&mut self) {
        if self.files.len() <= MAX_FILES {
            return;
        }
        let gone: Vec<PathBuf> = self
            .files
            .keys()
            .filter(|path| !path.exists())
            .cloned()
            .collect();
        for path in gone {
            self.files.remove(&path);
        }
        // Still too many: start again with the ones in use.
        if self.files.len() > MAX_FILES {
            self.files.clear();
        }
    }
}

impl Tracked {
    fn line(&mut self, session: &str, line: &str, started_ms: i64) -> Option<LogEvent> {
        let record: Value = serde_json::from_str(line).ok()?;
        let kind = record.get("type")?.as_str()?;
        let payload = record.get("payload");
        if kind == "session_meta" && !same_thread(payload, session) {
            return None;
        }
        let key = record_key(kind, payload);
        let turn = payload
            .and_then(|payload| payload.get("turn_id"))
            .and_then(Value::as_str)
            .filter(|turn| !turn.is_empty() && turn.len() <= 128)
            .map(str::to_owned);
        let starts = key == "event_msg:task_started";
        let ends = key == "event_msg:task_complete" || key == "event_msg:turn_aborted";
        if starts {
            self.turn = turn.clone();
        }
        let turn = turn.or_else(|| self.turn.clone());
        if ends {
            self.turn = None;
        }
        if kind == "session_meta" {
            self.folder = payload
                .and_then(|payload| payload.get("cwd"))
                .and_then(Value::as_str)
                .and_then(|cwd| Path::new(cwd).file_name())
                .map(|name| name.to_string_lossy().chars().take(80).collect());
        }
        // History: not replayed.
        let at = record
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_time);
        if at.is_some_and(|at| at < started_ms - START_SLACK_MS) {
            return None;
        }
        if is_answer(kind, payload) {
            self.had_answer = true;
        }
        let codex = registry::find("codex")?;
        let state = codex.log_state_for(&key)??;
        if starts {
            self.had_tool = false;
            self.had_answer = false;
        }
        let tool = matches!(
            key.as_str(),
            "response_item:function_call"
                | "response_item:custom_tool_call"
                | "response_item:web_search_call"
        );
        if tool {
            self.had_tool = true;
        }
        let web_search = key == "response_item:web_search_call"
            || (key == "response_item:function_call"
                && payload.and_then(|payload| payload.get("name")) == Some(&"web_search".into()));
        let state = if state == "codex-turn-end" {
            let state = if self.had_tool || self.had_answer {
                "attention"
            } else {
                "idle"
            };
            self.had_tool = false;
            state
        } else {
            // A repeated working is news only at a tool's start.
            if state == "working" && self.last.as_deref() == Some("working") && !tool {
                return None;
            }
            state
        };
        self.last = Some(state.to_owned());
        Some(LogEvent {
            session: session.to_owned(),
            state: state.to_owned(),
            record: key,
            folder: self.folder.clone(),
            turn,
            web_search,
        })
    }
}

/// The record's name, as the original's `getCodexLogEventKey`.
fn record_key(kind: &str, payload: Option<&Value>) -> String {
    let subtype = payload
        .and_then(|payload| payload.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let compaction = kind == "event_msg"
        && subtype == "item_completed"
        && payload
            .and_then(|payload| payload.get("item"))
            .and_then(|item| item.get("type"))
            .and_then(Value::as_str)
            == Some("ContextCompaction");
    if compaction {
        "event_msg:context_compacted".into()
    } else if subtype.is_empty() {
        kind.into()
    } else {
        format!("{kind}:{subtype}")
    }
}

/// A header names its own thread; one copied from a parent does not count.
fn same_thread(payload: Option<&Value>, session: &str) -> bool {
    let Some(Value::Object(payload)) = payload else {
        return false;
    };
    match payload.get("id") {
        None => true,
        Some(id) => id.as_str().is_some_and(|id| {
            !id.is_empty()
                && id.eq_ignore_ascii_case(session.strip_prefix("codex:").unwrap_or(session))
        }),
    }
}

fn is_answer(kind: &str, payload: Option<&Value>) -> bool {
    let Some(payload) = payload else {
        return false;
    };
    let text = |value: Option<&Value>| {
        value
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty())
    };
    match (kind, payload.get("type").and_then(Value::as_str)) {
        ("event_msg", Some("agent_message")) => text(payload.get("message")),
        ("response_item", Some("message")) => {
            payload.get("role").and_then(Value::as_str) == Some("assistant")
                && payload
                    .get("content")
                    .and_then(Value::as_array)
                    .is_some_and(|parts| parts.iter().any(|part| text(part.get("text"))))
        }
        _ => false,
    }
}

/// `codex:<thread>` from `rollout-<time>-<thread>[_<turn>].jsonl`.
pub fn session_id(file_name: &str) -> Option<String> {
    let base = file_name.strip_suffix(".jsonl").unwrap_or(file_name);
    // Codex Desktop adds the turn after the thread.
    let base = match base.rsplit_once('_') {
        Some((head, tail)) if is_uuid(tail) => head,
        _ => base,
    };
    let parts: Vec<&str> = base.split('-').collect();
    if parts.len() < 10 {
        return None;
    }
    let thread = parts[parts.len() - 5..].join("-");
    if !thread
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return None;
    }
    Some(format!("codex:{thread}"))
}

fn is_uuid(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    parts.iter().map(|part| part.len()).eq([8, 4, 4, 4, 12])
        && parts
            .iter()
            .all(|part| part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The two newest day folders, so a session that crosses midnight is still followed.
fn recent_days(sessions: &Path) -> Vec<PathBuf> {
    let newest = |folder: &Path, count: usize| -> Vec<PathBuf> {
        let mut names: Vec<PathBuf> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|item| {
                item.file_name()
                    .to_string_lossy()
                    .chars()
                    .all(|c| c.is_ascii_digit())
                    && item.path().is_dir()
            })
            .map(|item| item.path())
            .collect();
        names.sort();
        names.into_iter().rev().take(count).collect()
    };
    let mut days = Vec::new();
    for year in newest(sessions, 2) {
        for month in newest(&year, 2) {
            days.extend(newest(&month, 2));
        }
    }
    days.sort();
    days.into_iter().rev().take(2).collect()
}

fn millis(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as i64)
        .unwrap_or(0)
}

/// Milliseconds since 1970 of `2026-12-21T10:00:00.123Z`. Other forms are not read: such a line
/// counts as new, as in the original.
pub fn parse_time(text: &str) -> Option<i64> {
    let text = text.strip_suffix('Z')?;
    let (date, time) = text.split_once('T')?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let mut time = time.splitn(3, ':').map(|part| part.parse::<i64>().ok());
    let (hour, minute, second) = (time.next()??, time.next()??, time.next()??);
    let millis: i64 = format!("{fraction:0<3}")[..3].parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let of_era_day = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    let days = era * 146_097 + of_era_day - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis)
}

/// Which log records the hooks speak for: a session whose hooks were heard lately is not also
/// reported from its log, except for what the hooks do not tell.
#[derive(Default)]
pub struct HookFence {
    heard: HashMap<String, SystemTime>,
}

impl HookFence {
    pub fn heard(&mut self, session: &str, at: SystemTime) {
        self.heard.insert(session.to_owned(), at);
        if self.heard.len() > 200 {
            self.heard
                .retain(|_, when| at.duration_since(*when).unwrap_or_default() < HOOKS_COVER);
        }
    }

    pub fn covers(&self, event: &LogEvent, now: SystemTime) -> bool {
        if event.web_search || !COVERED_BY_HOOKS.contains(&event.record.as_str()) {
            return false;
        }
        self.heard
            .get(&event.session)
            .is_some_and(|when| now.duration_since(*when).unwrap_or_default() < HOOKS_COVER)
    }
}
