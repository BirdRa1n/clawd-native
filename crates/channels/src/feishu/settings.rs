//! `feishuApproval`, as the original's `feishu-approval-settings.js` and
//! `feishu-approval-recipient.js`. The App ID, the App Secret and the platform they were saved for
//! live in the Keychain. The approver is trusted only when it is bound to the saved platform and
//! App ID, so a stored id never approves for another app.

use crate::settings_util::{object, trim_string};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

static APP_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^cli_[A-Za-z0-9_-]+$").unwrap());
const PLATFORMS: [&str; 2] = ["feishu", "lark"];
const ID_TYPES: [&str; 3] = ["open_id", "user_id", "union_id"];
const SOURCES: [&str; 4] = ["none", "lookup", "manual", "unknown"];
const TIMEOUTS: [f64; 5] = [5.0, 10.0, 15.0, 30.0, 60.0];
const KEYS: [&str; 8] = [
    "enabled",
    "platform",
    "idType",
    "approverId",
    "approverSource",
    "approverBoundPlatform",
    "approverBoundAppId",
    "connectionTimeoutSeconds",
];

pub fn defaults() -> Value {
    json!({"enabled": false, "platform": "feishu", "idType": "open_id", "approverId": "",
        "approverSource": "none", "approverBoundPlatform": "", "approverBoundAppId": "",
        "connectionTimeoutSeconds": 15})
}

/// JavaScript's `Number(value)`, for the values a setting can hold.
fn js_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(on) => f64::from(u8::from(*on)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(text) => {
            let text = text.trim();
            if text.is_empty() {
                0.0
            } else {
                text.parse().unwrap_or(f64::NAN)
            }
        }
        Value::Array(items) => match items.as_slice() {
            [] => 0.0,
            [one] if !one.is_array() && !one.is_object() => js_number(&Value::String(match one {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            })),
            _ => f64::NAN,
        },
        Value::Object(_) => f64::NAN,
    }
}

fn timeout(value: &Value) -> Option<u64> {
    let n = js_number(value);
    TIMEOUTS.contains(&n).then_some(n as u64)
}

fn str_in(value: Option<&Value>, set: &[&str]) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|s| set.contains(&s))
}

pub fn normalize(value: Option<&Value>) -> Value {
    let mut out = defaults();
    let Some(value) = object(value) else {
        return out;
    };
    if let Some(Value::Bool(on)) = value.get("enabled") {
        out["enabled"] = (*on).into();
    }
    if value.get("platform").is_some_and(Value::is_string) {
        let platform = trim_string(value.get("platform"), 32);
        out["platform"] = if PLATFORMS.contains(&platform.as_str()) {
            platform
        } else {
            "feishu".into()
        }
        .into();
    }
    let raw_id_type = trim_string(value.get("idType"), 32);
    if value.get("idType").is_some_and(Value::is_string) {
        out["idType"] = if ID_TYPES.contains(&raw_id_type.as_str()) {
            raw_id_type.clone()
        } else {
            "open_id".into()
        }
        .into();
    }
    if value.get("approverId").is_some_and(Value::is_string) {
        out["approverId"] = trim_string(value.get("approverId"), 128).into();
    }
    if let Some(seconds) = value.get("connectionTimeoutSeconds") {
        out["connectionTimeoutSeconds"] = timeout(seconds).unwrap_or(15).into();
    }
    if out["approverId"] == "" {
        return out;
    }
    let source = trim_string(value.get("approverSource"), 32);
    let bound_platform = trim_string(value.get("approverBoundPlatform"), 32);
    let raw_app = (value.get("approverBoundAppId").and_then(Value::as_str))
        .map(|s| crate::settings_util::js_trim(s).to_owned())
        .unwrap_or_default();
    let bound_app = trim_string(Some(&Value::String(raw_app.clone())), 256);
    let trusted = (source == "lookup" || source == "manual")
        && PLATFORMS.contains(&bound_platform.as_str())
        && !bound_app.is_empty()
        && crate::text::utf16_len(&raw_app) <= 256
        && ID_TYPES.contains(&raw_id_type.as_str())
        && (source != "lookup" || out["idType"] == "open_id");
    if trusted {
        out["approverSource"] = source.into();
        out["approverBoundPlatform"] = bound_platform.into();
        out["approverBoundAppId"] = bound_app.into();
    } else {
        out["approverSource"] = "unknown".into();
    }
    out
}

pub fn validate(value: Option<&Value>) -> bool {
    let Some(value) = object(value) else {
        return false;
    };
    valid(value)
}

