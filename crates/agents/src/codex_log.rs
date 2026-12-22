//! Reads what Codex writes to its session logs (`~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`),
//! for the turns its hooks do not report, as the original's `agents/codex-log-monitor.js`.
//!
//! Only new lines count: what was written before the reader started is not replayed. A line is
//! read once it is whole. Of what is written in the log, only this leaves this module: the
//! session's id, title and folder, the record's name and the state, counts (plan steps, tokens),
//! the account's limits, and the questions Codex asks the user, to show them on this screen. No
//! other text, no commands and no answers.

use crate::registry;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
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

/// A question is not shown when it was already this old at first sight.
const QUESTION_MAX_AGE_MS: i64 = 24 * 60 * 60 * 1000;
/// Limits older than this, or from further ahead, are not news.
const LIMITS_MAX_AGE_MS: i64 = 10 * 60 * 1000;
const LIMITS_MAX_SKEW_MS: i64 = 2 * 60 * 1000;
const MAX_PLAN_STEPS: usize = 200;
const MAX_CHILDREN: usize = 200;
const MAX_CLOSED_TURNS: usize = 64;
/// At most this much of the end of `session_index.jsonl` is read.
const INDEX_READ: u64 = 512 * 1024;
const SPARK_MODEL: &str = "gpt-5.3-codex-spark";

/// What a session's log says about it besides its state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub title: Option<String>,
    /// Tokens in the context, and how many fit.
    pub context: Option<(u64, Option<u64>)>,
    /// Steps done, and all of them.
    pub plan: Option<(u32, u32)>,
    /// The owner's own conversation in Codex's terminal program.
    pub cli: bool,
}

/// A question of Codex's `request_user_input`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub header: String,
    pub question: String,
    /// Labels and descriptions.
    pub options: Vec<(String, String)>,
    pub other: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Start,
    Activity,
    Stop,
}

/// One thing the logs say.
#[derive(Clone, Debug, PartialEq)]
pub enum Log {
    Event(LogEvent),
    /// Nothing happened in the session, but these are its details now.
    Details {
        session: String,
        details: Details,
    },
    /// The account's limits, as Codex writes them.
    Limits {
        limits: Value,
        at_ms: i64,
        /// The turn uses the Spark model, which has limits of its own.
        spark: bool,
    },
    /// Codex waits for the user, who answers in Codex.
    Question {
        session: String,
        call: String,
        questions: Vec<Question>,
        folder: Option<String>,
        cwd: Option<String>,
        details: Details,
    },
    /// It no longer waits.
    Answered {
        session: String,
        call: String,
    },
    /// A thread that `parent` started to work for it. Both are session ids.
    Child {
        parent: String,
        child: String,
        turn: String,
        phase: Phase,
    },
}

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
    pub cwd: Option<String>,
    /// The session is a helper's, not one the user talks to.
    pub helper: bool,
    pub details: Details,
}

struct Tracked {
    offset: u64,
    /// The first look: what is asked in it may already be answered further on.
    initializing: bool,
    folder: Option<String>,
    cwd: Option<String>,
    helper: bool,
    details: Details,
    spark: bool,
    asked: Vec<(String, Vec<Question>)>,
    had_tool: bool,
    had_answer: bool,
    turn: Option<String>,
    last: Option<String>,
}

impl Default for Tracked {
    fn default() -> Self {
        Self {
            offset: 0,
            initializing: true,
            folder: None,
            cwd: None,
            helper: false,
            details: Details::default(),
            spark: false,
            asked: Vec::new(),
            had_tool: false,
            had_answer: false,
            turn: None,
            last: None,
        }
    }
}

/// Without what later items of the same look replace: a busy log counts tokens many times, and
/// each count of the limits would be saved to disk.
pub fn newest(logs: Vec<Log>) -> Vec<Log> {
    let mut later = std::collections::HashSet::new();
    let mut kept: Vec<Log> = (logs.into_iter().rev())
        .filter(|log| match log {
            Log::Details { session, .. } => later.insert(session.clone()),
            Log::Limits { limits, spark, .. } => {
                later.insert(format!("limits {spark} {:?}", limits.get("limit_id")))
            }
            Log::Event(event) => {
                later.insert(event.session.clone());
                true
            }
            _ => true,
        })
        .collect();
    kept.reverse();
    kept
}

