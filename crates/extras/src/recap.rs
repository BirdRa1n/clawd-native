//! Footprints (Recap), as upstream `src/recap-event.js`, `recap-metrics.js`, `recap-store.js`,
//! `recap-journal.js`, `recap-aggregate.js` and the query of `recap-runtime.js`.
//!
//! Only counts are kept: when, which agent, local or remote, and which of activity, a started
//! session, a completed turn and a tool call it was. Session ids and dedupe ids become keyed
//! hashes (HMAC-SHA-256 with a salt made on first use); no prompt, path, title or tool name is
//! ever written. Events stay 14 days in `events/<date>.jsonl`; daily sums stay 400 days in
//! `daily-<month>.json`. Files are 0600 in 0700 folders.

use crate::js;
use crate::recap_time::{self as time, Zone};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub const METRIC_ORDER: [&str; 4] = ["activity", "session-start", "turn-complete", "tool-call"];
const SCOPES: [&str; 3] = ["local", "wsl", "remote"];
const MAX_EVENT_BYTES: usize = 512;
const MAX_RECORD_BYTES: usize = 2048;
pub const EVENT_RETENTION_DAYS: i64 = 14;
pub const DAILY_RETENTION_DAYS: i64 = 400;
const MAX_FUTURE_SKEW_MS: i64 = 5 * 60_000;
const COUNTED: [&str; 3] = ["sessionsStarted", "turnsCompleted", "toolCalls"];

struct Policy {
    fresh_session_source: bool,
    turn_complete: Option<Vec<String>>,
    tool_call: Option<Vec<String>>,
}

/// The original's per-agent policies, recorded by `tools/record-recap.cjs`.
static POLICIES: LazyLock<BTreeMap<String, Policy>> = LazyLock::new(|| {
    let file: Value = serde_json::from_str(include_str!("recap_policies.json")).expect("policies");
    let list = |v: &Value| {
        v.as_array().map(|a| {
            a.iter()
                .filter_map(|e| e.as_str().map(str::to_owned))
                .collect()
        })
    };
    (file["policies"].as_object().expect("policies").iter())
        .map(|(agent, p)| {
            (
                agent.clone(),
                Policy {
                    fresh_session_source: p["sessionStart"] == "fresh-session-source",
                    turn_complete: list(&p["turnCompleteEvents"]),
                    tool_call: list(&p["toolCallEvents"]),
                },
            )
        })
        .collect()
});

/// What an agent can be counted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Support {
    pub sessions_started: bool,
    pub turns_completed: bool,
    pub tool_calls: bool,
}

impl Support {
    fn of(agent: &str) -> Option<Self> {
        let p = POLICIES.get(agent)?;
        Some(Self {
            sessions_started: p.fresh_session_source,
            turns_completed: p.turn_complete.is_some(),
            tool_calls: p.tool_call.is_some(),
        })
    }

    fn get(&self, metric: &str) -> bool {
        match metric {
            "sessionsStarted" => self.sessions_started,
            "turnsCompleted" => self.turns_completed,
            _ => self.tool_calls,
        }
    }

    fn to_value(self) -> Value {
        json!({ "sessionsStarted": self.sessions_started, "turnsCompleted": self.turns_completed, "toolCalls": self.tool_calls })
    }

    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            sessions_started: value.get("sessionsStarted")?.as_bool()?,
            turns_completed: value.get("turnsCompleted")?.as_bool()?,
            tool_calls: value.get("toolCalls")?.as_bool()?,
        })
    }
}

/// `getMetricSupport`, in the original's JSON shape.
pub fn support(agent: &str) -> Value {
    Support::of(agent).map_or(Value::Null, Support::to_value)
}

/// What a hook event is.
#[derive(Clone, Debug, Default)]
pub struct Input<'a> {
    pub agent: &'a str,
    pub event: &'a str,
    pub session_start_source: Option<&'a str>,
    /// The state machine accepted the stop as a finished turn.
    pub completion_accepted: bool,
    pub subagent: bool,
    /// `permission` or `tool-call`, when the event says.
    pub boundary: Option<&'a str>,
    pub raw_session_id: Option<&'a str>,
}

