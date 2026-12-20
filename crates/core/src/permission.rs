//! Permission requests from Claude Code, as upstream `server-route-permission.js`,
//! `server-permission-utils.js`, `bubble-format.js` and `permission.js` handle them: what the
//! bubble says, which requests get one, and what each choice sends back.
//!
//! Only a choice of the owner, or a rule the original also applies without asking, ever
//! becomes an answer. Everything else is [`Route::Leave`]: Claude Code then asks in the terminal.

use serde_json::{Map, Value, json};

/// The largest body read, as upstream.
pub const MAX_BODY: usize = 512 * 1024;
/// The largest detail text, as upstream.
pub const MAX_DETAIL_BYTES: usize = 128 * 1024;
const MAX_SUGGESTIONS: usize = 20;
const DETAIL_DEPTH: usize = 8;
const DETAIL_ITEMS: usize = 64;
/// Task-list tools change nothing outside Claude Code, and the original allows them unasked.
const PASSTHROUGH: [&str; 6] = [
    "TaskCreate",
    "TaskUpdate",
    "TaskGet",
    "TaskList",
    "TaskStop",
    "TaskOutput",
];
/// Answered in the bubbles of questions and plans (task 2), not this one.
const NOT_YET: [&str; 2] = ["AskUserQuestion", "ExitPlanMode"];

/// A `PermissionRequest` from Claude Code.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// `None` when the body did not say.
    pub event: Option<String>,
    pub session: String,
    pub tool: String,
    /// Always an object.
    pub input: Value,
    pub tool_use: Option<String>,
    /// Normalized as upstream.
    pub suggestions: Vec<Value>,
}

impl Request {
    /// `None` when the body is not a JSON object.
    pub fn parse(body: &[u8]) -> Option<Self> {
        if body.len() > MAX_BODY {
            return None;
        }
        let Value::Object(data) = serde_json::from_slice(body).ok()? else {
            return None;
        };
        let text = |name: &str| data.get(name).and_then(Value::as_str).map(str::to_owned);
        let session = text("session_id").filter(|id| !id.is_empty());
        let input = data.get("tool_input").filter(|input| input.is_object());
        let suggestions = data
            .get("permission_suggestions")
            .cloned()
            .unwrap_or(Value::Null);
        Some(Self {
            event: text("hook_event_name").or_else(|| text("event")),
            session: session.unwrap_or_else(|| "default".into()),
            tool: text("tool_name").unwrap_or_else(|| "Unknown".into()),
            input: input.cloned().unwrap_or_else(|| json!({})),
            tool_use: text("tool_use_id"),
            suggestions: normalize_suggestions(&suggestions),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// Show a bubble and wait for the owner.
    Ask,
    /// Allowed unasked, as upstream.
    Allow,
    /// Not ours to decide: close the connection without an answer.
    Leave,
}

/// What to do with a request. `asleep` is Do Not Disturb; `bubbles` whether permission bubbles
/// are on. The order of the checks is upstream's.
pub fn route(request: &Request, asleep: bool, bubbles: bool) -> Route {
    if request
        .event
        .as_deref()
        .is_some_and(|event| event != "PermissionRequest")
        || asleep
    {
        return Route::Leave;
    }
    if PASSTHROUGH.contains(&request.tool.as_str()) {
        return Route::Allow;
    }
    if !bubbles || NOT_YET.contains(&request.tool.as_str()) {
        return Route::Leave;
    }
    Route::Ask
}

/// The owner's choice in a bubble.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Allow,
    Deny,
    /// Allow, and keep one of the request's suggestions.
    Suggestion(Value),
}

/// The body that answers Claude Code; `None` means no answer.
pub fn claude_answer(choice: &Choice) -> Option<String> {
    let decision = match choice {
        Choice::Allow => json!({"behavior": "allow"}),
        Choice::Deny => json!({"behavior": "deny"}),
        Choice::Suggestion(suggestion) => {
            json!({"behavior": "allow", "updatedPermissions": [resolve_suggestion(suggestion)?]})
        }
    };
    Some(
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}})
            .to_string(),
    )
}