/// A thread another one started, as the original's `agents/codex-delegated-child.js`.
#[derive(Default)]
struct Child {
    parent: String,
    /// Its own header's time: what comes before is a copy of its parent's log.
    born: Option<i64>,
    turn: Option<String>,
    /// The turn last told.
    told: Option<String>,
    closed: VecDeque<String>,
    latest_start: i64,
}

impl Child {
    fn close(&mut self, turn: String) {
        if !self.closed.contains(&turn) {
            self.closed.push_back(turn);
        }
        if self.closed.len() > MAX_CLOSED_TURNS {
            self.closed.pop_front();
        }
    }

    /// What this record of the child means for its parent.
    fn observe(&mut self, key: &str, turn: Option<String>, at: i64) -> Vec<(Phase, String)> {
        let Some(turn) = turn.or_else(|| self.turn.clone()) else {
            return Vec::new();
        };
        let current = self.turn.as_ref() == Some(&turn);
        match key {
            "event_msg:task_started" => {
                if current || at < self.latest_start || self.closed.contains(&turn) {
                    return Vec::new();
                }
                if let Some(old) = self.turn.replace(turn) {
                    self.close(old);
                }
                self.latest_start = at;
                self.start()
            }
            "event_msg:task_complete" | "event_msg:turn_aborted" => {
                self.close(turn);
                if !current {
                    return Vec::new();
                }
                self.turn = None;
                let told = self.told.take();
                told.map(|told| (Phase::Stop, told)).into_iter().collect()
            }
            "event_msg:user_message"
            | "event_msg:agent_message"
            | "event_msg:agent_reasoning"
            | "event_msg:agent_reasoning_raw_content"
            | "response_item:reasoning"
            | "response_item:function_call"
            | "response_item:custom_tool_call"
            | "response_item:web_search_call"
            | "event_msg:exec_command_end"
            | "event_msg:patch_apply_end"
            | "event_msg:custom_tool_call_output"
                if current =>
            {
                if self.told == self.turn {
                    vec![(Phase::Activity, turn)]
                } else {
                    self.start()
                }
            }
            _ => Vec::new(),
        }
    }

    fn start(&mut self) -> Vec<(Phase, String)> {
        let Some(turn) = self.turn.clone() else {
            return Vec::new();
        };
        // Takes the place of the turn told before, if any.
        self.told = Some(turn.clone());
        vec![(Phase::Start, turn)]
    }
}

/// What the files share.
#[derive(Default)]
struct Shared {
    started_ms: i64,
    now_ms: i64,
    /// Names from the index, by thread.
    names: HashMap<String, String>,
    /// By the child's session.
    children: HashMap<String, Child>,
}

pub struct Reader {
    sessions: PathBuf,
    files: HashMap<PathBuf, Tracked>,
    shared: Shared,
    /// Size and time of the index last read.
    index: Option<(u64, SystemTime)>,
}

impl Reader {
    /// `sessions` is Codex's `sessions` folder. Lines older than `started` are not reported.
    pub fn new(sessions: PathBuf, started: SystemTime) -> Self {
        Self {
            sessions,
            files: HashMap::new(),
            shared: Shared {
                started_ms: millis(started),
                ..Shared::default()
            },
            index: None,
        }
    }

