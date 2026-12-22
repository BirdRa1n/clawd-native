//! Account quotas, as upstream `hooks/quota-bucket.js`, `hooks/claude-rate-limits.js`,
//! `src/quota-balance.js` and `src/state-account-quota.js` keep them.
//!
//! A bucket always says how much was *used*, 0 to 100, and when it resets as an absolute time in
//! epoch milliseconds. The store keeps one record per source (this Mac is `""`), takes the newest
//! report and forgets windows that ended long ago. Other agents' sources plug in as [`Provider`]s.

use crate::js;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const CLAUDE_FIELDS: [&str; 2] = ["claudeFiveHour", "claudeWeekly"];

/// The providers the store knows, in the original's order, with their windows.
pub const PROVIDERS: [(&str, &[&str]); 6] = [
    (
        "antigravityQuota",
        &[
            "geminiFiveHour",
            "geminiWeekly",
            "thirdPartyFiveHour",
            "thirdPartyWeekly",
        ],
    ),
    ("claudeQuota", &CLAUDE_FIELDS),
    ("codexQuota", &["codexFiveHour", "codexWeekly"]),
    ("codexSparkQuota", &["codexFiveHour", "codexWeekly"]),
    ("kimiQuota", &["kimiFiveHour", "kimiWeekly"]),
    ("deepseekQuota", &["deepseekBalance"]),
];

const MAX_SOURCES: usize = 12;
const HOST_MAX: usize = 64;
const MAX_RESET_AHEAD_MS: f64 = 45.0 * 24.0 * 3_600_000.0;
const EXPIRED_DROP_AFTER_MS: f64 = 48.0 * 3_600_000.0;
const PROVIDER_RETENTION_MS: f64 = 14.0 * 24.0 * 3_600_000.0;
const SEEN_QUANTUM_MS: f64 = 60_000.0;
const MODEL_ID_MAX: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Cny,
    Usd,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bucket {
    pub used_percent: f64,
    pub window_minutes: Option<f64>,
    pub reset_at: Option<f64>,
    /// When the reporter saw this number.
    pub captured_at: Option<f64>,
    pub amount: Option<f64>,
    pub baseline: Option<f64>,
    pub currency: Option<Currency>,
}

impl Bucket {
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("usedPercent".into(), js::whole(self.used_percent));
        let mut put = |key: &str, value: Option<f64>| {
            if let Some(value) = value {
                out.insert(key.into(), js::whole(value));
            }
        };
        put("windowMinutes", self.window_minutes);
        put("resetAt", self.reset_at);
        put("capturedAt", self.captured_at);
        put("amount", self.amount);
        put("baseline", self.baseline);
        if let Some(currency) = self.currency {
            let name = if currency == Currency::Cny {
                "CNY"
            } else {
                "USD"
            };
            out.insert("currency".into(), name.into());
        }
        Value::Object(out)
    }
}

/// `normalizeQuotaBucket`.
pub fn normalize_bucket(value: &Value) -> Option<Bucket> {
    let value = value.as_object()?;
    let used = js::number(value.get("usedPercent"));
    if !used.is_finite() {
        return None;
    }
    let mut bucket = Bucket {
        used_percent: js::round(used).clamp(0.0, 100.0),
        ..Bucket::default()
    };
    let window = js::number(value.get("windowMinutes"));
    if window.is_finite() && window > 0.0 {
        bucket.window_minutes = Some(js::round(window));
    }
    for (key, slot) in [
        ("resetAt", &mut bucket.reset_at),
        ("capturedAt", &mut bucket.captured_at),
    ] {
        let n = js::number(value.get(key));
        if n.is_finite() {
            *slot = Some(js::round(n));
        }
    }
    for (key, slot) in [
        ("amount", &mut bucket.amount),
        ("baseline", &mut bucket.baseline),
    ] {
        if let Some(n) = js::finite(value.get(key)).filter(|n| *n >= 0.0) {
            *slot = Some(js::two_places(n));
        }
    }
    bucket.currency = match value.get("currency").and_then(Value::as_str) {
        Some("CNY") => Some(Currency::Cny),
        Some("USD") => Some(Currency::Usd),
        _ => None,
    };
    Some(bucket)
}