/// The rule a suggestion becomes, as upstream `applyPermissionSuggestion`.
fn resolve_suggestion(suggestion: &Value) -> Option<Value> {
    let field = |name: &str| suggestion.get(name).filter(|value| truthy(value));
    let or = |name: &str, default: &str| field(name).cloned().unwrap_or_else(|| default.into());
    match suggestion.get("type").and_then(Value::as_str)? {
        "addRules" => {
            let rules = match suggestion.get("rules") {
                Some(Value::Array(rules)) => rules.clone(),
                _ => vec![rule_of(suggestion)],
            };
            Some(json!({
                "type": "addRules",
                "destination": or("destination", "localSettings"),
                "behavior": or("behavior", "allow"),
                "rules": rules,
            }))
        }
        "setMode" => Some(json!({
            "type": "setMode",
            "mode": suggestion.get("mode").cloned().unwrap_or(Value::Null),
            "destination": or("destination", "localSettings"),
        })),
        _ => None,
    }
}

/// `{toolName, ruleContent}` of a flat suggestion; missing fields are left out, as
/// `JSON.stringify` leaves out `undefined`.
fn rule_of(suggestion: &Value) -> Value {
    let mut rule = Map::new();
    for name in ["toolName", "ruleContent"] {
        if let Some(value) = suggestion.get(name) {
            rule.insert(name.into(), value.clone());
        }
    }
    Value::Object(rule)
}

/// JavaScript's truthiness, for `a || b`.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

/// As upstream `normalizePermissionSuggestions`: objects only, several `addRules` merged into one
/// at the end, at most 20.
pub fn normalize_suggestions(raw: &Value) -> Vec<Value> {
    let all: Vec<&Value> = (raw.as_array().into_iter().flatten())
        .filter(|entry| entry.is_object())
        .collect();
    let is_rules = |entry: &&&Value| entry.get("type").and_then(Value::as_str) == Some("addRules");
    let rules: Vec<&Value> = all.iter().filter(is_rules).copied().collect();
    let others: Vec<Value> = all
        .iter()
        .filter(|entry| !is_rules(entry))
        .map(|e| (*e).clone())
        .collect();
    let merged = match rules[..] {
        [] => None,
        [one] => Some(one.clone()),
        [first, ..] => {
            let field = |name: &str, default: &str| {
                first
                    .get(name)
                    .filter(|v| truthy(v))
                    .cloned()
                    .unwrap_or_else(|| default.into())
            };
            let all_rules: Vec<Value> = (rules.iter())
                .flat_map(|entry| match entry.get("rules") {
                    Some(Value::Array(rules)) => rules.clone(),
                    _ => vec![rule_of(entry)],
                })
                .collect();
            Some(json!({
                "type": "addRules",
                "destination": field("destination", "localSettings"),
                "behavior": field("behavior", "allow"),
                "rules": all_rules,
            }))
        }
    };
    let Some(merged) = merged else {
        return others.into_iter().take(MAX_SUGGESTIONS).collect();
    };
    let mut kept: Vec<Value> = others.into_iter().take(MAX_SUGGESTIONS - 1).collect();
    kept.push(merged);
    kept
}

/// The button text of a suggestion, as upstream `getSuggestionLabel`.
pub fn suggestion_label(suggestion: &Value, portuguese: bool) -> String {
    let text = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    let field = |value: &Value, name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
    };
    match suggestion.get("type").and_then(Value::as_str) {
        Some("setMode") => {
            return match suggestion.get("mode").and_then(Value::as_str) {
                Some("acceptEdits") => text("Auto-accept edits", "Aceitar edições automaticamente"),
                Some("plan") => text("Switch to plan mode", "Mudar para o modo plano"),
                mode => mode.unwrap_or_default().to_string(),
            };
        }
        Some("addRules") => {
            let first = (suggestion.get("rules").and_then(Value::as_array))
                .and_then(|rules| rules.first())
                .unwrap_or(suggestion);
            let content = field(first, "ruleContent").or_else(|| field(suggestion, "ruleContent"));
            let tool = field(first, "toolName")
                .or_else(|| field(suggestion, "toolName"))
                .unwrap_or_default();
            if let Some(content) = content {
                if let Some((before, _)) = content.split_once("**") {
                    let trimmed = before.strip_suffix(['/', '\\']).unwrap_or(before);
                    let dir = trimmed.rsplit(['/', '\\']).next().filter(|d| !d.is_empty());
                    let dir = dir.unwrap_or(&content);
                    return if portuguese {
                        format!("Permitir {tool} em {dir}/")
                    } else {
                        format!("Allow {tool} in {dir}/")
                    };
                }
                let short = truncate(&content, 30);
                return if portuguese {
                    format!("Sempre permitir `{short}`")
                } else {
                    format!("Always allow `{short}`")
                };
            }
        }
        _ => {}
    }
    text("Always allow", "Sempre permitir")
}