    /// Looks at the files written lately.
    pub fn poll(&mut self, now: SystemTime) -> Vec<Log> {
        let mut found = self.read_names();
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
                    found.extend(self.read(&item.path(), now));
                }
            }
        }
        self.forget_old();
        found
    }

    /// The names the user or Codex gave the threads, when the index changed.
    fn read_names(&mut self) -> Vec<Log> {
        let path = self.sessions.with_file_name("session_index.jsonl");
        let seen = fs::metadata(&path)
            .ok()
            .and_then(|meta| Some((meta.len(), meta.modified().ok()?)));
        if seen.is_none() || seen == self.index {
            return Vec::new();
        }
        self.index = seen;
        let size = seen.map_or(0, |(size, _)| size);
        let mut bytes = Vec::new();
        let read = fs::File::open(&path).and_then(|mut file| {
            file.seek(SeekFrom::Start(size.saturating_sub(INDEX_READ)))?;
            file.take(INDEX_READ).read_to_end(&mut bytes)
        });
        if read.is_err() {
            return Vec::new();
        }
        self.shared.names = String::from_utf8_lossy(&bytes)
            .lines()
            .filter_map(|line| {
                let entry: Value = serde_json::from_str(line).ok()?;
                let name = entry.get("thread_name")?.as_str()?.trim();
                let id = entry.get("id")?.as_str()?;
                (!name.is_empty()).then(|| (id.into(), name.into()))
            })
            .collect();
        self.renamed()
    }

    fn renamed(&mut self) -> Vec<Log> {
        let names = &self.shared.names;
        (self.files.iter_mut())
            .filter(|(_, tracked)| tracked.last.is_some())
            .filter_map(|(path, tracked)| {
                let session = session_id(&path.file_name()?.to_string_lossy())?;
                let name = names.get(thread(&session))?;
                if tracked.details.title.as_ref() == Some(name) {
                    return None;
                }
                tracked.details.title = Some(name.clone());
                let details = tracked.details.clone();
                Some(Log::Details { session, details })
            })
            .collect()
    }

    /// The names of the threads on another computer, by thread.
    pub fn feed_names(&mut self, names: HashMap<String, String>) -> Vec<Log> {
        self.shared.names = names;
        self.renamed()
    }

    /// Lines of a log on another computer, whose clock says `now`. The first look at a file may
    /// come in parts: `first` starts it, and `last` ends each look.
    pub fn feed(
        &mut self,
        file_name: &str,
        lines: &[&str],
        (first, last): (bool, bool),
        now: SystemTime,
    ) -> Vec<Log> {
        let Some(session) = session_id(file_name) else {
            return Vec::new();
        };
        let path = PathBuf::from(file_name);
        if self.files.len() > MAX_FILES && !self.files.contains_key(&path) {
            self.files.clear();
        }
        let tracked = self.files.entry(path).or_default();
        if first {
            *tracked = Tracked::default();
        }
        self.shared.now_ms = millis(now);
        let mut found = Vec::new();
        for line in lines {
            tracked.line(&session, line, &mut self.shared, &mut found);
        }
        if last {
            tracked.first_look_done(&session, &mut found);
        }
        found
    }

    /// Reads what was added to a file since the last look.
    pub fn read(&mut self, path: &Path, now: SystemTime) -> Vec<Log> {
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
            tracked.initializing = false;
            return Vec::new();
        };
        tracked.offset += end as u64 + 1;
        let mut lines = bytes[..end].split(|byte| *byte == b'\n');
        if skip_first {
            lines.next();
        }
        self.shared.now_ms = millis(now);
        let mut found = Vec::new();
        for line in lines.filter_map(|line| std::str::from_utf8(line).ok()) {
            tracked.line(&session, line, &mut self.shared, &mut found);
        }
        tracked.first_look_done(&session, &mut found);
        found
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
    /// What was asked before and still waits is told once, after the first look.
    fn first_look_done(&mut self, session: &str, found: &mut Vec<Log>) {
        if std::mem::take(&mut self.initializing) && !self.helper {
            let open = self.asked.iter();
            found.extend(open.map(|(call, questions)| self.question(session, call, questions)));
        }
    }

    fn question(&self, session: &str, call: &str, questions: &[Question]) -> Log {
        Log::Question {
            session: session.into(),
            call: call.into(),
            questions: questions.to_vec(),
            folder: self.folder.clone(),
            cwd: self.cwd.clone(),
            details: self.details.clone(),
        }
    }

    fn line(&mut self, session: &str, line: &str, shared: &mut Shared, found: &mut Vec<Log>) {
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let Some(kind) = record.get("type").and_then(Value::as_str) else {
            return;
        };
        let payload = record.get("payload");
        if kind == "session_meta" && !same_thread(payload, session) {
            return;
        }
        let at = (record.get("timestamp"))
            .and_then(Value::as_str)
            .and_then(parse_time);
        // A child's log starts with a copy of its parent's.
        let of_parent = |child: &Child| {
            at.is_some_and(|at| {
                child.born.is_some_and(|born| at < born) || at > shared.now_ms + START_SLACK_MS
            })
        };
        if kind != "session_meta" && shared.children.get(session).is_some_and(of_parent) {
            return;
        }
        let field = |name: &str| payload.and_then(|payload| payload.get(name));
        let key = record_key(kind, payload);
        let own_turn = (field("turn_id").and_then(Value::as_str))
            .map(str::trim)
            .filter(|turn| !turn.is_empty() && turn.len() <= 256)
            .map(str::to_owned);
        let starts = key == "event_msg:task_started";
        let ends = key == "event_msg:task_complete" || key == "event_msg:turn_aborted";
        if starts {
            self.turn = own_turn.clone();
        }
        let turn = own_turn.clone().or_else(|| self.turn.clone());
        if ends {
            self.turn = None;
        }
        if kind == "session_meta" {
            self.header(session, payload, at, shared);
        }
        if kind == "turn_context"
            && let Some(model) = field("model").and_then(Value::as_str).map(str::trim)
            && !model.is_empty()
        {
            self.spark = model.eq_ignore_ascii_case(SPARK_MODEL);
        }
        // Before history is left out: a question asked before may still be open.
        if self.asks_or_answers(session, kind, payload, at, shared, found) {
            return;
        }
        // History: not replayed.
        if at.is_some_and(|at| at < shared.started_ms - START_SLACK_MS) {
            return;
        }
        if let (Some(child), Some(at)) = (shared.children.get_mut(session), at) {
            for (phase, turn) in child.observe(&key, own_turn, at) {
                found.push(Log::Child {
                    parent: child.parent.clone(),
                    child: session.into(),
                    turn,
                    phase,
                });
            }
        }
        if starts {
            self.details.plan = None;
        }
        if key == "response_item:function_call"
            && matches!(
                field("name").and_then(Value::as_str),
                Some("update_plan" | "functions.update_plan")
            )
        {
            self.details.plan = plan(field("arguments"));
        }
        if is_answer(kind, payload) {
            self.had_answer = true;
        }
        if key == "event_msg:token_count" {
            self.counted(session, payload, at, shared.now_ms, found);
            return;
        }
        if kind == "turn_context"
            && let Some(summary) = field("summary").and_then(Value::as_str).map(str::trim)
            && !matches!(summary, "" | "none" | "auto")
        {
            self.details.title = Some(summary.into());
        }
        if let Some(name) = shared.names.get(thread(session)) {
            self.details.title = Some(name.clone());
        }
        let state = registry::find("codex").and_then(|codex| codex.log_state_for(&key)?);
        let Some(state) = state else {
            return;
        };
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
                && field("name") == Some(&"web_search".into()));
        if ends {
            // Codex takes no answer after this.
            found.extend(self.asked.drain(..).map(|(call, _)| Log::Answered {
                session: session.into(),
                call,
            }));
        }
        let state = if state == "codex-turn-end" {
            let done = !self.helper && (self.had_tool || self.had_answer);
            self.had_tool = false;
            if done { "attention" } else { "idle" }
        } else {
            // A repeated working is news only at a tool's start.
            if state == "working" && self.last.as_deref() == Some("working") && !tool {
                return;
            }
            state
        };
        self.last = Some(state.to_owned());
        found.push(Log::Event(LogEvent {
            session: session.to_owned(),
            state: state.to_owned(),
            record: key,
            folder: self.folder.clone(),
            turn,
            web_search,
            cwd: self.cwd.clone(),
            helper: self.helper,
            details: self.details.clone(),
        }));
    }

    fn header(
        &mut self,
        session: &str,
        payload: Option<&Value>,
        at: Option<i64>,
        shared: &mut Shared,
    ) {
        let Some(payload) = payload else { return };
        let cwd = (payload.get("cwd").and_then(Value::as_str)).filter(|cwd| !cwd.is_empty());
        self.cwd = cwd.filter(|cwd| cwd.len() <= 4096).map(str::to_owned);
        self.folder = cwd
            .and_then(|cwd| Path::new(cwd).file_name())
            .map(|name| name.to_string_lossy().chars().take(80).collect());
        if let Some(helper) = is_helper(payload) {
            // Never back from a helper to one of the user's.
            self.helper |= helper;
        }
        let parent = parent_of(payload, session);
        let text = |key: &str| payload.get(key).and_then(Value::as_str).unwrap_or_default();
        let originator = text("originator").trim().to_lowercase();
        self.details.cli = matches!(originator.as_str(), "codex-tui" | "codex_cli_rs")
            && text("source") == "cli"
            && !self.helper
            && parent.is_none();
        let Some(parent) = parent else {
            return;
        };
        // Threads that would be each other's parents are nobody's.
        let mut above = Some(parent.as_str());
        for _ in 0..=shared.children.len() {
            if above == Some(session) {
                shared.children.remove(session);
                return;
            }
            above = above
                .and_then(|id| shared.children.get(id))
                .map(|child| child.parent.as_str());
        }
        if shared.children.len() >= MAX_CHILDREN && !shared.children.contains_key(session) {
            // The one idle for longest makes room.
            let oldest = (shared.children.iter())
                .min_by_key(|(_, child)| (child.turn.is_some(), child.latest_start))
                .map(|(id, _)| id.clone());
            if let Some(oldest) = oldest {
                shared.children.remove(&oldest);
            }
        }
        let child = shared.children.entry(session.into()).or_default();
        child.parent = parent;
        if payload.get("id").is_some()
            && let Some(at) = at.filter(|at| *at <= shared.now_ms + START_SLACK_MS)
        {
            child.born = Some(child.born.map_or(at, |born| born.min(at)));
        }
    }

    /// Whether the record was about a question, or was a tool's output, which says nothing else.
    fn asks_or_answers(
        &mut self,
        session: &str,
        kind: &str,
        payload: Option<&Value>,
        at: Option<i64>,
        shared: &Shared,
        found: &mut Vec<Log>,
    ) -> bool {
        let Some(payload) = payload.filter(|_| kind == "response_item") else {
            return false;
        };
        let text = |name: &str| payload.get(name).and_then(Value::as_str);
        let call = clean(text("call_id").or_else(|| text("callId")), 128);
        if call.is_empty() {
            return false;
        }
        match text("type") {
            Some("function_call") if text("name") == Some("request_user_input") => {
                let Some(questions) = questions(payload.get("arguments")) else {
                    return false;
                };
                let old = at.is_some_and(|at| shared.now_ms - at > QUESTION_MAX_AGE_MS);
                if self.initializing && old {
                    return true;
                }
                self.had_tool = true;
                self.asked.retain(|(asked, _)| *asked != call);
                if !self.initializing && !self.helper {
                    found.push(self.question(session, &call, &questions));
                }
                self.asked.push((call, questions));
                true
            }
            Some("function_call_output") => {
                let before = self.asked.len();
                self.asked.retain(|(asked, _)| *asked != call);
                if self.asked.len() != before && !self.initializing {
                    let session = session.into();
                    found.push(Log::Answered { session, call });
                }
                true
            }
            _ => false,
        }
    }

    /// `token_count`: how full the context is, and the account's limits.
    fn counted(
        &mut self,
        session: &str,
        payload: Option<&Value>,
        at: Option<i64>,
        now_ms: i64,
        found: &mut Vec<Log>,
    ) {
        let Some(payload) = payload else { return };
        if let Some(context) = context(payload) {
            self.details.context = Some(context);
            found.push(Log::Details {
                session: session.into(),
                details: self.details.clone(),
            });
        }
        if let Some(limits) = payload
            .get("rate_limits")
            .filter(|limits| limits.is_object())
            && let Some(at_ms) = at
            && (-LIMITS_MAX_SKEW_MS..=LIMITS_MAX_AGE_MS).contains(&(now_ms - at_ms))
        {
            found.push(Log::Limits {
                limits: limits.clone(),
                at_ms,
                spark: self.spark,
            });
        }
    }
}

