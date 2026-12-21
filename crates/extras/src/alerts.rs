//! Quota alerts, as upstream `src/quota-alerts.js`: a notice when a window's remaining share
//! falls to a threshold (20% and 10% unless chosen), one per threshold per window, and an
//! optional notice when a window that ran low has reset.
//!
//! Only numbers confirmed after the app started count, never cached or stale ones. The history
//! file keeps hashed keys only, never hosts or sessions. A notice that could not be shown is
//! tried again after 30 s, doubling to 15 min.

use crate::js;
use serde_json::{Map, Value, json};
use sha2::Digest;
use std::path::{Path, PathBuf};

pub const DEFAULT_THRESHOLDS: [i64; 2] = [20, 10];
const MAX_AGE_MS: f64 = 10.0 * 60_000.0;
const HISTORY_RETENTION_MS: f64 = 60.0 * 24.0 * 3_600_000.0;
const MAX_RESET_AHEAD_MS: f64 = 45.0 * 24.0 * 3_600_000.0;
const MAX_RECORDS: usize = 256;
const MAX_HISTORY_BYTES: u64 = 256 * 1024;
const RETRY_BASE_MS: f64 = 30_000.0;
const RETRY_CAP_MS: f64 = 15.0 * 60_000.0;
const MAX_SOURCES: usize = 12;

/// The windows that can alert, by provider. DeepSeek's balance has no window.
pub const PROVIDER_WINDOWS: [(&str, &[&str]); 5] = [
    (
        "antigravityQuota",
        &[
            "geminiFiveHour",
            "geminiWeekly",
            "thirdPartyFiveHour",
            "thirdPartyWeekly",
        ],
    ),
    ("claudeQuota", &["claudeFiveHour", "claudeWeekly"]),
    ("codexQuota", &["codexFiveHour", "codexWeekly"]),
    ("codexSparkQuota", &["codexFiveHour", "codexWeekly"]),
    ("kimiQuota", &["kimiFiveHour", "kimiWeekly"]),
];

/// `normalizeQuotaAlertThresholds`: whole numbers from 1 to 99, highest first, five at most.
pub fn normalize_thresholds(value: &Value) -> Vec<i64> {
    let Some(items) = value.as_array() else {
        return DEFAULT_THRESHOLDS.to_vec();
    };
    let mut out: Vec<i64> = Vec::new();
    for item in items {
        if let Some(n) = item.as_f64()
            && n.fract() == 0.0
            && n > 0.0
            && n < 100.0
            && !out.contains(&(n as i64))
        {
            out.push(n as i64);
        }
    }
    out.sort_by(|a, b| b.cmp(a));
    out.truncate(5);
    if out.is_empty() {
        DEFAULT_THRESHOLDS.to_vec()
    } else {
        out
    }
}

/// The settings the alerts follow.
#[derive(Clone, Debug)]
pub struct Config {
    pub enabled: bool,
    pub thresholds: Value,
    pub recovery: bool,
    /// Do Not Disturb.
    pub suppressed: bool,
}

#[derive(Clone, Debug)]
struct Record {
    key: String,
    reset_at: f64,
    observed_at: f64,
    remaining: f64,
    notified: Vec<i64>,
    low_observed_at: f64,
    recovery_pending: bool,
    recovered: bool,
    /// Tells a window from the one that replaced it.
    generation: u64,
}

impl Record {
    fn to_value(&self) -> Value {
        json!({
            "key": self.key,
            "resetAt": js::whole(self.reset_at),
            "observedAt": js::whole(self.observed_at),
            "remainingPercent": js::whole(self.remaining),
            "notified": self.notified,
            "lowObservedAt": js::whole(self.low_observed_at),
            "recoveryPending": self.recovery_pending,
            "recovered": self.recovered,
        })
    }
}

struct Failure {
    generation: u64,
    candidate: String,
    attempts: u32,
    next_attempt_at: f64,
}

pub struct Alerts {
    path: Option<PathBuf>,
    started_at: f64,
    records: Vec<Record>,
    failures: Vec<(String, Failure)>,
    dirty: bool,
    generations: u64,
}

fn cached(value: &Value) -> bool {
    value["cached"] == true
        || value["fromCache"] == true
        || value["stale"] == true
        || value["fresh"] == false
}

