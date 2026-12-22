//! What a remote approval channel is told about a permission, and what its answers may do, as
//! the original's `permission.js` (`buildRemoteApprovalPayload`, `buildRemoteElicitationPayload`,
//! `isRemoteApprovalActionable`, `handleRemoteApprovalDecision`).
//!
//! Commands, search patterns and the rest of the tool input never leave: a card shows the tool's
//! own description, or a file name, a Glob pattern or a URL without its query and credentials.

use crate::text::compact;
use crate::{Lang, fill, word};
use clawd_core::permission::{Choice, Kind, Question, Request, questions};
use serde_json::Value;
use std::collections::HashMap;

/// Agents whose suggestions ("always allow …") may be chosen remotely.
const RICH: [&str; 2] = ["claude-code", "codebuddy"];
/// Allowed unasked; never sent anywhere.
const PASSTHROUGH: [&str; 6] = [
    "TaskCreate",
    "TaskUpdate",
    "TaskGet",
    "TaskList",
    "TaskStop",
    "TaskOutput",
];
const PATH_FIELDS: [&str; 7] = [
    "file_path",
    "path",
    "TargetFile",
    "AbsolutePath",
    "filePath",
    "FilePath",
    "DirectoryPath",
];
const PATTERN_FIELDS: [&str; 2] = ["pattern", "Pattern"];
const URL_FIELDS: [&str; 2] = ["url", "Url"];

/// A permission as the app knows it.
pub struct Entry<'a> {
    pub agent: &'a str,
    pub tool: &'a str,
    pub input: &'a Value,
    pub suggestions: &'a [Value],
    /// The session's folder; only its last part is sent.
    pub cwd: &'a str,
    /// The destructive-action reminder's reason, when it applies.
    pub reminder: Option<Held>,
    /// The owner's own check paused an automatic allow, with the last thing it said.
    pub review: Option<Option<String>>,
}

/// Why the reminder speaks: it held an automatic allow (`paused`), or the action is only
/// potentially destructive.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub paused: bool,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Approval(Approval),
    Question(Elicitation),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    pub title: String,
    /// `Label: value` lines.
    pub detail: String,
    pub fields: Vec<(String, String)>,
    /// Index into the request's suggestions, and its label.
    pub suggestions: Vec<(usize, String)>,
    pub agent: String,
    pub tool: String,
    pub folder: String,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Elicitation {
    pub title: String,
    pub detail: String,
    pub agent: String,
    pub folder: String,
    pub questions: Vec<Question>,
}

fn basename(path: &str) -> &str {
    let trimmed = path.trim();
    (trimmed.split(['\\', '/']).rfind(|part| !part.is_empty())).unwrap_or(trimmed)
}

/// The last part of a path, as the original's Slack `folderName`: trailing separators dropped.
pub fn folder_name(path: &str) -> &str {
    let path = path.trim_end_matches(['\\', '/']);
    path.rsplit(['\\', '/']).next().unwrap_or_default()
}

fn first_text<'a>(input: &'a Value, names: &[&str]) -> Option<&'a str> {
    (names.iter())
        .filter_map(|name| input.get(*name).and_then(Value::as_str))
        .map(str::trim)
        .find(|text| !text.is_empty())
}

fn text_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

/// `origin + pathname`, as JavaScript's `URL` gives them; `None` when it is not a URL.
fn origin_and_path(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.is_empty() || host.contains(char::is_whitespace) {
        return None;
    }
    let after = &rest[end..];
    let path_end = after.find(['?', '#']).unwrap_or(after.len());
    let path = if after[..path_end].is_empty() {
        "/"
    } else {
        &after[..path_end]
    };
    Some(format!("{scheme}://{}{path}", host.to_ascii_lowercase()))
}

fn fallback_detail(input: &Value, tool: &str) -> Option<String> {
    let found = |text: String| Some(text).filter(|text| !text.is_empty());
    if let Some(path) = first_text(input, &PATH_FIELDS)
        && let Some(text) = found(compact(basename(path), 200))
    {
        return Some(text);
    }
    // Grep's pattern is the owner's search, as private as a query: only Glob's is a file name.
    if tool == "Glob"
        && let Some(pattern) = first_text(input, &PATTERN_FIELDS)
        && let Some(text) = found(compact(pattern, 200))
    {
        return Some(text);
    }
    let url = first_text(input, &URL_FIELDS)?;
    found(compact(&origin_and_path(url)?, 200))
}

fn summary(entry: &Entry, lang: Lang) -> String {
    for name in ["description", "summary", "reason"] {
        let text = compact(&text_of(entry.input.get(name)), 200);
        if !text.is_empty() {
            return text;
        }
    }
    match fallback_detail(entry.input, entry.tool) {
        Some(detail) => fill(
            word(lang, "approvalSummaryFallbackDetail"),
            "{detail}",
            &detail,
        ),
        None => word(lang, "approvalSummaryUnavailable").to_owned(),
    }
}