fn thread(session: &str) -> &str {
    session.strip_prefix("codex:").unwrap_or(session)
}

/// As the original's `extractCodexContextUsage`.
fn context(payload: &Value) -> Option<(u64, Option<u64>)> {
    let info = payload.get("info");
    let number = |value: Option<&Value>| value.filter(|v| !v.is_null()).map(Value::as_f64);
    let used = number(info.and_then(|info| info.get("last_token_usage")?.get("total_tokens")))
        .or_else(|| {
        [
            "total_tokens",
            "tokens_used",
            "input_tokens",
            "context_tokens",
        ]
        .iter()
        .find_map(|name| number(payload.get(name)))
    })??;
    let limit = number(info.and_then(|info| info.get("model_context_window")))
        .or_else(|| {
            [
                "model_context_window",
                "context_window",
                "limit",
                "max_tokens",
            ]
            .iter()
            .find_map(|name| number(payload.get(name)))
        })
        .flatten()
        .filter(|limit| *limit > 0.0);
    (used >= 0.0).then_some((used as u64, limit.map(|limit| limit as u64)))
}

/// Steps done and all steps of a call to `update_plan`; nothing when it cannot be read.
fn plan(arguments: Option<&Value>) -> Option<(u32, u32)> {
    let parsed = as_object(arguments)?;
    let steps = parsed.get("plan")?.as_array()?;
    if steps.is_empty() || steps.len() > MAX_PLAN_STEPS {
        return None;
    }
    let mut done = 0;
    for step in steps {
        match step.get("status")?.as_str()? {
            "completed" => done += 1,
            "pending" | "in_progress" => {}
            _ => return None,
        }
    }
    Some((done, steps.len() as u32))
}

