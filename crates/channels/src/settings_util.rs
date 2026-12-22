//! JavaScript's ways with settings values, shared by the channels' settings rules.

use serde_json::{Map, Value};

/// `typeof value === "string" ? value.trim().slice(0, max) : ""`, counting UTF-16 units.
pub fn trim_string(value: Option<&Value>, max: usize) -> String {
    match value {
        Some(Value::String(text)) => slice16(js_trim(text), max),
        _ => String::new(),
    }
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

pub fn slice16(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        used += ch.len_utf16();
        if used > max {
            break;
        }
        out.push(ch);
    }
    out
}

pub fn object(value: Option<&Value>) -> Option<&Map<String, Value>> {
    value.and_then(Value::as_object)
}

pub fn has_controls(text: &str) -> bool {
    text.chars().any(|c| (c as u32) < 0x20 || c as u32 == 0x7f)
}

/// `value === undefined || typeof value === "boolean"`.
pub fn bool_or_missing(object: &Map<String, Value>, key: &str) -> bool {
    matches!(object.get(key), None | Some(Value::Bool(_)))
}