fn suggestion_label(suggestion: &Value, lang: Lang) -> String {
    let get = |value: &Value, name: &str| -> String {
        match value.get(name) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Null | Value::Bool(false)) | None => String::new(),
            Some(other) => other.to_string(),
        }
    };
    if !suggestion.is_object() {
        return String::new();
    }
    match suggestion["type"].as_str() {
        Some("setMode") => match suggestion["mode"].as_str() {
            Some("acceptEdits") => word(lang, "approvalSuggestionAutoEdits").into(),
            Some("plan") => word(lang, "approvalSuggestionPlanMode").into(),
            _ => {
                let mode = compact(&get(suggestion, "mode"), 18);
                if mode.is_empty() {
                    String::new()
                } else {
                    fill(word(lang, "approvalSuggestionModePrefix"), "{mode}", &mode)
                }
            }
        },
        Some("addRules") => {
            let rules = match suggestion.get("rules") {
                Some(Value::Array(rules)) => rules.clone(),
                _ => vec![suggestion.clone()],
            };
            let empty = Value::Object(Default::default());
            let first = rules.iter().find(|rule| rule.is_object()).unwrap_or(&empty);
            let behavior = [get(suggestion, "behavior"), get(first, "behavior")]
                .into_iter()
                .find(|text| !text.is_empty())
                .unwrap_or_else(|| "allow".into());
            let deny = compact(&behavior, 12) == "deny";
            let tool = [get(first, "toolName"), get(suggestion, "toolName")]
                .into_iter()
                .find(|text| !text.is_empty())
                .unwrap_or_default();
            let tool = compact(&tool, 16);
            match (tool.is_empty(), deny) {
                (false, true) => fill(
                    word(lang, "approvalSuggestionAlwaysDenyTool"),
                    "{tool}",
                    &tool,
                ),
                (false, false) => fill(
                    word(lang, "approvalSuggestionAlwaysAllowTool"),
                    "{tool}",
                    &tool,
                ),
                (true, true) => word(lang, "approvalSuggestionAlwaysDeny").into(),
                (true, false) => word(lang, "approvalSuggestionAlwaysAllow").into(),
            }
        }
        _ => String::new(),
    }
}

fn suggestion_buttons(entry: &Entry, lang: Lang) -> Vec<(usize, String)> {
    if !RICH.contains(&compact(entry.agent, 80).as_str()) {
        return vec![];
    }
    let mut buttons: Vec<(usize, String)> = Vec::new();
    for (index, suggestion) in entry.suggestions.iter().enumerate() {
        let label = compact(&suggestion_label(suggestion, lang), 28);
        if !label.is_empty() && !buttons.iter().any(|(_, seen)| *seen == label) {
            buttons.push((index, label));
        }
    }
    buttons
}

fn agent_of(entry: &Entry) -> String {
    let agent = compact(entry.agent, 80);
    if agent.is_empty() {
        "claude-code".into()
    } else {
        agent
    }
}

/// What a channel shows, or `None` when the request is not one a remote channel may answer:
/// tools the original allows unasked, and plans, whose review stays at the desk.
pub fn payload(entry: &Entry, lang: Lang) -> Option<Payload> {
    if PASSTHROUGH.contains(&entry.tool) {
        return None;
    }
    let agent = agent_of(entry);
    let folder = compact(basename(entry.cwd), 80);
    match Kind::of(entry.tool) {
        Kind::Plan => None,
        Kind::Question => {
            let asked = questions(entry.input).ok()?;
            Some(Payload::Question(Elicitation {
                title: format!("{agent} needs input"),
                // The route hands the original's builder only the normalized questions, so the
                // description it would show is always empty.
                detail: String::new(),
                agent,
                folder,
                questions: asked,
            }))
        }
        Kind::Tool => {
            let unknown = word(lang, "approvalUnknownTool");
            let tool = Some(compact(entry.tool, 80))
                .filter(|tool| !tool.is_empty())
                .unwrap_or_else(|| unknown.to_owned());
            let summary = summary(entry, lang);
            let reminder = entry.reminder.as_ref().map(|held| {
                let key = if held.paused {
                    "approvalDetailReminderValue"
                } else {
                    "approvalDetailIrreversibleValue"
                };
                fill(word(lang, key), "{reason}", &held.reason)
            });
            let mut fields = vec![
                (word(lang, "approvalDetailAgent").to_owned(), agent.clone()),
                (word(lang, "approvalDetailTool").to_owned(), tool.clone()),
            ];
            if !folder.is_empty() {
                fields.push((word(lang, "approvalDetailFolder").into(), folder.clone()));
            }
            fields.push((word(lang, "approvalDetailSummary").into(), summary.clone()));
            if let Some(reminder) = reminder {
                fields.push((word(lang, "approvalDetailReminder").into(), reminder));
            }
            if let Some(note) = &entry.review {
                let mut value = word(lang, "approvalDetailReviewValue").to_owned();
                if let Some(note) = note {
                    value = format!("{value} — {note}");
                }
                fields.push((word(lang, "approvalDetailReview").into(), value));
            }
            let detail = (fields.iter())
                .map(|(label, value)| format!("{label}: {value}"))
                .collect::<Vec<_>>()
                .join("\n");
            let title = fill(
                &fill(word(lang, "approvalRequestsTitle"), "{agent}", &agent),
                "{tool}",
                &tool,
            );
            Some(Payload::Approval(Approval {
                title,
                detail,
                fields,
                suggestions: suggestion_buttons(entry, lang),
                agent,
                tool,
                folder,
                summary,
            }))
        }
    }
}