pub type Group = BTreeMap<String, Bucket>;

/// `normalizeQuotaGroup`: only `fields`, and `None` when none is left.
pub fn normalize_group(value: &Value, fields: &[&str]) -> Option<Group> {
    let value = value.as_object()?;
    let group: Group = fields
        .iter()
        .filter_map(|field| Some((field.to_string(), normalize_bucket(value.get(*field)?)?)))
        .collect();
    (!group.is_empty()).then_some(group)
}

pub fn group_value(group: &Group) -> Value {
    Value::Object(
        (group.iter())
            .map(|(field, bucket)| (field.clone(), bucket.to_value()))
            .collect(),
    )
}

/// `anchorRelativeResetAt`: a countdown as an absolute time, on whole minutes.
pub fn anchor_relative_reset(seconds: &Value, now_ms: f64) -> Option<f64> {
    let seconds = js::number(Some(seconds));
    seconds
        .is_finite()
        .then(|| js::round((now_ms + seconds * 1000.0) / 60_000.0) * 60_000.0)
}

/// `isDrawableBalanceBucket`: money is shown only with an amount, a baseline and a currency.
pub fn drawable_balance(bucket: &Value) -> bool {
    let amount = js::finite(bucket.get("amount")).is_some_and(|n| n >= 0.0);
    let baseline = js::finite(bucket.get("baseline")).is_some_and(|n| n >= 0.0);
    let currency = matches!(
        bucket.get("currency").and_then(Value::as_str),
        Some("CNY" | "USD")
    );
    amount && baseline && currency
}

/// Claude Code's own limits, from what it gives its status line: `rate_limits.five_hour` and
/// `seven_day`, with `used_percentage` and `resets_at` in seconds.
pub fn claude_rate_limits(statusline: &Value) -> Option<Group> {
    let limits = statusline.get("rate_limits")?;
    if limits.is_null() {
        return None;
    }
    let mut out = Map::new();
    for (key, field) in [
        ("five_hour", CLAUDE_FIELDS[0]),
        ("seven_day", CLAUDE_FIELDS[1]),
    ] {
        let Some(bucket) = limits.get(key).filter(|b| b.is_object() || b.is_array()) else {
            continue;
        };
        let used = js::number(bucket.get("used_percentage"));
        if !used.is_finite() {
            continue;
        }
        let mut entry = Map::new();
        entry.insert("usedPercent".into(), Value::from(used));
        let resets = js::number(bucket.get("resets_at"));
        if resets.is_finite() {
            entry.insert("resetAt".into(), Value::from(resets * 1000.0));
        }
        out.insert(field.into(), Value::Object(entry));
    }
    normalize_group(&Value::Object(out), &CLAUDE_FIELDS)
}

