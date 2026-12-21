//! `tgApproval`, as the original's `telegram-approval-settings.js`. The bot token is not here:
//! it lives in the Keychain.

use crate::settings_util::{bool_or_missing, js_trim, object, trim_string};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[0-9]+:[A-Za-z0-9_-]{30,}$").unwrap());
static USER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[1-9][0-9]{4,19}$").unwrap());
static KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^telegram:-?[1-9][0-9]{4,19}(?::[0-9]{1,20}){0,2}$").unwrap());
static BARE_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^-?[0-9]+(?::[0-9]+){0,2}$").unwrap());
const MODES: [&str; 2] = ["off", "full"];
const KEYS: [&str; 6] = [
    "enabled",
    "allowedTgUserId",
    "targetSessionKey",
    "notifyOnComplete",
    "completionOutputMode",
    "r3DirectSendEnabled",
];

pub fn defaults() -> Value {
    json!({"enabled": false, "allowedTgUserId": "", "targetSessionKey": "", "notifyOnComplete": false,
        "completionOutputMode": "off", "r3DirectSendEnabled": false})
}

/// The token, trimmed, when it has a bot token's shape.
pub fn valid_token(token: &str) -> Option<String> {
    let value = trim_string(Some(&Value::from(token)), 512);
    TOKEN.is_match(&value).then_some(value)
}

pub fn valid_user_id(value: &str) -> bool {
    USER.is_match(js_trim(value))
}

/// `telegram:<chat id>[:…]`, or empty.
pub fn session_key(value: &str) -> String {
    let raw = trim_string(Some(&Value::from(value)), 256);
    if raw.is_empty() {
        return raw;
    }
    let key = if BARE_KEY.is_match(&raw) {
        format!("telegram:{raw}")
    } else {
        raw
    };
    if KEY.is_match(&key) {
        key
    } else {
        String::new()
    }
}

/// The chat cards go to: the session key's first number.
pub fn chat_id(config: &Value) -> Option<String> {
    let key = config["targetSessionKey"]
        .as_str()?
        .strip_prefix("telegram:")?;
    key.split(':')
        .next()
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

fn mode(value: &str, fallback: &str) -> String {
    let mode = js_trim(value).to_lowercase();
    if mode == "tail" {
        return "full".into();
    }
    if MODES.contains(&mode.as_str()) {
        mode
    } else if MODES.contains(&fallback) {
        fallback.into()
    } else {
        "off".into()
    }
}

pub fn normalize(value: Option<&Value>) -> Value {
    let mut out = defaults();
    let Some(value) = object(value) else {
        return out;
    };
    for key in ["enabled", "notifyOnComplete", "r3DirectSendEnabled"] {
        if let Some(Value::Bool(on)) = value.get(key) {
            out[key] = (*on).into();
        }
    }
    if let Some(Value::String(text)) = value.get("completionOutputMode") {
        out["completionOutputMode"] = mode(text, "off").into();
    }
    if let Some(user @ Value::String(_)) = value.get("allowedTgUserId") {
        let candidate = trim_string(Some(user), 64);
        out["allowedTgUserId"] = if valid_user_id(&candidate) {
            candidate
        } else {
            String::new()
        }
        .into();
    }
    if let Some(Value::String(key)) = value.get("targetSessionKey") {
        out["targetSessionKey"] = session_key(key).into();
    }
    out
}

pub fn validate(value: Option<&Value>) -> bool {
    let Some(value) = object(value) else {
        return false;
    };
    if value.keys().any(|key| !KEYS.contains(&key.as_str())) {
        return false;
    }
    if !matches!(value.get("enabled"), Some(Value::Bool(_)))
        || !bool_or_missing(value, "notifyOnComplete")
        || !bool_or_missing(value, "r3DirectSendEnabled")
    {
        return false;
    }
    match value.get("completionOutputMode") {
        None => {}
        Some(Value::String(mode)) if MODES.contains(&mode.as_str()) => {}
        Some(_) => return false,
    }
    let allowed = trim_string(value.get("allowedTgUserId"), 64);
    if !allowed.is_empty() && !valid_user_id(&allowed) {
        return false;
    }
    let target = trim_string(value.get("targetSessionKey"), 256);
    target.is_empty() || !session_key(&target).is_empty()
}

/// Why Telegram cannot run yet, as the original's `readiness`; `Ok` with the normalized config.
pub fn readiness(config: &Value, has_token: bool) -> Result<Value, &'static str> {
    let normalized = normalize(Some(config));
    if normalized["enabled"] != true {
        return Err("disabled");
    }
    if normalized["allowedTgUserId"] == "" || normalized["targetSessionKey"] == "" {
        return Err("invalid-config");
    }
    if !has_token {
        return Err("missing-token");
    }
    Ok(normalized)
}