fn valid(value: &Map<String, Value>) -> bool {
    if value.keys().any(|key| !KEYS.contains(&key.as_str()))
        || !value.get("enabled").is_some_and(Value::is_boolean)
    {
        return false;
    }
    if value.get("platform").is_some() && !str_in(value.get("platform"), &PLATFORMS) {
        return false;
    }
    if !str_in(value.get("idType"), &ID_TYPES) {
        return false;
    }
    let Some(approver) = value.get("approverId").and_then(Value::as_str) else {
        return false;
    };
    if crate::text::utf16_len(approver) > 128 {
        return false;
    }
    let provenance = [
        "approverSource",
        "approverBoundPlatform",
        "approverBoundAppId",
    ];
    let present = provenance
        .iter()
        .filter(|k| value.contains_key(**k))
        .count();
    if present > 0 && present != provenance.len() {
        return false;
    }
    if present == provenance.len() {
        if !str_in(value.get("approverSource"), &SOURCES) {
            return false;
        }
        let (Some(platform), Some(app)) = (
            value.get("approverBoundPlatform").and_then(Value::as_str),
            value.get("approverBoundAppId").and_then(Value::as_str),
        ) else {
            return false;
        };
        if crate::text::utf16_len(app) > 256 {
            return false;
        }
        let unbound = platform.is_empty() && app.is_empty();
        let source = value
            .get("approverSource")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let ok = if approver.is_empty() {
            source == "none" && unbound
        } else {
            match source {
                "unknown" => unbound,
                "lookup" | "manual" => {
                    PLATFORMS.contains(&platform)
                        && !app.is_empty()
                        && (source != "lookup" || str_in(value.get("idType"), &["open_id"]))
                }
                _ => false,
            }
        };
        if !ok {
            return false;
        }
    }
    match value.get("connectionTimeoutSeconds") {
        None => true,
        Some(seconds) => timeout(seconds).is_some(),
    }
}

/// What the Keychain holds for Feishu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Credentials {
    pub app_id: String,
    pub app_secret: String,
    /// `feishu` or `lark`: where the credentials were saved for.
    pub platform: String,
}

/// Everything needed to connect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    pub platform: String,
    pub app_id: String,
    pub app_secret: String,
    pub id_type: String,
    pub approver: String,
    pub timeout_seconds: u64,
}

/// Why Feishu cannot run, as the original's `readiness`.
pub fn readiness(config: &Value, credentials: &Credentials) -> Result<Ready, &'static str> {
    let normalized = normalize(Some(config));
    if !validate(Some(&normalized)) {
        return Err("invalid-config");
    }
    if normalized["enabled"] != true {
        return Err("disabled");
    }
    let s = |v: &str, max| trim_string(Some(&Value::String(v.into())), max);
    let (app_id, app_secret) = (s(&credentials.app_id, 256), s(&credentials.app_secret, 512));
    if app_id.is_empty() || app_secret.is_empty() {
        return Err("missing-credentials");
    }
    if !APP_ID.is_match(&app_id) {
        return Err("invalid-app-id");
    }
    let platform = credentials.platform.trim().to_lowercase();
    if !PLATFORMS.contains(&platform.as_str()) {
        return Err("credential-provenance-unknown");
    }
    if normalized["platform"] != platform.as_str() {
        return Err("credential-platform-mismatch");
    }
    let approver = normalized["approverId"].as_str().unwrap_or_default();
    if approver.is_empty() {
        return Err("missing-approver");
    }
    let source = normalized["approverSource"].as_str().unwrap_or_default();
    if source != "lookup" && source != "manual" {
        return Err("approver-provenance-unknown");
    }
    let bound_platform = normalized["approverBoundPlatform"]
        .as_str()
        .unwrap_or_default();
    let bound_app = normalized["approverBoundAppId"]
        .as_str()
        .unwrap_or_default();
    if !PLATFORMS.contains(&bound_platform) || bound_app.is_empty() {
        return Err("approver-binding-incomplete");
    }
    if bound_platform != platform {
        return Err("approver-platform-mismatch");
    }
    if bound_app != app_id {
        return Err("approver-app-mismatch");
    }
    let id_type = normalized["idType"].as_str().unwrap_or("open_id");
    if source == "lookup" && id_type != "open_id" {
        return Err("lookup-requires-open-id");
    }
    Ok(Ready {
        platform,
        app_id,
        app_secret,
        id_type: id_type.into(),
        approver: approver.into(),
        timeout_seconds: normalized["connectionTimeoutSeconds"]
            .as_u64()
            .unwrap_or(15),
    })
}

/// What the approver field holds, as the original's `classifyFeishuApprovalRecipient`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recipient {
    Empty,
    Email(String),
    Manual { id_type: String, id: String },
    Invalid(&'static str),
}

pub fn recipient(value: &str, id_type: &str) -> Recipient {
    let value = value.trim();
    if value.is_empty() {
        return Recipient::Empty;
    }
    if !value.chars().any(char::is_whitespace) {
        let parts: Vec<&str> = value.split('@').collect();
        if parts.len() == 2 && !parts[0].is_empty() && !parts[1].is_empty() {
            return Recipient::Email(value.into());
        }
    }
    if !ID_TYPES.contains(&id_type) {
        return Recipient::Invalid("invalid-id-type");
    }
    if value.chars().any(|c| c.is_whitespace() || is_other(c)) {
        return Recipient::Invalid("invalid-approver-id");
    }
    if id_type == "open_id" && !value.starts_with("ou_") {
        return Recipient::Invalid("invalid-email");
    }
    if id_type == "open_id" && value == "ou_" {
        return Recipient::Invalid("invalid-approver-id");
    }
    Recipient::Manual {
        id_type: id_type.into(),
        id: value.into(),
    }
}

/// Unicode's "other" category (`\p{C}`): controls, format characters, and the unassigned and
/// private-use code points the regex crate also knows.
fn is_other(c: char) -> bool {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\p{C}").unwrap());
    OTHER.is_match(c.encode_utf8(&mut [0; 4]))
}