/// Codex's own limits, from `rate_limits` in its session log, as the original's
/// `hooks/codex-rate-limits.js`: whose they are, `codexQuota` or `codexSparkQuota`, and the
/// numbers. `spark` says that the turn uses the model with limits of its own. Limits with a name
/// not known here are nobody's.
pub fn codex_rate_limits(
    limits: &Value,
    spark: bool,
    captured_ms: f64,
    now_ms: f64,
) -> Option<(&'static str, Group)> {
    const FIELDS: [&str; 2] = ["codexFiveHour", "codexWeekly"];
    let limits = limits.as_object()?;
    let name = |key: &str| match limits.get(key) {
        None | Some(Value::Null) => Some(String::new()),
        Some(name) => Some(name.as_str()?.trim().to_lowercase()),
    };
    let is_spark = match name("limit_id")?.as_str() {
        "codex_bengalfox" => true,
        "codex" => spark,
        "" => spark || name("limit_name").as_deref() == Some("gpt-5.3-codex-spark"),
        _ => return None,
    };
    let mut out = Map::new();
    for (key, usual) in [("primary", FIELDS[0]), ("secondary", FIELDS[1])] {
        let Some(bucket) = limits.get(key).filter(|b| b.is_object()) else {
            continue;
        };
        let used = js::number(bucket.get("used_percent"));
        if !used.is_finite() {
            continue;
        }
        let mut entry = Map::new();
        entry.insert("usedPercent".into(), used.into());
        entry.insert("capturedAt".into(), captured_ms.into());
        // The window says which limit it is, not its place.
        let window = js::number(bucket.get("window_minutes"));
        let mut field = usual;
        if window.is_finite() && window > 0.0 {
            entry.insert("windowMinutes".into(), window.into());
            field = FIELDS[usize::from(window >= 24.0 * 60.0)];
        }
        let resets = js::number(bucket.get("resets_at"));
        let resets = if resets.is_finite() {
            Some(resets * 1000.0)
        } else {
            (bucket.get("resets_in_seconds")).and_then(|s| anchor_relative_reset(s, now_ms))
        };
        if let Some(resets) = resets {
            entry.insert("resetAt".into(), resets.into());
        }
        if out.contains_key(field) {
            field = FIELDS[usize::from(field == FIELDS[0])];
        }
        out.insert(field.into(), Value::Object(entry));
    }
    let provider = if is_spark {
        "codexSparkQuota"
    } else {
        "codexQuota"
    };
    Some((provider, normalize_group(&Value::Object(out), &FIELDS)?))
}

fn model(statusline: &Value) -> Option<&Value> {
    statusline
        .get("model")
        .filter(|m| m.is_object() || m.is_array())
}