/// Arguments come as JSON in a string, or as they are.
fn as_object(arguments: Option<&Value>) -> Option<Value> {
    let value = match arguments? {
        Value::String(text) => serde_json::from_str(text).ok()?,
        other => other.clone(),
    };
    value.is_object().then_some(value)
}

/// On one line, and cut, as the original's `cleanText`.
fn clean(text: Option<&str>, max: usize) -> String {
    let spaced: String = (text.unwrap_or_default().chars())
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(max).collect()
}

/// As the original's `hooks/codex-user-input.js`.
fn questions(arguments: Option<&Value>) -> Option<Vec<Question>> {
    let parsed = as_object(arguments)?;
    let asked = parsed.get("questions")?.as_array()?;
    let questions: Vec<Question> = (asked.iter().take(3))
        .filter_map(|asked| {
            let text = |value: &Value, name: &str, max| {
                clean(value.get(name).and_then(Value::as_str), max)
            };
            let question = text(asked, "question", 240);
            let options = asked.get("options").and_then(Value::as_array);
            (!question.is_empty()).then(|| Question {
                header: text(asked, "header", 48),
                question,
                options: (options.into_iter().flatten().take(3))
                    .map(|option| (text(option, "label", 80), text(option, "description", 160)))
                    .filter(|(label, _)| !label.is_empty())
                    .collect(),
                other: asked.get("isOther") == Some(&Value::Bool(true)),
            })
        })
        .collect();
    (!questions.is_empty()).then_some(questions)
}