/// What a channel brought back.
#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    Allow,
    Deny,
    /// The index of one of the request's suggestions.
    Suggestion(usize),
    /// One answer per question, in order.
    Answers(Vec<String>),
    /// Leave it to the agent's terminal.
    Terminal,
}

impl Decision {
    /// The shapes the original's channels return; anything else is no decision.
    pub fn parse(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => match text.as_str() {
                "allow" => Some(Self::Allow),
                "deny" => Some(Self::Deny),
                "terminal" => Some(Self::Terminal),
                _ => (text.strip_prefix("suggestion:"))
                    .filter(|index| !index.is_empty() && index.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|index| index.parse().ok())
                    .map(Self::Suggestion),
            },
            Value::Object(object) if object.get("action") == Some(&"suggestion".into()) => {
                (object.get("index").and_then(Value::as_u64))
                    .map(|index| Self::Suggestion(index as usize))
            }
            _ => None,
        }
    }
}

/// What the app does with a decision.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Choose(Choice),
    /// Close the request unanswered and bring the terminal forward.
    Terminal,
}

/// The decision for this request, or `None` when it cannot apply (an index that does not exist,
/// answers to something that is not a question): that is no decision at all.
pub fn outcome(request: &Request, agent: &str, decision: &Decision) -> Option<Outcome> {
    let kind = Kind::of(&request.tool);
    match (kind, decision) {
        (Kind::Plan, _) => None,
        (Kind::Question, Decision::Answers(answers)) => {
            let asked = questions(&request.input).ok()?;
            (answers.len() == asked.len() && answers.iter().all(|answer| !answer.is_empty()))
                .then(|| Outcome::Choose(Choice::Answers(answers.clone())))
        }
        // The original keeps deny semantics for Claude Code's questions sent to the terminal.
        (Kind::Question, Decision::Terminal) => Some(Outcome::Choose(Choice::Deny)),
        (Kind::Question, _) | (Kind::Tool, Decision::Answers(_)) => None,
        (Kind::Tool, Decision::Allow) => Some(Outcome::Choose(Choice::Allow)),
        (Kind::Tool, Decision::Deny) => Some(Outcome::Choose(Choice::Deny)),
        (Kind::Tool, Decision::Terminal) => Some(Outcome::Terminal),
        (Kind::Tool, Decision::Suggestion(index)) => {
            if !RICH.contains(&agent) {
                return None;
            }
            let suggestion = request.suggestions.get(*index)?;
            Some(Outcome::Choose(Choice::Suggestion(suggestion.clone())))
        }
    }
}

/// What the app does when a channel settles.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    /// Nothing yet: the bubble, another channel or the agent decides.
    Wait,
    Apply(Outcome),
    /// No bubble and no channel left that could decide: close it unanswered.
    Leave,
}

struct Running {
    channels: usize,
    settled: usize,
    /// No bubble waits for it.
    remote_only: bool,
}

/// The requests sent to channels, until one is decided. The first explicit decision wins; a
/// channel that fails, times out or answers what cannot apply decides nothing.
#[derive(Default)]
pub struct Race {
    running: HashMap<u64, Running>,
}

impl Race {
    pub fn start(&mut self, id: u64, channels: usize, remote_only: bool) {
        self.running.insert(
            id,
            Running {
                channels,
                settled: 0,
                remote_only,
            },
        );
    }

    pub fn is_running(&self, id: u64) -> bool {
        self.running.contains_key(&id)
    }

    /// One channel settled, with a decision that applies or with none.
    pub fn settle(&mut self, id: u64, outcome: Option<Outcome>) -> Verdict {
        let Some(running) = self.running.get_mut(&id) else {
            return Verdict::Wait;
        };
        if let Some(outcome) = outcome {
            self.running.remove(&id);
            return Verdict::Apply(outcome);
        }
        running.settled += 1;
        if running.remote_only && running.settled >= running.channels {
            self.running.remove(&id);
            return Verdict::Leave;
        }
        Verdict::Wait
    }

    /// Decided elsewhere, or withdrawn. Returns whether channels were still waiting.
    pub fn finish(&mut self, id: u64) -> bool {
        self.running.remove(&id).is_some()
    }
}
