// Adapted from src/session-alias.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! The names the owner gives to sessions (`sessionAliases`), kept for a week after the last
//! change, or for as long as the session is open.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fmt::Write;

const LONGEST: usize = 80;
const KEPT_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// A session of this computer. `None` without an id.
pub fn key(agent: &str, session: &str, cwd: Option<&str>) -> Option<String> {
    let (agent, session) = (agent.trim(), session.trim());
    if session.is_empty() {
        return None;
    }
    let agent = if agent.is_empty() { "unknown" } else { agent };
    let mut key = format!("local|{agent}|{session}");
    // Kiro calls every session `default`: the folder tells them apart.
    let cwd = cwd.map(str::trim).filter(|cwd| !cwd.is_empty());
    if let Some(cwd) = cwd.filter(|_| agent == "kiro-cli" && session == "default") {
        key.push_str("|cwd:");
        encode(cwd, &mut key);
    }
    Some(key)
}

/// As JavaScript's `encodeURIComponent`.
fn encode(text: &str, out: &mut String) {
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte.into());
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

/// One line, 80 characters at most. Empty means no name.
pub fn clean(name: &str) -> String {
    let plain = name.replace(|c: char| c.is_ascii_control(), " ");
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(LONGEST).collect()
}

pub fn normalize(value: &Value, now_ms: u64) -> Value {
    let entries = value.as_object().into_iter().flatten();
    let clean = entries.filter_map(|(key, entry)| {
        let entry = entry.as_object()?;
        let title = clean(entry.get("title")?.as_str()?);
        let time = match entry.get("updatedAt") {
            None | Some(Value::Null) => now_ms,
            Some(time) => milliseconds(time)?,
        };
        let key = key.trim();
        (!key.is_empty() && !title.is_empty())
            .then(|| (key.to_owned(), json!({ "title": title, "updatedAt": time })))
    });
    Value::Object(clean.collect())
}

fn milliseconds(value: &Value) -> Option<u64> {
    let number = match value {
        Value::String(text) => text.trim().parse().ok()?,
        value => value.as_f64()?,
    };
    (1.0..1e18).contains(&number).then_some(number as u64)
}

/// All the names after this one is given, or taken back when empty. `None` when nothing
/// changes. Old names go, but not those of `open` sessions.
pub fn rename(
    all: &Value,
    key: &str,
    name: &str,
    open: &BTreeSet<String>,
    now_ms: u64,
) -> Option<Value> {
    let Value::Object(before) = normalize(all, now_ms) else {
        return None;
    };
    let mut after = before.clone();
    let name = clean(name);
    if name.is_empty() {
        after.shift_remove(key);
    } else if after.get(key).is_none_or(|entry| entry["title"] != name) {
        after.insert(key.into(), json!({ "title": name, "updatedAt": now_ms }));
    }
    let oldest = now_ms.saturating_sub(KEPT_MS);
    let kept = |(key, entry): &(String, Value)| {
        open.contains(key) || entry["updatedAt"].as_u64().is_some_and(|at| at >= oldest)
    };
    let after: Map<_, _> = after.into_iter().filter(kept).collect();
    (after != before).then_some(Value::Object(after))
}

pub fn find<'a>(all: &'a Value, key: &str) -> Option<&'a str> {
    all[key]["title"].as_str().filter(|title| !title.is_empty())
}