/// As JavaScript cuts a string: in UTF-16 units, the last one an ellipsis.
fn truncate(text: &str, max: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() <= max {
        return text.to_string();
    }
    let kept = String::from_utf16_lossy(&units[..max - 1]);
    format!("{kept}…")
}

fn first_text<'a>(input: &'a Value, names: &[&str]) -> Option<&'a str> {
    (names.iter())
        .filter_map(|name| input.get(*name).and_then(Value::as_str))
        .map(str::trim)
        .find(|text| !text.is_empty())
}

/// The one line under the tool's name, as upstream `formatDetail`.
pub fn summary(tool: &str, input: &Value) -> String {
    let Some(fields) = input.as_object() else {
        return String::new();
    };
    let lower = tool.trim().to_lowercase();
    let string = |name: &str| fields.get(name).and_then(Value::as_str);
    if lower == "exitplanmode"
        && let Some(plan) = string("plan")
    {
        return truncate(plan.trim(), 120);
    }
    if let Some(description) = string("description")
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        return truncate(description, 120);
    }
    let field = match tool {
        "Bash" => string("command"),
        "Edit" | "Write" | "Read" => string("file_path"),
        "Glob" | "Grep" => string("pattern"),
        _ => None,
    };
    if let Some(field) = field {
        return truncate(field, 120);
    }
    for value in fields.values() {
        if let Some(text) = value.as_str().map(str::trim).filter(|t| !t.is_empty()) {
            return truncate(text, 100);
        }
    }
    truncate(&input.to_string(), 100)
}

/// The full text a bubble can open, as upstream `preparePermissionDetail` for Claude Code.
pub fn detail(tool: &str, input: &Value) -> String {
    let lower = tool.trim().to_lowercase();
    let text = || -> Option<String> {
        if lower == "exitplanmode" {
            return input
                .get("plan")
                .and_then(Value::as_str)
                .map(|plan| plan.trim().to_string());
        }
        let names: &[&str] = match lower.as_str() {
            "bash" | "shell" | "run_command" => &["command", "CommandLine", "Command", "cmd"],
            "edit" | "write" | "read" => &[
                "file_path",
                "filepath",
                "path",
                "AbsolutePath",
                "TargetFile",
            ],
            "glob" | "grep" => &["pattern", "Pattern", "query", "Query"],
            _ => &[],
        };
        first_text(input, names).map(str::to_owned)
    };
    let full = text()
        .unwrap_or_else(|| serde_json::to_string_pretty(&bounded(input, 0)).unwrap_or_default());
    clamp_bytes(&full, MAX_DETAIL_BYTES)
}

/// As upstream `serializeBoundedDetailJson`: keys sorted, depth and sizes limited.
fn bounded(value: &Value, depth: usize) -> Value {
    if depth > DETAIL_DEPTH {
        return "[Depth limit]".into();
    }
    match value {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .take(DETAIL_ITEMS)
                .map(|item| bounded(item, depth + 1))
                .collect(),
        ),
        Value::Object(fields) => {
            let mut keys: Vec<&String> = fields.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            let fields = (keys.into_iter().take(DETAIL_ITEMS))
                .map(|key| (key.clone(), bounded(&fields[key], depth + 1)));
            Value::Object(fields.collect())
        }
        other => other.clone(),
    }
}

/// At most `limit` bytes of UTF-8, the last three an ellipsis.
fn clamp_bytes(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut end = limit - '…'.len_utf8();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// "server · tool" for an MCP tool's opaque name, as upstream `parseMcpToolName`.
pub fn mcp_label(tool: &str) -> Option<String> {
    let parts: Vec<&str> = tool.split("__").collect();
    let ([first, ..], [_, rest @ ..]) = (&parts[..], &parts[..]) else {
        return None;
    };
    if parts.len() < 2 || !first.eq_ignore_ascii_case("mcp") || rest.iter().any(|p| p.is_empty()) {
        return None;
    }
    let tool = parts[parts.len() - 1].to_lowercase();
    Some(match parts.len() {
        2 => tool,
        n => format!("{} · {tool}", parts[n - 2].to_lowercase()),
    })
}