/// Whether the thread is a helper's, as the original's `classifySessionMeta`; `None` when the
/// header does not say.
fn is_helper(meta: &Value) -> Option<bool> {
    let role = |value: Option<&Value>| match value?.as_str()?.trim().to_lowercase().as_str() {
        "root" | "main" | "primary" => Some(false),
        "subagent" | "child" | "delegate" | "delegated" | "explorer" | "worker" => Some(true),
        _ => None,
    };
    let source = match meta.get("source") {
        Some(Value::Object(source)) => match source.get("subagent") {
            Some(subagent) => Some(!matches!(subagent, Value::Null | Value::Bool(false))),
            None => role(
                ["role", "type", "kind"]
                    .iter()
                    .filter_map(|name| source.get(*name))
                    .find(|value| value.as_str() != Some("")),
            ),
        },
        Some(Value::String(source)) => match source.trim().to_lowercase().as_str() {
            "subagent" | "agent-subagent" => Some(true),
            "cli" | "codex-cli" | "codex-tui" => Some(false),
            _ => None,
        },
        _ => None,
    };
    source
        .or_else(|| role(meta.get("codex_session_role")))
        .or_else(|| role(meta.get("agent_role")))
        .or_else(|| role(meta.get("agent_type")))
        .or_else(|| {
            let has = |name: &str| {
                (meta.get(name).and_then(Value::as_str)).is_some_and(|id| !id.trim().is_empty())
            };
            (has("parent_session_id") || has("parent_thread_id")).then_some(true)
        })
}

/// The session that started this one to work for it, as the original's `readDelegatedParent`:
/// other helpers, such as the reviewer, are nobody's child.
fn parent_of(meta: &Value, session: &str) -> Option<String> {
    let subagent = meta.get("source")?.get("subagent")?.as_object()?;
    let parent = subagent.get("thread_spawn")?.get("parent_thread_id")?;
    let parent = parent.as_str()?.trim().to_lowercase();
    let parent = parent.strip_prefix("codex:").unwrap_or(&parent);
    let fine = subagent.len() == 1 && is_uuid(parent) && is_uuid(thread(session));
    (fine && !parent.eq_ignore_ascii_case(thread(session))).then(|| format!("codex:{parent}"))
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
