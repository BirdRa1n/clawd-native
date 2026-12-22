//! Whether Codex will run our hooks, as the original's
//! `src/doctor-detectors/codex-features-check.js`: the `hooks` feature must be on, and Codex must
//! trust each of our hooks: it keeps a hash of every hook the user reviewed with `/hooks`, and runs
//! no hook whose hash changed.

use agents::custom::sha256;
use serde_json::{Map, Value, json};

/// The original's order, which is the order of the report.
const EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "PreCompact",
    "PostCompact",
    "Stop",
    "Interrupt",
    "SessionEnd",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Enabled,
    Disabled,
    Uncertain,
}

/// What `[features]` says of hooks, with the original's words.
pub fn feature(text: &str) -> (Found, String) {
    let mut in_features = false;
    let mut legacy: Option<(Found, String)> = None;
    for raw in text.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(table) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']'))
            && !table.contains(']')
        {
            in_features = table.trim() == "features";
            continue;
        }
        if !in_features {
            continue;
        }
        if let Some(value) = assigned(line, "hooks") {
            return match boolean(value) {
                Some(on) => (
                    if on { Found::Enabled } else { Found::Disabled },
                    format!("hooks={on}"),
                ),
                None => (Found::Uncertain, "hooks is not a boolean".into()),
            };
        }
        if legacy.is_none()
            && let Some(value) = assigned(line, "codex_hooks")
        {
            legacy = Some(match boolean(value) {
                Some(on) => (
                    if on { Found::Enabled } else { Found::Disabled },
                    format!("codex_hooks={on} (deprecated)"),
                ),
                None => (Found::Uncertain, "codex_hooks is not a boolean".into()),
            });
        }
    }
    legacy.unwrap_or((Found::Uncertain, "hooks not found".into()))
}

/// `key = rest`, the key in any case.
fn assigned<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let head = line.get(..key.len())?;
    if !head.eq_ignore_ascii_case(key) {
        return None;
    }
    line[key.len()..]
        .trim_start()
        .strip_prefix('=')
        .map(str::trim_start)
}

/// `true` or `false` at the start, in any case, as a whole word.
fn boolean(value: &str) -> Option<bool> {
    for (word, on) in [("true", true), ("false", false)] {
        if value
            .get(..word.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(word))
            && !value[word.len()..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            return Some(on);
        }
    }
    None
}

fn strip_comment(line: &str) -> &str {
    let mut quote = None;
    let mut chars = line.char_indices();
    while let Some((at, c)) = chars.next() {
        match quote {
            Some('"') if c == '\\' => {
                chars.next();
            }
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '#' => return &line[..at],
            None => {}
        }
    }
    line
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trust {
    Trusted {
        count: usize,
    },
    /// Codex will not run these until the user reviews them with `/hooks`.
    NeedsReview {
        missing: Vec<String>,
        total: usize,
    },
    /// None of our hooks is in the file.
    Uncertain,
}

impl Trust {
    /// The original's words.
    pub fn detail(&self, portuguese: bool) -> String {
        let pick = |english, other| crate::pick(portuguese, english, other);
        match self {
            Self::Trusted { count } => {
                let words = pick(
                    "Clawd Codex hook(s) trusted by Codex",
                    "hook(s) do Clawd com a confiança do Codex",
                );
                format!("{count}/{count} {words}")
            }
            Self::NeedsReview { missing, total } => {
                let mut events: Vec<&str> = Vec::new();
                for event in missing {
                    if !events.contains(&event.as_str()) {
                        events.push(event);
                    }
                }
                let words = pick(
                    "Clawd Codex hook(s) need Codex /hooks review",
                    "hook(s) do Clawd precisam de revisão em /hooks no Codex",
                );
                format!("{}/{total} {words}: {}", missing.len(), events.join(", "))
            }
            Self::Uncertain => {
                let words = pick("not found in", "não está em");
                format!("{} {words} hooks.json", agents::install::SCRIPT_NAME)
            }
        }
    }
}

/// `trusted_hash` of each `[hooks.state."<id>"]` table.
fn trusted(config: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    for raw in config.lines() {
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current = state_header(line);
            continue;
        }
        if let Some(id) = &current
            && let Some(value) = assigned(line, "trusted_hash")
            && let Some(hash) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'))
            && hash.len() > 7
            && hash[..7].eq_ignore_ascii_case("sha256:")
            && !hash.contains('"')
        {
            found.retain(|(other, _)| other != id);
            found.push((id.clone(), hash.to_owned()));
        }
    }
    found
}

