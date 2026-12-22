//! `slackNotify`, as the original's `slack-notify-settings.js`. The webhook URL and the bot token
//! are not here: they live in the Keychain.

use crate::settings_util::{bool_or_missing, has_controls, js_trim, object, trim_string};
use crate::text::utf16_len;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static BOT_TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^xoxb-[A-Za-z0-9-]{8,}$").unwrap());
const MODES: [&str; 2] = ["off", "full"];
const KEYS: [&str; 6] = [
    "enabled",
    "channelId",
    "notifyOnDone",
    "notifyOnError",
    "notifyOnPermission",
    "outputMode",
];

pub fn defaults() -> Value {
    json!({"enabled": false, "channelId": "", "notifyOnDone": true, "notifyOnError": true,
        "notifyOnPermission": true, "outputMode": "off"})
}

pub fn normalize(value: Option<&Value>) -> Value {
    let mut out = defaults();
    let Some(value) = object(value) else {
        return out;
    };
    for key in [
        "enabled",
        "notifyOnDone",
        "notifyOnError",
        "notifyOnPermission",
    ] {
        if let Some(Value::Bool(on)) = value.get(key) {
            out[key] = (*on).into();
        }
    }
    if let Some(channel @ Value::String(text)) = value.get("channelId") {
        out["channelId"] = if has_controls(text) {
            String::new()
        } else {
            trim_string(Some(channel), 128)
        }
        .into();
    }
    match value.get("outputMode") {
        None => {}
        Some(Value::String(mode)) if mode == "tail" => out["outputMode"] = "full".into(),
        Some(Value::String(mode)) if MODES.contains(&mode.as_str()) => {
            out["outputMode"] = mode.as_str().into()
        }
        Some(_) => {}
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
    if !matches!(value.get("enabled"), Some(Value::Bool(_))) {
        return false;
    }
    match value.get("channelId") {
        None => {}
        Some(Value::String(text)) if utf16_len(text) <= 128 && !has_controls(text) => {}
        Some(_) => return false,
    }
    if !["notifyOnDone", "notifyOnError", "notifyOnPermission"]
        .iter()
        .all(|key| bool_or_missing(value, key))
    {
        return false;
    }
    match value.get("outputMode") {
        None => true,
        Some(Value::String(mode)) => MODES.contains(&mode.as_str()),
        Some(_) => false,
    }
}

/// Only `https://hooks.slack.com/…`, compared by exact host.
pub fn valid_webhook(url: &str) -> bool {
    if has_controls(url) {
        return false;
    }
    let raw = js_trim(url);
    let Some(rest) = raw
        .get(..8)
        .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
        .map(|_| &raw[8..])
    else {
        return false;
    };
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|b| b.is_ascii_digit()) => host,
        _ => host,
    };
    host.eq_ignore_ascii_case("hooks.slack.com")
}

/// Only bot tokens: user and app tokens carry far more authority than posting needs.
pub fn valid_bot_token(token: &str) -> bool {
    !has_controls(token) && BOT_TOKEN.is_match(&trim_string(Some(&Value::from(token)), 256))
}

/// What the Keychain holds for Slack.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credentials {
    pub webhook: Option<String>,
    pub bot_token: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Transport {
    Webhook(String),
    /// Token and channel id.
    Bot(String, String),
}

impl Transport {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Webhook(_) => "webhook",
            Self::Bot(..) => "bot",
        }
    }
}

/// The webhook wins when both are there.
pub fn transport(config: &Value, credentials: &Credentials) -> Option<Transport> {
    if let Some(webhook) = credentials
        .webhook
        .as_deref()
        .filter(|url| valid_webhook(url))
    {
        return Some(Transport::Webhook(js_trim(webhook).into()));
    }
    if config["channelId"].as_str().is_some_and(has_controls) {
        return None;
    }
    let normalized = normalize(Some(config));
    let channel = normalized["channelId"].as_str().unwrap_or_default();
    let token = credentials
        .bot_token
        .as_deref()
        .filter(|t| valid_bot_token(t))?;
    (!channel.is_empty()).then(|| Transport::Bot(js_trim(token).into(), channel.into()))
}

/// Why Slack cannot send, as the original's `readiness`.
pub fn readiness(config: &Value, credentials: &Credentials) -> Result<Transport, &'static str> {
    if config["channelId"].as_str().is_some_and(has_controls) {
        return Err("invalid-config");
    }
    let normalized = normalize(Some(config));
    if normalized["enabled"] != true {
        return Err("disabled");
    }
    if !validate(Some(&normalized)) {
        return Err("invalid-config");
    }
    let present = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.trim().is_empty());
    let (webhook, token) = (
        present(&credentials.webhook),
        present(&credentials.bot_token),
    );
    if !webhook && !token {
        return Err("missing-secret");
    }
    if let Some(transport) = transport(&normalized, credentials) {
        return Ok(transport);
    }
    if webhook
        || !credentials
            .bot_token
            .as_deref()
            .is_some_and(valid_bot_token)
    {
        return Err("invalid-secret");
    }
    Err("invalid-config")
}