fn reusable_default(id: Option<&str>) -> bool {
    let id = id.unwrap_or_default().trim().to_lowercase();
    id.is_empty() || id == "default" || id.ends_with(":default")
}

/// `mapRecapMetrics`: the metrics an event counts for, or `None` for an agent without a policy.
pub fn map_metrics(input: &Input) -> Option<Vec<&'static str>> {
    let policy = POLICIES.get(input.agent)?;
    if input.event.is_empty() {
        return None;
    }
    let has = |list: &Option<Vec<String>>| {
        list.as_ref()
            .is_some_and(|l| l.iter().any(|e| e == input.event))
    };
    let mut metrics = vec!["activity"];
    if policy.fresh_session_source
        && input.event == "SessionStart"
        && matches!(input.session_start_source, Some("startup" | "clear"))
        && !reusable_default(input.raw_session_id)
        && !input.subagent
    {
        metrics.push("session-start");
    }
    if input.completion_accepted && !input.subagent && has(&policy.turn_complete) {
        metrics.push("turn-complete");
    }
    if input.boundary != Some("permission")
        && ((input.boundary == Some("tool-call")
            && input.agent == "kimi-cli"
            && input.event == "PermissionRequest")
            || has(&policy.tool_call))
    {
        metrics.push("tool-call");
    }
    Some(metrics)
}

/// `createCanonicalRecapEvent`: only the allowlisted fields, or `None`.
pub fn canonical(input: &Value) -> Option<Value> {
    let at = input.get("occurredAt")?.as_f64()?;
    if at < 0.0 || at.fract() != 0.0 || at > 9_007_199_254_740_991.0 {
        return None;
    }
    let agent = input
        .get("agentId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if agent.is_empty() || agent.chars().count() > 80 || agent.contains(['\0', '\r', '\n']) {
        return None;
    }
    let scope = input
        .get("scope")
        .and_then(Value::as_str)
        .filter(|s| SCOPES.contains(s))?;
    let given = input.get("metrics")?.as_array()?;
    let mut seen = BTreeSet::new();
    for metric in given {
        let metric = metric.as_str().filter(|m| METRIC_ORDER.contains(m))?;
        seen.insert(metric);
    }
    if !seen.contains("activity") {
        return None;
    }
    let metrics: Vec<&str> = METRIC_ORDER
        .into_iter()
        .filter(|m| seen.contains(m))
        .collect();
    let event =
        json!({ "occurredAt": at as i64, "agentId": agent, "scope": scope, "metrics": metrics });
    (event.to_string().len() <= MAX_EVENT_BYTES).then_some(event)
}

/// Ids that only ever become hashes.
#[derive(Clone, Debug, Default)]
pub struct Identity {
    pub scope_id: Option<String>,
    pub session_id: Option<String>,
    pub dedupe_id: Option<String>,
    pub session_start_partial: bool,
}