fn state_header(line: &str) -> Option<String> {
    let inner = line.strip_prefix("[hooks.state.")?.strip_suffix(']')?;
    if let Some(id) = inner.strip_prefix('\'').and_then(|i| i.strip_suffix('\'')) {
        return (!id.is_empty() && !id.contains('\'')).then(|| id.to_owned());
    }
    let id = inner.strip_prefix('"')?.strip_suffix('"')?;
    (!id.is_empty()).then(|| id.replace("\\\\", "\\").replace("\\\"", "\""))
}

fn snake(event: &str) -> String {
    let mut out = String::new();
    let mut previous: Option<char> = None;
    for c in event.chars() {
        if c.is_ascii_uppercase()
            && previous.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit())
        {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
        previous = Some(c);
    }
    out
}

fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&map[k])))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// The hash Codex keeps for a hook it trusts, as `computeCodexHookTrustedHash`.
pub fn hook_hash(event: &str, group: &Value, hook: &Value) -> Option<String> {
    let command = hook
        .get("command")?
        .as_str()
        .filter(|c| !c.trim().is_empty())?;
    let timeout = hook
        .get("timeout")
        .and_then(Value::as_i64)
        .filter(|t| *t >= 0 && *t <= 9_007_199_254_740_991);
    let timeout = if event == "SessionEnd" {
        timeout.unwrap_or(1).clamp(1, 3)
    } else {
        timeout.unwrap_or(600).max(1)
    };
    let mut normal = Map::new();
    normal.insert("type".into(), "command".into());
    normal.insert("command".into(), command.into());
    normal.insert("timeout".into(), timeout.into());
    normal.insert(
        "async".into(),
        (hook.get("async") == Some(&Value::Bool(true))).into(),
    );
    if let Some(message) = hook.get("statusMessage").filter(|m| m.is_string()) {
        normal.insert("statusMessage".into(), message.clone());
    }
    let limited = matches!(
        event,
        "PreToolUse" | "PostToolUse" | "SessionStart" | "UserPromptSubmit" | "SubagentStart"
    );
    if limited
        && let Some(limit) = hook.get("additionalContextLimit").and_then(Value::as_i64)
        && limit >= 0
        && limit != 2500
    {
        normal.insert("additionalContextLimit".into(), limit.into());
    }
    let mut identity = json!({ "event_name": snake(event), "hooks": [normal] });
    let keeps_matcher = event != "UserPromptSubmit" && event != "Stop";
    if keeps_matcher && let Some(matcher) = group.get("matcher").filter(|m| m.is_string()) {
        identity["matcher"] = matcher.clone();
    }
    let canonical = serde_json::to_string(&sorted(&identity)).ok()?;
    let hex: String = sha256(canonical.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Some(format!("sha256:{hex}"))
}

fn ours(hook: &Value) -> bool {
    hook.get("command")
        .and_then(Value::as_str)
        .is_some_and(|c| c.contains(agents::install::SCRIPT_NAME))
}

/// Whether Codex trusts each of our hooks in `hooks` (the parsed `hooks.json` at `hooks_path`).
pub fn trust(config: &str, hooks: &Value, hooks_path: &str) -> Trust {
    let trusted = trusted(config);
    let mut total = 0;
    let mut missing = Vec::new();
    for event in EVENTS {
        let Some(entries) = hooks
            .get("hooks")
            .and_then(|h| h.get(*event))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for (entry_at, entry) in entries.iter().enumerate() {
            if !entry.is_object() {
                continue;
            }
            let mut found: Vec<(usize, &Value)> = entry
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
                .filter(|(_, hook)| ours(hook))
                .collect();
            if ours(entry) {
                found.push((0, entry));
            }
            for (hook_at, hook) in found {
                total += 1;
                let id = format!("{hooks_path}:{}:{entry_at}:{hook_at}", snake(event));
                let wanted = hook_hash(event, entry, hook);
                let kept = trusted
                    .iter()
                    .find(|(other, _)| *other == id)
                    .map(|(_, h)| h);
                if wanted.is_none() || kept != wanted.as_ref() {
                    missing.push((*event).to_owned());
                }
            }
        }
    }
    match (total, missing.is_empty()) {
        (0, _) => Trust::Uncertain,
        (count, true) => Trust::Trusted { count },
        (total, false) => Trust::NeedsReview { missing, total },
    }
}