fn history_key(source: &str, provider: &str, window: &str, minutes: Option<f64>) -> String {
    let minutes = minutes.map_or(Value::Null, js::whole);
    let text =
        serde_json::to_string(&json!([source, provider, window, minutes])).unwrap_or_default();
    js::hex(&sha2::Sha256::digest(text.as_bytes()))
}

fn controls(text: &str) -> bool {
    text.chars().any(|c| matches!(c as u32, 0..=0x1f | 0x7f))
}

impl Alerts {
    /// Starts now; reads the history at `path` when there is one.
    pub fn open(path: Option<&Path>, now_ms: f64) -> Self {
        let mut alerts = Self {
            path: path.map(Path::to_path_buf),
            started_at: now_ms,
            records: Vec::new(),
            failures: Vec::new(),
            dirty: false,
            generations: 0,
        };
        alerts.load(now_ms);
        alerts
    }

    fn load(&mut self, now_ms: f64) {
        let Some(path) = &self.path else { return };
        if std::fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_HISTORY_BYTES) {
            return;
        }
        let Some(raw) = js::read_json(path) else {
            return;
        };
        if raw["version"] != 1 {
            return;
        }
        let Some(records) = raw["records"].as_array() else {
            return;
        };
        for record in records.iter().take(MAX_RECORDS) {
            let key = record["key"].as_str().unwrap_or_default();
            let hex =
                key.len() == 64 && key.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
            if !record.is_object() || !hex {
                continue;
            }
            let (Some(reset_at), Some(observed_at), Some(remaining)) = (
                js::finite(record.get("resetAt")),
                js::finite(record.get("observedAt")),
                js::finite(record.get("remainingPercent")),
            ) else {
                continue;
            };
            if reset_at <= 0.0 || reset_at > now_ms + MAX_RESET_AHEAD_MS {
                continue;
            }
            if observed_at <= 0.0
                || observed_at > now_ms
                || observed_at + HISTORY_RETENTION_MS <= now_ms
            {
                continue;
            }
            if !(0.0..=100.0).contains(&remaining) {
                continue;
            }
            let low = js::finite(record.get("lowObservedAt"))
                .filter(|low| *low > 0.0 && *low <= observed_at)
                .unwrap_or(0.0);
            let mut notified: Vec<i64> = Vec::new();
            for value in record["notified"].as_array().into_iter().flatten() {
                if let Some(n) = value.as_f64()
                    && n.fract() == 0.0
                    && n > 0.0
                    && n <= 100.0
                    && !notified.contains(&(n as i64))
                {
                    notified.push(n as i64);
                }
            }
            self.generations += 1;
            let record = Record {
                key: key.to_owned(),
                reset_at,
                observed_at,
                remaining,
                notified,
                low_observed_at: low,
                recovery_pending: record["recoveryPending"] == true && low > 0.0,
                recovered: record["recovered"] == true,
                generation: self.generations,
            };
            match self.records.iter_mut().find(|r| r.key == record.key) {
                Some(old) => *old = record,
                None => self.records.push(record),
            }
        }
    }

    fn prune(&mut self, now_ms: f64) {
        let before = self.records.len();
        self.records
            .retain(|record| record.observed_at + HISTORY_RETENTION_MS > now_ms);
        if self.records.len() > MAX_RECORDS {
            let mut by_age: Vec<(f64, String)> = (self.records.iter())
                .map(|r| (r.observed_at, r.key.clone()))
                .collect();
            by_age.sort_by(|a, b| a.0.total_cmp(&b.0));
            let drop: Vec<String> = (by_age.into_iter())
                .take(self.records.len() - MAX_RECORDS)
                .map(|(_, key)| key)
                .collect();
            self.records.retain(|r| !drop.contains(&r.key));
        }
        self.dirty |= self.records.len() != before;
        let records = &self.records;
        self.failures.retain(|(key, failure)| {
            records
                .iter()
                .any(|r| r.key == *key && r.generation == failure.generation)
        });
    }

    /// The history file's contents.
    pub fn saved(&self) -> Value {
        json!({ "version": 1, "records": self.records.iter().map(Record::to_value).collect::<Vec<_>>() })
    }

    /// Saves when something changed.
    pub fn flush(&mut self, now_ms: f64) -> std::io::Result<()> {
        self.prune(now_ms);
        let Some(path) = &self.path else {
            self.dirty = false;
            return Ok(());
        };
        if !self.dirty {
            return Ok(());
        }
        let text = serde_json::to_string(&self.saved()).unwrap_or_default();
        js::write_private(path, text.as_bytes())?;
        self.dirty = false;
        Ok(())
    }

    /// Looks at the store's snapshot (never merged) and shows what is due through `notify`,
    /// which says whether the notice was shown. Returns the notices shown.
    pub fn observe(
        &mut self,
        snapshot: &[Value],
        config: &Config,
        now_ms: f64,
        notify: &mut dyn FnMut(&Value) -> bool,
    ) -> Vec<Value> {
        if !config.enabled || !now_ms.is_finite() {
            return Vec::new();
        }
        let thresholds = normalize_thresholds(&config.thresholds);
        let mut delivered = Vec::new();
        for source in snapshot.iter().take(MAX_SOURCES) {
            let Some(key) = source["sourceKey"].as_str() else {
                continue;
            };
            if !source.is_object() || cached(source) || key.chars().count() > 64 || controls(key) {
                continue;
            }
            for (provider, windows) in PROVIDER_WINDOWS {
                let Some(entry) = source.get(provider) else {
                    continue;
                };
                if !entry.is_object() || cached(entry) || !entry["group"].is_object() {
                    continue;
                }
                for window in windows {
                    let bucket = &entry["group"][*window];
                    self.observe_window(
                        source,
                        provider,
                        window,
                        bucket,
                        config,
                        &thresholds,
                        now_ms,
                        notify,
                        &mut delivered,
                    );
                }
            }
        }
        self.prune(now_ms);
        if !delivered.is_empty() {
            let _ = self.flush(now_ms);
        }
        delivered
    }

    #[allow(clippy::too_many_arguments)]
    fn observe_window(
        &mut self,
        source: &Value,
        provider: &str,
        window: &str,
        bucket: &Value,
        config: &Config,
        thresholds: &[i64],
        now_ms: f64,
        notify: &mut dyn FnMut(&Value) -> bool,
        delivered: &mut Vec<Value>,
    ) {
        if !bucket.is_object() || cached(bucket) || bucket["expired"] == true {
            return;
        }
        let Some(used) =
            js::finite(bucket.get("usedPercent")).filter(|u| (0.0..=100.0).contains(u))
        else {
            return;
        };
        let Some(reset_at) = js::finite(bucket.get("resetAt"))
            .filter(|reset| *reset > now_ms && *reset <= now_ms + MAX_RESET_AHEAD_MS)
        else {
            return;
        };
        let Some(observed_at) = js::finite(bucket.get("lastSeenAt")).filter(|seen| {
            *seen > self.started_at && *seen <= now_ms && *seen + MAX_AGE_MS >= now_ms
        }) else {
            return;
        };
        let minutes = js::finite(bucket.get("windowMinutes")).filter(|m| *m > 0.0);
        let source_key = source["sourceKey"].as_str().unwrap_or_default();
        let key = history_key(source_key, provider, window, minutes);
        let prior = self.records.iter().position(|r| r.key == key);
        if let Some(at) = prior {
            let prior = &self.records[at];
            if observed_at < prior.observed_at || reset_at < prior.reset_at {
                return;
            }
        }
        let remaining = 100.0 - used;
        let at = match prior {
            Some(at) if self.records[at].reset_at == reset_at => {
                let record = &mut self.records[at];
                if record.observed_at != observed_at || record.remaining != remaining {
                    record.observed_at = observed_at;
                    record.remaining = remaining;
                    self.dirty = true;
                }
                at
            }
            _ => {
                // A later reset is a new window; only a low one that has ended arms recovery.
                let follows_low = prior
                    .map(|at| &self.records[at])
                    .filter(|p| p.recovery_pending && p.reset_at <= now_ms)
                    .map(|p| p.low_observed_at);
                self.generations += 1;
                let record = Record {
                    key: key.clone(),
                    reset_at,
                    observed_at,
                    remaining,
                    notified: Vec::new(),
                    low_observed_at: follows_low.unwrap_or(0.0),
                    recovery_pending: follows_low.is_some(),
                    recovered: false,
                    generation: self.generations,
                };
                self.dirty = true;
                match prior {
                    Some(at) => {
                        self.records[at] = record;
                        at
                    }
                    None => {
                        self.records.push(record);
                        self.records.len() - 1
                    }
                }
            }
        };
        let Some(&highest) = thresholds.first() else {
            return;
        };
        let host = source["host"].as_str().map(|host| {
            js::without_controls(host)
                .chars()
                .take(64)
                .collect::<String>()
        });
        let mut common = Map::new();
        common.insert("sourceKey".into(), source_key.into());
        common.insert("host".into(), host.map_or(Value::Null, Value::from));
        common.insert("providerKey".into(), provider.into());
        common.insert("windowKey".into(), window.into());
        common.insert(
            "windowMinutes".into(),
            minutes.map_or(Value::Null, js::whole),
        );
        common.insert("resetAt".into(), js::whole(reset_at));
        common.insert("remainingPercent".into(), js::whole(remaining));
        common.insert("observedAt".into(), js::whole(observed_at));
        if remaining <= highest as f64 {
            let record = &mut self.records[at];
            if !record.recovered
                && (!record.recovery_pending || record.low_observed_at < observed_at)
            {
                record.recovery_pending = true;
                record.low_observed_at = observed_at;
                self.dirty = true;
            }
            let Some(threshold) = (thresholds.iter())
                .rev()
                .find(|t| remaining <= **t as f64 && !record.notified.contains(t))
                .copied()
            else {
                return;
            };
            let mut event = Map::new();
            event.insert("type".into(), "low".into());
            event.extend(common);
            event.insert("threshold".into(), threshold.into());
            let event = Value::Object(event);
            if !self.deliver(&event, config, at, now_ms, notify) {
                return;
            }
            let record = &mut self.records[at];
            for value in thresholds.iter().filter(|v| **v >= threshold) {
                if !record.notified.contains(value) {
                    record.notified.push(*value);
                }
            }
            delivered.push(event);
            self.dirty = true;
            return;
        }
        let record = &self.records[at];
        if config.recovery
            && record.recovery_pending
            && !record.recovered
            && observed_at > record.low_observed_at
        {
            let mut event = Map::new();
            event.insert("type".into(), "recovered".into());
            event.extend(common);
            let event = Value::Object(event);
            if !self.deliver(&event, config, at, now_ms, notify) {
                return;
            }
            let record = &mut self.records[at];
            record.recovery_pending = false;
            record.recovered = true;
            delivered.push(event);
            self.dirty = true;
        }
    }

    fn deliver(
        &mut self,
        event: &Value,
        config: &Config,
        at: usize,
        now_ms: f64,
        notify: &mut dyn FnMut(&Value) -> bool,
    ) -> bool {
        if config.suppressed {
            return false;
        }
        let record = &self.records[at];
        let candidate = format!(
            "{}:{}",
            event["type"].as_str().unwrap_or_default(),
            event
                .get("threshold")
                .map(Value::to_string)
                .unwrap_or_default()
        );
        let previous = self.failures.iter().position(|(key, _)| *key == record.key);
        if let Some(previous) = previous {
            let failure = &self.failures[previous].1;
            if failure.generation == record.generation
                && failure.candidate == candidate
                && now_ms < failure.next_attempt_at
            {
                return false;
            }
        }
        if notify(event) {
            if let Some(previous) = previous {
                self.failures.remove(previous);
            }
            return true;
        }
        let attempts = previous
            .map(|at| &self.failures[at].1)
            .filter(|f| f.generation == record.generation && f.candidate == candidate)
            .map_or(1, |f| (f.attempts + 1).min(10));
        let wait = (RETRY_BASE_MS * 2f64.powi(attempts as i32 - 1)).min(RETRY_CAP_MS);
        let failure = Failure {
            generation: record.generation,
            candidate,
            attempts,
            next_attempt_at: now_ms + wait,
        };
        let key = record.key.clone();
        match previous {
            Some(at) => self.failures[at] = (key, failure),
            None => self.failures.push((key, failure)),
        }
        false
    }
}