/// The model's name for the session row.
pub fn claude_model_label(statusline: &Value) -> Option<String> {
    let model = model(statusline)?;
    let named = |key| {
        (model.get(key).and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    named("display_name").or_else(|| named("id"))
}

/// The model's id, short and on one line, or nothing.
pub fn claude_model_id(statusline: &Value) -> Option<String> {
    normalize_model_id(model(statusline)?.get("id")?)
}

pub fn normalize_model_id(value: &Value) -> Option<String> {
    let id = value.as_str()?.trim();
    let fine =
        !id.is_empty() && id.chars().count() <= MODEL_ID_MAX && !id.contains(['\0', '\r', '\n']);
    fine.then(|| id.to_owned())
}

/// A source of quota numbers, such as an agent's own service. The other agents' sources are
/// built with those agents; Claude Code's come through its status line instead.
pub trait Provider {
    /// The provider's key in the store, such as `kimiQuota`.
    fn key(&self) -> &str;
    /// The latest numbers, shaped as the store takes them: `{ "<window>": { "usedPercent": … } }`.
    fn fetch(&mut self, now_ms: f64) -> Result<Value, String>;
}

/// Asks `provider` and keeps what it says for this Mac. A failure changes nothing.
pub fn poll(
    store: &mut Store,
    provider: &mut dyn Provider,
    now_ms: f64,
) -> Result<Outcome, String> {
    let group = provider.fetch(now_ms)?;
    let mut quotas = Map::new();
    quotas.insert(provider.key().to_owned(), group);
    Ok(store.update(None, &Value::Object(quotas), now_ms))
}

#[derive(Clone, Debug, PartialEq)]
struct Stored {
    bucket: Bucket,
    seen_at: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Kept {
    group: BTreeMap<String, Stored>,
    updated_at: f64,
    last_seen_at: f64,
}

#[derive(Clone, Debug)]
struct Record {
    host: Option<String>,
    providers: [Option<Kept>; PROVIDERS.len()],
}

/// What an update did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub accepted: bool,
    pub changed: bool,
}

/// The quotas of every source, newest report first, kept in `account-quota.json`.
pub struct Store {
    path: Option<PathBuf>,
    sources: Vec<(String, Record)>,
    dirty: bool,
}

fn clean_host(host: Option<&str>) -> Option<String> {
    let cleaned = js::without_controls(host?);
    let cleaned = cleaned.trim();
    (!cleaned.is_empty()).then(|| cleaned.chars().take(HOST_MAX).collect())
}

fn quantum(ms: f64) -> f64 {
    (ms / SEEN_QUANTUM_MS).floor() * SEEN_QUANTUM_MS
}

fn window_aware(index: usize) -> bool {
    matches!(PROVIDERS[index].0, "codexQuota" | "codexSparkQuota")
}

impl Store {
    /// Reads the file at `path`, when there is one; a missing or broken file is an empty store.
    pub fn open(path: Option<&Path>, now_ms: f64) -> Self {
        let mut store = Self {
            path: path.map(Path::to_path_buf),
            sources: Vec::new(),
            dirty: false,
        };
        if let Some(raw) = path.and_then(js::read_json) {
            store.load(&raw, now_ms);
        }
        store
    }

    fn load(&mut self, raw: &Value, now_ms: f64) {
        let version = js::number(raw.get("version"));
        let old = !version.is_finite() || version < 6.0;
        let entries = raw.get("sources").and_then(Value::as_array);
        for entry in entries.into_iter().flatten() {
            if !entry.is_object() {
                continue;
            }
            if self.sources.len() >= MAX_SOURCES {
                break;
            }
            let host = clean_host(entry.get("host").and_then(Value::as_str));
            let key = match entry.get("sourceKey") {
                Some(Value::String(key)) => clean_host(Some(key)),
                _ => host.clone(),
            };
            let mut record = Record {
                host,
                providers: Default::default(),
            };
            for (index, (provider, fields)) in PROVIDERS.iter().enumerate() {
                let Some(stored) = entry.get(*provider).filter(|s| s.is_object()) else {
                    continue;
                };
                if *provider == "codexQuota" && old {
                    continue;
                }
                let Some(group) =
                    normalize_group(stored.get("group").unwrap_or(&Value::Null), fields)
                else {
                    continue;
                };
                let updated = js::number(stored.get("updatedAt"));
                let last = js::number(stored.get("lastSeenAt"));
                let fallback = if last.is_finite() {
                    last
                } else if updated.is_finite() {
                    updated
                } else {
                    now_ms
                };
                let group: BTreeMap<String, Stored> = (group.into_iter())
                    .map(|(field, bucket)| {
                        let seen =
                            js::number(stored["group"].get(&field).and_then(|b| b.get("seenAt")));
                        let seen_at = if seen.is_finite() { seen } else { fallback };
                        (field, Stored { bucket, seen_at })
                    })
                    .collect();
                let last_seen_at = group.values().map(|s| s.seen_at).fold(f64::MIN, f64::max);
                record.providers[index] = Some(Kept {
                    group,
                    updated_at: if updated.is_finite() { updated } else { now_ms },
                    last_seen_at,
                });
            }
            if record.providers.iter().any(Option::is_some) {
                let key = key.unwrap_or_default();
                match self.sources.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, old)) => *old = record,
                    None => self.sources.push((key, record)),
                }
            }
        }
        self.prune(now_ms);
    }

    /// Forgets windows not confirmed for 14 days or reset more than 48 hours ago.
    pub fn prune(&mut self, now_ms: f64) -> bool {
        let mut pruned = false;
        self.sources.retain_mut(|(_, record)| {
            let mut any = false;
            for slot in &mut record.providers {
                let Some(kept) = slot else { continue };
                let before = kept.group.len();
                kept.group.retain(|_, stored| {
                    let unconfirmed = !stored.seen_at.is_finite()
                        || stored.seen_at + PROVIDER_RETENTION_MS <= now_ms;
                    let reset_long_ago = (stored.bucket.reset_at)
                        .is_some_and(|reset| reset + EXPIRED_DROP_AFTER_MS <= now_ms);
                    !(unconfirmed || reset_long_ago)
                });
                pruned |= kept.group.len() != before;
                if kept.group.is_empty() {
                    *slot = None;
                    pruned = true;
                    continue;
                }
                kept.last_seen_at = kept
                    .group
                    .values()
                    .map(|s| s.seen_at)
                    .fold(f64::MIN, f64::max);
                any = true;
            }
            pruned |= !any;
            any
        });
        self.dirty |= pruned;
        pruned
    }

    /// Takes a report from `source` (`None` for this Mac): `{ "claudeQuota": { "claudeFiveHour": … } }`.
    pub fn update(&mut self, source: Option<&str>, quotas: &Value, now_ms: f64) -> Outcome {
        let key = clean_host(source).unwrap_or_default();
        let host = clean_host(source);
        let at = self.sources.iter().position(|(k, _)| *k == key);
        if at.is_none() && self.sources.len() >= MAX_SOURCES {
            return Outcome {
                accepted: false,
                changed: false,
            };
        }
        let mut record = at.map(|at| self.sources[at].1.clone());
        let mut changed = record.as_ref().is_some_and(|r| r.host != host);
        if let Some(record) = &mut record {
            record.host.clone_from(&host);
        }
        let mut seen_advanced = false;
        let mut accepted_any = false;
        for (index, (provider, fields)) in PROVIDERS.iter().enumerate() {
            let Some(group) = quotas
                .get(*provider)
                .and_then(|g| normalize_group(g, fields))
            else {
                continue;
            };
            let existing = record.as_ref().and_then(|r| r.providers[index].clone());
            let aware = window_aware(index)
                && group
                    .values()
                    .any(|b| b.window_minutes.is_some_and(|w| w > 0.0));
            if aware && let Some(existing) = &existing {
                let incoming = group
                    .values()
                    .filter_map(|b| b.captured_at)
                    .reduce(f64::max);
                let before = (existing.group.values())
                    .filter_map(|s| s.bucket.captured_at)
                    .reduce(f64::max);
                if let (Some(incoming), Some(before)) = (incoming, before)
                    && incoming < before
                {
                    continue;
                }
            }
            let accepted: BTreeMap<String, Bucket> = (group.into_iter())
                .filter(|(field, bucket)| {
                    if let Some(reset) = bucket.reset_at
                        && (reset <= now_ms || reset > now_ms + MAX_RESET_AHEAD_MS)
                    {
                        return false;
                    }
                    let older = (existing.as_ref())
                        .and_then(|e| e.group.get(field))
                        .and_then(|s| s.bucket.captured_at)
                        .zip(bucket.captured_at)
                        .is_some_and(|(before, now)| now < before);
                    !older
                })
                .collect();
            if accepted.is_empty() {
                continue;
            }
            accepted_any = true;
            let observed: BTreeMap<String, Stored> = (accepted.into_iter())
                .map(|(field, bucket)| {
                    (
                        field,
                        Stored {
                            bucket,
                            seen_at: now_ms,
                        },
                    )
                })
                .collect();
            let merged = match (&existing, aware) {
                (Some(existing), false) => {
                    let mut merged = existing.group.clone();
                    merged.extend(observed.clone());
                    merged
                }
                _ => observed.clone(),
            };
            let record = record.get_or_insert_with(|| Record {
                host: host.clone(),
                providers: Default::default(),
            });
            let comparable = |group: &BTreeMap<String, Stored>| -> Vec<(String, Bucket)> {
                (group.iter())
                    .map(|(field, stored)| {
                        let mut bucket = stored.bucket.clone();
                        bucket.captured_at = None;
                        (field.clone(), bucket)
                    })
                    .collect()
            };
            let value_changed = existing
                .as_ref()
                .is_none_or(|e| comparable(&e.group) != comparable(&merged));
            if !value_changed && let Some(existing) = &existing {
                seen_advanced |= observed.keys().any(|field| {
                    existing.group.get(field).is_none_or(|prior| {
                        (now_ms / SEEN_QUANTUM_MS).floor()
                            > (prior.seen_at / SEEN_QUANTUM_MS).floor()
                    })
                });
            }
            let last_seen_at = merged.values().map(|s| s.seen_at).fold(f64::MIN, f64::max);
            let updated_at = match (&existing, value_changed) {
                (Some(existing), false) => existing.updated_at,
                _ => now_ms,
            };
            record.providers[index] = Some(Kept {
                group: merged,
                updated_at,
                last_seen_at,
            });
            changed |= value_changed;
        }
        if let Some(record) = record {
            match at {
                Some(at) => self.sources[at].1 = record,
                None => self.sources.push((key, record)),
            }
        }
        self.dirty |= changed || seen_advanced;
        Outcome {
            accepted: accepted_any,
            changed: changed || seen_advanced,
        }
    }

    /// Forgets one provider everywhere; how many sources had it.
    pub fn clear_provider(&mut self, provider: &str) -> usize {
        let Some(index) = PROVIDERS.iter().position(|(key, _)| *key == provider) else {
            return 0;
        };
        let mut cleared = 0;
        self.sources.retain_mut(|(_, record)| {
            if record.providers[index].take().is_some() {
                cleared += 1;
            }
            record.providers.iter().any(Option::is_some)
        });
        self.dirty |= cleared > 0;
        cleared
    }

    /// What the screens and the alerts read, as the original's snapshot: this Mac first, then
    /// the other hosts by name; with `merge`, one entry with the freshest number of every window.
    pub fn snapshot(&mut self, now_ms: f64, merge: bool) -> Vec<Value> {
        self.prune(now_ms);
        let mut out: Vec<(Value, Vec<Vec<f64>>)> = Vec::new();
        for (key, record) in &self.sources {
            let mut entry = Map::new();
            entry.insert("sourceKey".into(), key.clone().into());
            entry.insert(
                "host".into(),
                record.host.clone().map_or(Value::Null, Value::from),
            );
            let mut raw_seen = Vec::new();
            for (index, kept) in record.providers.iter().enumerate() {
                let Some(kept) = kept else {
                    raw_seen.push(Vec::new());
                    continue;
                };
                let mut group = Map::new();
                let mut seen = Vec::new();
                for (field, stored) in &kept.group {
                    let mut bucket = stored.bucket.clone();
                    bucket.captured_at = None;
                    let mut value = bucket.to_value();
                    value["lastSeenAt"] = js::whole(quantum(if stored.seen_at.is_finite() {
                        stored.seen_at
                    } else {
                        0.0
                    }));
                    if bucket.reset_at.is_some_and(|reset| reset <= now_ms) {
                        value["expired"] = true.into();
                    }
                    group.insert(field.clone(), value);
                    seen.push(stored.seen_at);
                }
                raw_seen.push(seen);
                entry.insert(
                    PROVIDERS[index].0.into(),
                    json!({
                        "group": group,
                        "updatedAt": js::whole(kept.updated_at),
                        "lastSeenAt": js::whole(quantum(kept.last_seen_at)),
                    }),
                );
            }
            out.push((Value::Object(entry), raw_seen));
        }
        out.sort_by(
            |(a, _), (b, _)| match (a["host"].as_str(), b["host"].as_str()) {
                (None, _) => std::cmp::Ordering::Less,
                (_, None) => std::cmp::Ordering::Greater,
                (Some(a), Some(b)) => a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b)),
            },
        );
        let profile = |entry: &Value| {
            (entry["sourceKey"].as_str()).is_some_and(|key| key.starts_with("codex-profile:"))
        };
        let profiles: Vec<Value> = (out.iter())
            .filter(|(entry, _)| profile(entry))
            .map(|(entry, _)| entry.clone())
            .collect();
        let mergeable: Vec<&(Value, Vec<Vec<f64>>)> =
            out.iter().filter(|(entry, _)| !profile(entry)).collect();
        if !merge || mergeable.len() <= 1 {
            return out.into_iter().map(|(entry, _)| entry).collect();
        }
        let mut merged = Map::new();
        merged.insert("sourceKey".into(), Value::Null);
        merged.insert("host".into(), Value::Null);
        let mut any = false;
        for (index, (provider, fields)) in PROVIDERS.iter().enumerate() {
            let candidates: Vec<(&Value, &Vec<f64>)> = (mergeable.iter())
                .filter_map(|(entry, seen)| Some((entry.get(*provider)?, &seen[index])))
                .collect();
            let live = |candidate: &Value| {
                (candidate["group"].as_object().into_iter().flatten())
                    .any(|(_, bucket)| bucket["expired"] != true)
            };
            let has_live = candidates.iter().any(|(c, _)| live(c));
            let eligible: Vec<&(&Value, &Vec<f64>)> = (candidates.iter())
                .filter(|(c, _)| !has_live || live(c))
                .collect();
            let mut group = Map::new();
            let mut selected: Vec<(&Value, &Value)> = Vec::new();
            for field in *fields {
                let mut best: Option<(&Value, &Value, bool, f64)> = None;
                for (candidate, seen) in &eligible {
                    let Some((at, bucket)) = (candidate["group"].as_object())
                        .and_then(|g| g.iter().position(|(k, _)| k == field).zip(g.get(*field)))
                    else {
                        continue;
                    };
                    let is_live = bucket["expired"] != true;
                    let seen_at = seen.get(at).copied().unwrap_or(f64::NAN);
                    let seen_at = if seen_at.is_finite() {
                        seen_at
                    } else {
                        js::number(bucket.get("lastSeenAt"))
                    };
                    let better = match best {
                        None => true,
                        Some((_, _, best_live, best_seen)) => {
                            (is_live && !best_live) || (is_live == best_live && seen_at > best_seen)
                        }
                    };
                    if better {
                        best = Some((candidate, bucket, is_live, seen_at));
                    }
                }
                if let Some((candidate, bucket, ..)) = best {
                    group.insert((*field).to_owned(), bucket.clone());
                    selected.push((candidate, bucket));
                }
            }
            if !selected.is_empty() {
                let updated = (selected.iter())
                    .map(|(c, _)| js::number(c.get("updatedAt")))
                    .fold(f64::MIN, f64::max);
                let last = (selected.iter())
                    .map(|(_, b)| js::number(b.get("lastSeenAt")))
                    .fold(f64::MAX, f64::min);
                merged.insert(
                    (*provider).into(),
                    json!({ "group": group, "updatedAt": js::whole(updated), "lastSeenAt": js::whole(last) }),
                );
                any = true;
            }
        }
        let mut result = Vec::new();
        if any {
            result.push(Value::Object(merged));
        }
        result.extend(profiles);
        result
    }

    /// The file's contents.
    pub fn saved(&self) -> Value {
        let sources: Vec<Value> = (self.sources.iter())
            .map(|(key, record)| {
                let mut entry = Map::new();
                entry.insert("sourceKey".into(), key.clone().into());
                entry.insert(
                    "host".into(),
                    record.host.clone().map_or(Value::Null, Value::from),
                );
                for (index, kept) in record.providers.iter().enumerate() {
                    let Some(kept) = kept else { continue };
                    let group: Map<String, Value> = (kept.group.iter())
                        .map(|(field, stored)| {
                            let mut value = stored.bucket.to_value();
                            value["seenAt"] = js::whole(stored.seen_at);
                            (field.clone(), value)
                        })
                        .collect();
                    entry.insert(
                        PROVIDERS[index].0.into(),
                        json!({
                            "group": group,
                            "updatedAt": js::whole(kept.updated_at),
                            "lastSeenAt": js::whole(kept.last_seen_at),
                        }),
                    );
                }
                Value::Object(entry)
            })
            .collect();
        json!({ "version": 6, "sources": sources })
    }

    /// Saves now, when something changed since the last save.
    pub fn flush(&mut self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if !self.dirty {
            return Ok(());
        }
        let text = serde_json::to_string_pretty(&self.saved()).unwrap_or_default();
        js::write_private(path, text.as_bytes())?;
        self.dirty = false;
        Ok(())
    }
}