fn base64url(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ABC[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

fn unbase64url(text: &str) -> Option<Vec<u8>> {
    let mut bits = 0u32;
    let mut count = 0;
    let mut out = Vec::new();
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(v);
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

fn valid_hash(value: &Value) -> bool {
    value.as_str().is_some_and(|h| {
        h.strip_prefix("hmac:").is_some_and(|rest| {
            (40..=64).contains(&rest.len())
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    })
}

fn valid_zone_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+-/".contains(&b))
}

/// `normalizePersistedRecord`: a journal line exactly as it may be, or `None`.
pub fn normalize_record(value: &Value) -> Option<Value> {
    let event = canonical(value)?;
    let date = value.get("localDate")?.as_str()?;
    time::parse_date(date)?;
    let zone = value
        .get("timeZoneId")?
        .as_str()
        .filter(|z| valid_zone_id(z))?;
    let offset = value
        .get("utcOffsetMinutes")?
        .as_i64()
        .filter(|o| o.abs() <= 24 * 60)?;
    let hour = value
        .get("localHour")?
        .as_i64()
        .filter(|h| (0..=23).contains(h))?;
    if !valid_hash(&value["scopeKeyHash"]) {
        return None;
    }
    for key in ["sessionKeyHash", "dedupeKeyHash"] {
        if value.get(key).is_some_and(|h| !valid_hash(h)) {
            return None;
        }
    }
    if value
        .get("sessionStartPartial")
        .is_some_and(|p| !p.is_boolean())
    {
        return None;
    }
    let at = event["occurredAt"].as_i64()?;
    let fixed = time::Fixed {
        id: zone.into(),
        minutes: offset as i32,
    };
    let local = time::local(at, &fixed);
    if local.date != date || i64::from(local.hour) != hour {
        return None;
    }
    let support = Support::read(value.get("support")?)?;
    let mut record = Map::new();
    record.insert("schemaVersion".into(), 1.into());
    record.insert("occurredAt".into(), at.into());
    record.insert("timeZoneId".into(), zone.into());
    record.insert("utcOffsetMinutes".into(), offset.into());
    record.insert("localDate".into(), date.into());
    record.insert("localHour".into(), hour.into());
    record.insert("agentId".into(), event["agentId"].clone());
    record.insert("scope".into(), event["scope"].clone());
    record.insert("scopeKeyHash".into(), value["scopeKeyHash"].clone());
    record.insert("metrics".into(), event["metrics"].clone());
    record.insert("support".into(), support.to_value());
    for key in ["sessionKeyHash", "dedupeKeyHash"] {
        if let Some(hash) = value.get(key) {
            record.insert(key.into(), hash.clone());
        }
    }
    if value["sessionStartPartial"] == true {
        record.insert("sessionStartPartial".into(), true.into());
    }
    let record = Value::Object(record);
    (record.to_string().len() <= MAX_RECORD_BYTES).then_some(record)
}

/// One agent and scope's counts for a day. `None` is a metric the agent cannot report.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub agent: String,
    pub scope: String,
    pub sessions_started: Option<u64>,
    pub turns_completed: Option<u64>,
    pub tool_calls: Option<u64>,
    pub activity: u64,
    pub support: Support,
    pub sessions_partial: bool,
    pub hours: [u64; 24],
}

impl Row {
    fn new(agent: &str, scope: &str, support: Support) -> Self {
        let count = |on: bool| on.then_some(0);
        Self {
            agent: agent.into(),
            scope: scope.into(),
            sessions_started: count(support.sessions_started),
            turns_completed: count(support.turns_completed),
            tool_calls: count(support.tool_calls),
            activity: 0,
            support,
            sessions_partial: !support.sessions_started,
            hours: [0; 24],
        }
    }

    fn metric(&mut self, name: &str) -> &mut Option<u64> {
        match name {
            "sessionsStarted" => &mut self.sessions_started,
            "turnsCompleted" => &mut self.turns_completed,
            _ => &mut self.tool_calls,
        }
    }

    fn unsupport(&mut self, name: &str) {
        match name {
            "sessionsStarted" => self.support.sessions_started = false,
            "turnsCompleted" => self.support.turns_completed = false,
            _ => self.support.tool_calls = false,
        }
        *self.metric(name) = None;
    }

    pub fn to_value(&self) -> Value {
        let n = |v: Option<u64>| v.map_or(Value::Null, Value::from);
        json!({
            "agentId": self.agent, "scope": self.scope,
            "metrics": {
                "sessionsStarted": n(self.sessions_started), "turnsCompleted": n(self.turns_completed),
                "toolCalls": n(self.tool_calls), "activityEvents": self.activity,
            },
            "support": self.support.to_value(),
            "sessionsStartedPartial": self.sessions_partial,
            "hours": self.hours,
        })
    }

    fn read(value: &Value) -> Option<Self> {
        let agent = value["agentId"]
            .as_str()
            .filter(|a| POLICIES.contains_key(*a))?;
        let scope = value["scope"].as_str().filter(|s| SCOPES.contains(s))?;
        let support = Support::read(&value["support"])?;
        let mut row = Self::new(agent, scope, support);
        for name in COUNTED {
            let given = &value["metrics"][name];
            match (support.get(name), given.as_u64()) {
                (true, Some(n)) => *row.metric(name) = Some(n),
                (false, None) if given.is_null() => {}
                _ => return None,
            }
        }
        row.activity = value["metrics"]["activityEvents"].as_u64()?;
        let hours = value["hours"].as_array().filter(|h| h.len() == 24)?;
        for (slot, count) in row.hours.iter_mut().zip(hours) {
            *slot = count.as_u64()?;
        }
        row.sessions_partial = !support.sessions_started || value["sessionsStartedPartial"] == true;
        Some(row)
    }

    fn add(&mut self, other: &Row) {
        for name in COUNTED {
            if !self.support.get(name) || !other.support.get(name) {
                self.unsupport(name);
            } else {
                let theirs = (*other.clone().metric(name)).unwrap_or(0);
                if let Some(mine) = self.metric(name) {
                    *mine += theirs;
                }
            }
        }
        self.activity += other.activity;
        self.sessions_partial |= other.sessions_partial;
        for (a, b) in self.hours.iter_mut().zip(other.hours) {
            *a += b;
        }
    }
}

/// One local day's sums.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    /// By `agent\0scope`.
    pub rows: BTreeMap<String, Row>,
    pub capacities: [u32; 24],
}

impl Day {
    /// `applyRecordToDay`. `capacities` is the day's shape in the record's zone.
    pub fn apply(&mut self, record: &Value, capacities: [u32; 24]) {
        for (have, new) in self.capacities.iter_mut().zip(capacities) {
            *have = (*have).max(new);
        }
        let agent = record["agentId"].as_str().unwrap_or_default();
        let scope = record["scope"].as_str().unwrap_or_default();
        let support = Support::read(&record["support"]).unwrap_or(Support {
            sessions_started: false,
            turns_completed: false,
            tool_calls: false,
        });
        let row = (self.rows.entry(format!("{agent}\0{scope}")))
            .or_insert_with(|| Row::new(agent, scope, support));
        for name in COUNTED {
            if !row.support.get(name) || !support.get(name) {
                row.unsupport(name);
            }
        }
        if !row.support.sessions_started {
            row.sessions_partial = true;
        }
        row.activity += 1;
        if let Some(hour) = record["localHour"].as_u64() {
            row.hours[hour as usize % 24] += 1;
        }
        let metrics = record["metrics"].as_array().cloned().unwrap_or_default();
        for (metric, name) in [
            ("session-start", "sessionsStarted"),
            ("turn-complete", "turnsCompleted"),
            ("tool-call", "toolCalls"),
        ] {
            if metrics.iter().any(|m| m == metric)
                && let Some(count) = row.metric(name)
            {
                *count += 1;
            }
        }
        if record["sessionStartPartial"] == true {
            row.sessions_partial = true;
        }
    }

    pub fn to_value(&self) -> Value {
        let rows: Map<String, Value> = self
            .rows
            .iter()
            .map(|(k, r)| (k.clone(), r.to_value()))
            .collect();
        json!({ "rows": rows, "hourCapacities": self.capacities })
    }

    fn read(value: &Value) -> Option<Self> {
        let caps = value["hourCapacities"]
            .as_array()
            .filter(|c| c.len() == 24)?;
        let mut day = Day::default();
        for (slot, c) in day.capacities.iter_mut().zip(caps) {
            *slot = c.as_u64().filter(|m| *m <= 24 * 60)? as u32;
        }
        for candidate in value["rows"]
            .as_object()
            .into_iter()
            .flat_map(|r| r.values())
        {
            let Some(row) = Row::read(candidate) else {
                continue;
            };
            let key = format!("{}\0{}", row.agent, row.scope);
            match day.rows.get_mut(&key) {
                Some(existing) => existing.add(&row),
                None => {
                    day.rows.insert(key, row);
                }
            }
        }
        Some(day)
    }
}

/// The days of a period, and their totals by agent; `—` for what an agent cannot measure.
#[derive(Clone, Debug)]
pub struct Summary {
    pub start: String,
    pub end: String,
    pub days: Vec<(String, Day)>,
    /// One row per agent, all scopes together.
    pub agents: Vec<Row>,
    pub total: Option<Row>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellState {
    /// Only fills the grid.
    Blank,
    /// An hour that did not exist, as the clock changed.
    Gap,
    Future,
    /// Before Footprints began to record.
    NotStarted,
    /// Nothing was recorded: no activity, or the app was closed.
    Nothing,
    Activity,
}

/// An hour or a day of the activity grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub date: String,
    pub hour: Option<u32>,
    pub state: CellState,
    /// Signals by agent, the most active first.
    pub counts: Vec<(String, u64)>,
}

impl Cell {
    /// Of one agent, or of all.
    pub fn count(&self, agent: Option<&str>) -> u64 {
        (self.counts.iter())
            .filter(|(name, _)| agent.is_none_or(|agent| agent == name))
            .map(|(_, count)| count)
            .sum()
    }
}

/// How dark a square is, from 0 to 3, as the original.
pub fn depth(count: u64) -> u8 {
    match count {
        0 => 0,
        1..=8 => 1,
        9..=25 => 2,
        _ => 3,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub columns: usize,
    /// Row by row.
    pub cells: Vec<Cell>,
    pub today: String,
}

/// A count as the screens show it.
pub fn shown(count: Option<u64>) -> String {
    count.map_or_else(|| "—".to_owned(), |n| n.to_string())
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(std::io::Error::other("recap folder is not a plain folder"));
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

/// The Recap data in one folder.
pub struct Recap {
    root: PathBuf,
    salt: Vec<u8>,
    pub created_at: i64,
    months: BTreeMap<String, BTreeMap<String, Day>>,
    dirty: BTreeSet<String>,
    seen_dedupe: HashMap<String, String>,
}

impl Recap {
    /// Opens or starts the data in `root`. Old data whose salt is gone is never mixed with a new
    /// salt: it must be cleared first.
    pub fn open(root: &Path, now_ms: i64, zone: &dyn Zone) -> Result<Self, String> {
        private_dir(root).map_err(|e| e.to_string())?;
        private_dir(&root.join("events")).map_err(|e| e.to_string())?;
        let meta_path = root.join("meta.json");
        let meta = js::read_json(&meta_path);
        let salt = meta.as_ref().and_then(|m| {
            let salt = m["hmacSalt"].as_str()?;
            let fine = m["schemaVersion"] == 1
                && m["createdAt"].as_i64().is_some_and(|c| c >= 0)
                && (40..=64).contains(&salt.len());
            fine.then(|| (unbase64url(salt), m["createdAt"].as_i64().unwrap_or(now_ms)))
        });
        let (salt, created_at) = match salt {
            Some((Some(salt), created)) => (salt, created),
            _ => {
                let old_events = fs::read_dir(root.join("events"))
                    .map(|d| d.count() > 0)
                    .unwrap_or(false);
                let old_daily = (fs::read_dir(root).into_iter().flatten().flatten())
                    .any(|e| e.file_name().to_string_lossy().starts_with("daily-"));
                if meta_path.exists() || old_events || old_daily {
                    return Err(
                        "recap identity metadata is unavailable; clear recap data to reset it"
                            .into(),
                    );
                }
                let salt = js::random_bytes(32);
                let local = time::local(now_ms, zone);
                let meta = json!({
                    "schemaVersion": 1, "createdAt": now_ms,
                    "createdLocalTime": { "timeZoneId": zone.id(), "localDate": local.date, "localHour": local.hour },
                    "hmacSalt": base64url(&salt),
                    "retention": { "eventDays": EVENT_RETENTION_DAYS, "dailyDays": DAILY_RETENTION_DAYS },
                });
                js::write_private(&meta_path, format!("{meta}\n").as_bytes())
                    .map_err(|e| e.to_string())?;
                (salt, now_ms)
            }
        };
        let mut recap = Self {
            root: root.to_path_buf(),
            salt,
            created_at,
            months: BTreeMap::new(),
            dirty: BTreeSet::new(),
            seen_dedupe: HashMap::new(),
        };
        recap.load();
        Ok(recap)
    }

    fn load(&mut self) {
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(month) = name
                .strip_prefix("daily-")
                .and_then(|n| n.strip_suffix(".json"))
            else {
                continue;
            };
            let Some(parsed) = js::read_json(&entry.path()) else {
                continue;
            };
            if parsed["schemaVersion"] != 2 || parsed["month"] != month {
                continue;
            }
            let mut days = BTreeMap::new();
            for (date, value) in parsed["days"].as_object().into_iter().flatten() {
                if !date.starts_with(&format!("{month}-")) || time::parse_date(date).is_none() {
                    continue;
                }
                if let Some(day) = Day::read(value) {
                    days.insert(date.clone(), day);
                }
            }
            self.months.insert(month.to_owned(), days);
        }
    }

    /// `hmac(namespace, ...values)` of the original's store.
    pub fn hmac(&self, namespace: &str, values: &[&str]) -> String {
        let mut mac = <Hmac<sha2::Sha256> as KeyInit>::new_from_slice(&self.salt).expect("any key");
        mac.update(namespace.as_bytes());
        for value in values {
            mac.update(b"\0");
            mac.update(value.as_bytes());
        }
        format!("hmac:{}", base64url(&mac.finalize().into_bytes()))
    }

    /// `buildRecord`: the journal line for an event.
    pub fn build(&self, event: &Value, identity: &Identity, zone: &dyn Zone) -> Option<Value> {
        let event = canonical(event)?;
        let at = event["occurredAt"].as_i64()?;
        let agent = event["agentId"].as_str()?;
        let scope = event["scope"].as_str()?;
        let local = time::local(at, zone);
        let profile = agent == "codex"
            && (identity.scope_id.as_deref()).is_some_and(|s| {
                s.strip_prefix("codex-profile:")
                    .is_some_and(|p| !p.is_empty())
            });
        let scope_id = if scope == "local" {
            if profile {
                identity.scope_id.clone().unwrap_or_default()
            } else {
                "local".into()
            }
        } else {
            identity.scope_id.clone().unwrap_or_else(|| scope.into())
        };
        let mut record = json!({
            "schemaVersion": 1, "occurredAt": at, "timeZoneId": zone.id(),
            "utcOffsetMinutes": local.offset, "localDate": local.date, "localHour": local.hour,
            "agentId": agent, "scope": scope,
            "scopeKeyHash": self.hmac("scope", &[scope, &scope_id]),
            "metrics": event["metrics"], "support": support(agent),
        });
        if let Some(session) = &identity.session_id {
            record["sessionKeyHash"] = self
                .hmac("session", &[agent, scope, &scope_id, session])
                .into();
        }
        if let Some(dedupe) = &identity.dedupe_id {
            let session = identity.session_id.as_deref().unwrap_or_default();
            record["dedupeKeyHash"] = self
                .hmac("dedupe", &[agent, scope, &scope_id, session, dedupe])
                .into();
        }
        if identity.session_start_partial {
            record["sessionStartPartial"] = true.into();
        }
        normalize_record(&record)
    }

    fn event_path(&self, date: &str) -> PathBuf {
        self.root.join("events").join(format!("{date}.jsonl"))
    }

    /// Adds an event; `false` when it is refused, a duplicate, or outside the last 14 days.
    pub fn record(
        &mut self,
        event: &Value,
        identity: &Identity,
        now_ms: i64,
        zone: &dyn Zone,
    ) -> Result<bool, String> {
        let Some(record) = self.build(event, identity, zone) else {
            return Ok(false);
        };
        if record["occurredAt"].as_i64().unwrap_or(0) > now_ms + MAX_FUTURE_SKEW_MS {
            return Ok(false);
        }
        let date = record["localDate"].as_str().unwrap_or_default().to_owned();
        let today = time::local(now_ms, zone).date;
        let oldest = time::add_days(&today, -(EVENT_RETENTION_DAYS - 1)).unwrap_or_default();
        if date < oldest || date > today {
            return Ok(false);
        }
        if let Some(hash) = record["dedupeKeyHash"].as_str() {
            if self.seen_dedupe.contains_key(hash) {
                return Ok(false);
            }
            self.seen_dedupe.insert(hash.into(), date.clone());
        }
        self.append(&record).map_err(|e| e.to_string())?;
        let capacities = time::day_capacities(&date, zone).unwrap_or([60; 24]);
        let month = date[..7].to_owned();
        (self
            .months
            .entry(month.clone())
            .or_default()
            .entry(date)
            .or_default())
        .apply(&record, capacities);
        self.dirty.insert(month);
        Ok(true)
    }

    fn append(&self, record: &Value) -> std::io::Result<()> {
        use std::io::Write;
        let path = self.event_path(record["localDate"].as_str().unwrap_or_default());
        let meta = fs::symlink_metadata(&path);
        if meta.as_ref().is_ok_and(|m| !m.is_file()) {
            return Err(std::io::Error::other("recap journal is not a plain file"));
        }
        let needs_newline = fs::read(&path)
            .ok()
            .is_some_and(|b| b.last().is_some_and(|l| *l != b'\n'));
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&path)?;
        let prefix = if needs_newline { "\n" } else { "" };
        writeln!(file, "{prefix}{record}")
    }

    /// The journal's valid lines for a day, without duplicates.
    pub fn read_day(&self, date: &str) -> Vec<Value> {
        let Ok(text) = fs::read_to_string(self.event_path(date)) else {
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for line in text
            .lines()
            .filter(|l| !l.trim().is_empty() && l.len() <= MAX_RECORD_BYTES)
        {
            let Some(record) = serde_json::from_str::<Value>(line)
                .ok()
                .as_ref()
                .and_then(normalize_record)
            else {
                continue;
            };
            if record["localDate"] != date {
                continue;
            }
            if let Some(hash) = record["dedupeKeyHash"].as_str()
                && !seen.insert(hash.to_owned())
            {
                continue;
            }
            out.push(record);
        }
        out
    }

    /// Drops events older than 14 days and sums older than 400, and saves the sums.
    pub fn prune_and_flush(&mut self, now_ms: i64, zone: &dyn Zone) -> std::io::Result<()> {
        let today = time::local(now_ms, zone).date;
        let oldest_event = time::add_days(&today, -(EVENT_RETENTION_DAYS - 1)).unwrap_or_default();
        for entry in fs::read_dir(self.root.join("events"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(date) = name.strip_suffix(".jsonl")
                && time::parse_date(date).is_some()
                && date < oldest_event.as_str()
            {
                let _ = fs::remove_file(entry.path());
            }
        }
        self.seen_dedupe.retain(|_, date| *date >= oldest_event);
        let oldest_day = time::add_days(&today, -(DAILY_RETENTION_DAYS - 1)).unwrap_or_default();
        for (month, days) in &mut self.months {
            let before = days.len();
            days.retain(|date, _| *date >= oldest_day);
            if days.len() != before {
                self.dirty.insert(month.clone());
            }
        }
        self.flush()
    }

    pub fn flush(&mut self) -> std::io::Result<()> {
        for month in std::mem::take(&mut self.dirty) {
            let path = self.root.join(format!("daily-{month}.json"));
            let days = self.months.get(&month).filter(|d| !d.is_empty());
            match days {
                None => {
                    let _ = fs::remove_file(&path);
                }
                Some(days) => {
                    let days: Map<String, Value> = days
                        .iter()
                        .map(|(d, day)| (d.clone(), day.to_value()))
                        .collect();
                    let body = json!({ "schemaVersion": 2, "month": month, "days": days });
                    js::write_private(&path, format!("{body}\n").as_bytes())?;
                }
            }
        }
        Ok(())
    }

    /// A day's sums, empty when nothing was recorded.
    pub fn day(&self, date: &str) -> Day {
        (self.months.get(date.get(..7).unwrap_or_default()))
            .and_then(|m| m.get(date))
            .cloned()
            .unwrap_or_default()
    }

    /// `today`, `week`, `month` or `year`, up to now.
    pub fn summary(&self, period: &str, now_ms: i64, zone: &dyn Zone) -> Option<Summary> {
        let today = time::local(now_ms, zone).date;
        let (start, end) = time::range(period, &today)?;
        let mut days = Vec::new();
        let mut date = start.clone();
        while date <= end {
            days.push((date.clone(), self.day(&date)));
            date = time::add_days(&date, 1)?;
        }
        let mut agents: Vec<Row> = Vec::new();
        for (_, day) in &days {
            for row in day.rows.values() {
                match agents.iter_mut().find(|a| a.agent == row.agent) {
                    Some(have) => have.add(row),
                    None => {
                        let mut row = row.clone();
                        row.scope = "all".into();
                        agents.push(row);
                    }
                }
            }
        }
        let total = agents.iter().cloned().reduce(|mut a, b| {
            a.add(&b);
            a.agent = "all".into();
            a
        });
        Some(Summary {
            start,
            end,
            days,
            agents,
            total,
        })
    }

    /// The squares of a period, as the original's activity grid: the hours of today or of each
    /// day of the week, or the days of the month or of each month of the year.
    pub fn grid(&self, period: &str, now_ms: i64, zone: &dyn Zone) -> Option<Grid> {
        let now = time::local(now_ms, zone);
        let started = time::local(self.created_at, zone);
        let (year, month, _) = time::parse_date(&now.date)?;
        let (start, _) = time::range(period, &now.date)?;
        let mut cells = Vec::new();
        let blank = || Cell {
            date: String::new(),
            hour: None,
            state: CellState::Blank,
            counts: Vec::new(),
        };
        let cell = |date: &str, hour: Option<u32>, day: &Day, lengths: &[u32; 24]| {
            let mut counts: BTreeMap<&str, u64> = BTreeMap::new();
            for row in day.rows.values() {
                let count = hour.map_or(row.activity, |hour| row.hours[hour as usize]);
                if count > 0 {
                    *counts.entry(&row.agent).or_default() += count;
                }
            }
            let mut counts: Vec<(String, u64)> = (counts.into_iter())
                .map(|(agent, count)| (agent.to_owned(), count))
                .collect();
            counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            let at = (date, hour.unwrap_or(0));
            // A day counts from its first to its last hour.
            let today = (now.date.as_str(), hour.map_or(0, |_| now.hour));
            let first = (started.date.as_str(), hour.map_or(0, |_| started.hour));
            let state = if !counts.is_empty() {
                CellState::Activity
            } else if hour.is_some_and(|hour| lengths[hour as usize] == 0) {
                CellState::Gap
            } else if at > today {
                CellState::Future
            } else if at < first {
                CellState::NotStarted
            } else {
                CellState::Nothing
            };
            Cell {
                date: date.to_owned(),
                hour,
                state,
                counts,
            }
        };
        let hours = |date: &str, cells: &mut Vec<Cell>| {
            let (day, lengths) = (self.day(date), time::day_capacities(date, zone)?);
            cells.extend((0..24).map(|hour| cell(date, Some(hour), &day, &lengths)));
            Some(())
        };
        let days_in = |month: u32| {
            let next = if month == 12 {
                time::days_from_civil(year + 1, 1, 1)
            } else {
                time::days_from_civil(year, month + 1, 1)
            };
            (next - time::days_from_civil(year, month, 1)) as u32
        };
        let whole = |month, day| {
            let date = time::format_date(year, month, day);
            cell(&date, None, &self.day(&date), &[60; 24])
        };
        let columns = match period {
            "today" => {
                hours(&now.date, &mut cells)?;
                24
            }
            "week" => {
                for at in 0..7 {
                    hours(&time::add_days(&start, at)?, &mut cells)?;
                }
                24
            }
            "month" => {
                let weekday = (time::days_from_civil(year, month, 1) + 3).rem_euclid(7);
                cells.extend((0..weekday).map(|_| blank()));
                cells.extend((1..=days_in(month)).map(|day| whole(month, day)));
                7
            }
            _ => {
                for month in 1..=12 {
                    let days = days_in(month);
                    cells.extend((1..=31).map(|day| match day <= days {
                        true => whole(month, day),
                        false => blank(),
                    }));
                }
                31
            }
        };
        Some(Grid {
            columns,
            cells,
            today: now.date,
        })
    }

    /// Deletes every Recap file; the next start makes a new salt.
    pub fn clear(root: &Path) -> std::io::Result<()> {
        match fs::remove_dir_all(root) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// Puts a recording's salt in place, for tests that compare hashes with the original's.
pub fn plant_salt(root: &Path, salt: &str, created_at: i64) -> std::io::Result<()> {
    private_dir(root)?;
    let meta = json!({ "schemaVersion": 1, "createdAt": created_at, "hmacSalt": salt });
    js::write_private(&root.join("meta.json"), meta.to_string().as_bytes())
}
