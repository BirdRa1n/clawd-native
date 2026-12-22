//! Feishu/Lark interactive cards and what a tap on one says, as the original's
//! `feishu-approval-client.js` builders and action parsers.
//!
//! Agent text is redacted and stripped of line breaks and bidi controls; text in `lark_md` also
//! loses Markdown and structure characters, so it cannot forge a status line, a link or a mention.
//! A question's options go out as their numbers, so a label quoting a secret never rides the wire.

use crate::remote::{Approval, Elicitation};
use crate::text::{redact, strip_invisible, utf16_len};
use crate::{Lang, fill, word};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const ROW: usize = 3;
const MAX_QUESTIONS: usize = 5;
const MAX_OPTIONS: usize = 5;
const MAX_TEXT: usize = 600;

/// Words and brand for a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub lang: Lang,
    pub lark: bool,
}

impl Context {
    fn t(&self, key: &'static str) -> &'static str {
        word(self.lang, key)
    }

    fn line(&self, label: &str, value: &str) -> String {
        fill(
            &fill(self.t("feishuCardLine"), "{label}", label),
            "{value}",
            value,
        )
    }
}

fn safe_md(text: &str) -> String {
    strip_invisible(&redact(text))
        .chars()
        .filter(|c| !"*_~`[]()<>#|".contains(*c))
        .collect()
}

fn safe_plain(text: &str) -> String {
    strip_invisible(&redact(text))
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// Trimmed, and cut to `max` UTF-16 units with an ellipsis.
pub fn clamp(text: &str, max: usize) -> String {
    let text = js_trim(text);
    if utf16_len(text) <= max {
        return text.to_owned();
    }
    let keep = max.saturating_sub(1);
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        if used + c.len_utf16() > keep {
            break;
        }
        used += c.len_utf16();
        out.push(c);
    }
    out.push('…');
    out
}

fn button(text: &str, value: Value, kind: &str) -> Value {
    json!({"tag": "button", "text": {"tag": "plain_text", "content": text}, "type": kind, "value": value})
}

fn div(content: &str) -> Value {
    json!({"tag": "div", "text": {"tag": "lark_md", "content": content}})
}

fn card(template: &str, title: &str, elements: Vec<Value>) -> Value {
    json!({
        "config": {"wide_screen_mode": true, "update_multi": true},
        "header": {"template": template, "title": {"tag": "plain_text", "content": title}},
        "elements": elements,
    })
}

fn approval_detail(approval: &Approval) -> String {
    let detail = if approval.detail.is_empty() {
        &approval.title
    } else {
        &approval.detail
    };
    safe_md(detail)
}

/// The approval card. `None` without a title, as the original refuses one.
pub fn approval(approval: &Approval, request: &str, cx: Context) -> Option<Value> {
    let title = js_trim(&approval.title);
    if title.is_empty() {
        return None;
    }
    let value = |decision: String| json!({"requestId": request, "decision": decision});
    let mut actions = vec![
        button(
            cx.t("feishuCardButtonAllow"),
            value("allow".into()),
            "primary",
        ),
        button(cx.t("feishuCardButtonDeny"), value("deny".into()), "danger"),
    ];
    if approval.agent != "deepseek-harness" {
        actions.push(button(
            cx.t("feishuCardButtonTerminal"),
            value("terminal".into()),
            "default",
        ));
    }
    for (index, label) in &approval.suggestions {
        if js_trim(label).is_empty() {
            continue;
        }
        actions.push(button(
            &safe_plain(js_trim(label)),
            value(format!("suggestion:{index}")),
            "default",
        ));
    }
    let mut elements = vec![div(&approval_detail(approval))];
    elements
        .extend((actions.chunks(ROW)).map(|row| json!({"tag": "action", "actions": row.to_vec()})));
    let header = fill(
        cx.t("feishuCardApprovalHeader"),
        "{name}",
        &safe_plain(title),
    );
    Some(card("orange", &header, elements))
}

/// How a request ended, for the card that replaces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    Allow,
    Deny,
    Suggestion,
    Terminal,
    /// Answered (questions only).
    Submitted,
    /// Nobody decided here: resolved elsewhere, or gone.
    Cancelled,
}

/// Who decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Desktop,
    Feishu,
    Remote,
}

fn source_label(source: Option<Source>, cx: Context) -> Option<&'static str> {
    Some(match source? {
        Source::Desktop => cx.t("feishuCardSourceDesktop"),
        Source::Feishu if cx.lark => cx.t("feishuCardSourceLark"),
        Source::Feishu => cx.t("feishuCardSourceFeishu"),
        Source::Remote => cx.t("feishuCardSourceRemote"),
    })
}

/// The card an approval becomes once it is over. `label` replaces the result line.
pub fn approval_status(
    approval: &Approval,
    ended: &Ended,
    source: Option<Source>,
    label: Option<&str>,
    cx: Context,
) -> Value {
    let (template, title, result) = match ended {
        Ended::Deny => (
            "red",
            "feishuCardStatusDeniedTitle",
            "feishuCardStatusDeniedResult",
        ),
        Ended::Terminal => (
            "blue",
            "feishuCardStatusTerminalTitle",
            "feishuCardStatusTerminalResult",
        ),
        Ended::Cancelled => (
            "blue",
            "feishuCardStatusCancelledTitle",
            "feishuCardStatusCancelledResult",
        ),
        Ended::Suggestion => (
            "green",
            "feishuCardStatusSuggestionTitle",
            "feishuCardStatusSuggestionResult",
        ),
        Ended::Allow | Ended::Submitted => (
            "green",
            "feishuCardStatusApprovedTitle",
            "feishuCardStatusApprovedResult",
        ),
    };
    let result = label
        .map(js_trim)
        .filter(|l| !l.is_empty())
        .unwrap_or(cx.t(result));
    let mut lines = vec![
        approval_detail(approval),
        String::new(),
        cx.line(cx.t("feishuCardResultLabel"), &safe_md(result)),
    ];
    if let Some(source) = source_label(source, cx) {
        lines.push(cx.line(cx.t("feishuCardSourceLabel"), source));
    }
    card(template, cx.t(title), vec![div(&lines.join("\n"))])
}

/// A question as a card shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// Its place in the agent's list, which keys the answers.
    pub index: usize,
    pub header: String,
    pub question: String,
    pub multi: bool,
    pub options: Vec<String>,
}

/// The questions a card can ask, as the original's `normalizeElicitationPayload`.
#[derive(Clone, Debug, PartialEq)]
pub struct Questions {
    pub title: String,
    pub detail: String,
    pub agent: String,
    pub folder: String,
    pub asked: Vec<Asked>,
}

impl Questions {
    pub fn new(elicitation: &Elicitation) -> Option<Self> {
        let title = clamp(&elicitation.title, 120);
        if title.is_empty() {
            return None;
        }
        let asked: Vec<Asked> = (elicitation.questions.iter().take(MAX_QUESTIONS))
            .enumerate()
            .filter_map(|(index, q)| {
                let question = clamp(&q.question, 240);
                (!question.is_empty()).then(|| Asked {
                    index,
                    header: clamp(&q.header, 80),
                    question,
                    multi: q.multi,
                    options: (q.options.iter().take(MAX_OPTIONS))
                        .map(|o| clamp(&o.label, 80))
                        .filter(|l| !l.is_empty())
                        .collect(),
                })
            })
            .collect();
        if asked.is_empty() {
            return None;
        }
        Some(Self {
            title,
            detail: clamp(&elicitation.detail, MAX_TEXT),
            agent: clamp(&elicitation.agent, 80),
            folder: clamp(&elicitation.folder, 80),
            asked,
        })
    }

    fn detail(&self, cx: Context) -> String {
        let mut lines = Vec::new();
        if !self.agent.is_empty() {
            lines.push(cx.line(cx.t("feishuCardFieldAgent"), &safe_md(&self.agent)));
        }
        if !self.folder.is_empty() {
            lines.push(cx.line(cx.t("feishuCardFieldFolder"), &safe_md(&self.folder)));
        }
        if !self.detail.is_empty() {
            lines.push(cx.line(cx.t("feishuCardFieldDetail"), &safe_md(&self.detail)));
        }
        lines.join("\n")
    }
}

/// Answers so far, by the question's place in the agent's list.
pub type Answers = BTreeMap<usize, String>;

fn question_title(asked: &Asked, position: usize, cx: Context) -> String {
    if asked.header.is_empty() {
        fill(
            cx.t("feishuCardQuestionTitle"),
            "{n}",
            &(position + 1).to_string(),
        )
    } else {
        asked.header.clone()
    }
}

fn answer_parts(answer: Option<&String>) -> Vec<String> {
    let text = clamp(answer.map_or("", String::as_str), MAX_TEXT);
    if text.is_empty() {
        return Vec::new();
    }
    (text.split(','))
        .map(|part| clamp(part, MAX_TEXT))
        .filter(|part| !part.is_empty())
        .collect()
}

/// The card for question `position` of `questions` (clamped to the last).
pub fn questions(
    questions: &Questions,
    request: &str,
    position: usize,
    answers: &Answers,
    cx: Context,
) -> Value {
    let total = questions.asked.len();
    let position = position.min(total - 1);
    let asked = &questions.asked[position];
    let mut elements = Vec::new();
    let detail = questions.detail(cx);
    if !detail.is_empty() {
        elements.push(div(&detail));
    }
    let progress = if total > 1 {
        format!("**{} / {total}**\n", position + 1)
    } else {
        String::new()
    };
    let hint = match (asked.options.is_empty(), asked.multi) {
        (true, _) => cx.t("feishuCardQuestionHintInput"),
        (false, true) => cx.t("feishuCardQuestionHintMulti"),
        (false, false) => cx.t("feishuCardQuestionHintSingle"),
    };
    elements.push(div(&format!(
        "{progress}**{}**\n{}\n\n{hint}",
        safe_md(&question_title(asked, position, cx)),
        safe_md(&asked.question)
    )));
    let answered: Vec<String> = (questions.asked.iter().enumerate())
        .filter(|(i, _)| *i != position)
        .filter_map(|(i, q)| {
            let answer = answers.get(&q.index).filter(|a| !a.is_empty())?;
            Some(cx.line(&safe_md(&question_title(q, i, cx)), &safe_md(answer)))
        })
        .collect();
    if !answered.is_empty() {
        elements.push(div(&answered.join("\n")));
    }

    let chosen = answer_parts(answers.get(&asked.index));
    let mut form = Vec::new();
    if !asked.options.is_empty() {
        let mut by_label = BTreeMap::new();
        for (i, label) in asked.options.iter().enumerate() {
            by_label.insert(label.as_str(), i.to_string());
        }
        let options: Vec<Value> = (asked.options.iter().enumerate())
            .map(|(i, label)| {
                json!({"text": {"tag": "plain_text", "content": safe_plain(label)}, "value": i.to_string()})
            })
            .collect();
        let (tag, placeholder) = if asked.multi {
            ("multi_select_static", "feishuCardSelectPlaceholderMulti")
        } else {
            ("select_static", "feishuCardSelectPlaceholderSingle")
        };
        let mut component = json!({
            "tag": tag,
            "name": format!("q_{position}"),
            "placeholder": {"tag": "plain_text", "content": cx.t(placeholder)},
            "options": options,
        });
        let selected: Vec<&String> = chosen
            .iter()
            .filter_map(|label| by_label.get(label.as_str()))
            .collect();
        if asked.multi && !selected.is_empty() {
            component["selected_values"] = json!(selected);
        } else if !selected.is_empty() {
            component["initial_option"] = json!(selected[0]);
        }
        form.push(component);
    }
    let other: Vec<&str> = (chosen.iter())
        .map(String::as_str)
        .filter(|part| !asked.options.iter().any(|label| label == part))
        .collect();
    let placeholder = if asked.options.is_empty() {
        "feishuCardAnswerPlaceholder"
    } else {
        "feishuCardOtherPlaceholder"
    };
    form.push(json!({
        "tag": "input",
        "name": format!("q_{position}_other"),
        "placeholder": {"tag": "plain_text", "content": cx.t(placeholder)},
        "default_value": safe_plain(&other.join(", ")),
    }));
    let last = position + 1 >= total;
    let mut submit = button(
        cx.t(if last {
            "feishuCardButtonSubmit"
        } else {
            "feishuCardButtonNext"
        }),
        json!({"requestId": request, "kind": "elicitation-step", "questionIndex": position, "final": last}),
        "primary",
    );
    submit["name"] = if last {
        format!("elicitation_submit_{position}")
    } else {
        format!("elicitation_next_{position}")
    }
    .into();
    submit["action_type"] = "form_submit".into();
    form.push(submit);
    elements.push(
        json!({"tag": "form", "name": format!("elicitation_form_{position}"), "elements": form}),
    );

    let mut navigation = Vec::new();
    if position > 0 {
        navigation.push(button(
            cx.t("feishuCardButtonBack"),
            json!({"requestId": request, "kind": "elicitation-back", "questionIndex": position}),
            "default",
        ));
    }
    navigation.push(button(
        cx.t("feishuCardButtonTerminal"),
        json!({"requestId": request, "decision": "terminal"}),
        "default",
    ));
    elements.push(json!({"tag": "action", "actions": navigation}));
    let header = fill(
        cx.t("feishuCardElicitationHeader"),
        "{name}",
        &safe_plain(if questions.agent.is_empty() {
            &questions.title
        } else {
            &questions.agent
        }),
    );
    card("orange", &header, elements)
}

/// The card questions become once they are over.
pub fn questions_status(
    questions: &Questions,
    ended: &Ended,
    source: Option<Source>,
    cx: Context,
) -> Value {
    let (template, title, result) = match ended {
        Ended::Submitted => (
            "green",
            "feishuCardStatusSubmittedTitle",
            "feishuCardStatusSubmittedResult",
        ),
        Ended::Terminal => (
            "blue",
            "feishuCardStatusTerminalTitle",
            "feishuCardStatusTerminalResult",
        ),
        _ => (
            "blue",
            "feishuCardStatusCancelledTitle",
            "feishuCardStatusInputCancelledResult",
        ),
    };
    let mut lines = vec![
        questions.detail(cx),
        String::new(),
        cx.line(cx.t("feishuCardResultLabel"), cx.t(result)),
    ];
    if let Some(source) = source_label(source, cx) {
        lines.push(cx.line(cx.t("feishuCardSourceLabel"), source));
    }
    card(template, cx.t(title), vec![div(&lines.join("\n"))])
}

// --- taps --------------------------------------------------------------------------------------

/// What a tap on an approval card asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Allow,
    Deny,
    Terminal,
    Suggestion(usize),
}

/// A tap, with who made it and which card it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tap<T> {
    pub operator: String,
    pub request: String,
    pub what: T,
}

/// What a tap on a question card asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Terminal,
    Back(i64),
    Answer {
        position: i64,
        last: bool,
        answers: Answers,
    },
}

fn action_value(event: &Value) -> Option<Map<String, Value>> {
    match event.get("action")?.get("value")? {
        Value::Object(map) => Some(map.clone()),
        Value::String(text) if !text.trim().is_empty() => match serde_json::from_str(text) {
            Ok(Value::Object(map)) => Some(map),
            _ => None,
        },
        _ => None,
    }
}

/// The request a tap names, whatever else it says.
pub fn tap_request(event: &Value) -> String {
    action_value(event)
        .and_then(|v| v.get("requestId")?.as_str().map(String::from))
        .unwrap_or_default()
}

fn operator(event: &Value, id_type: &str) -> String {
    let aliases: [&str; 2] = match id_type {
        "user_id" => ["user_id", "userId"],
        "union_id" => ["union_id", "unionId"],
        _ => ["open_id", "openId"],
    };
    let operator = event.get("operator").filter(|o| o.is_object());
    for key in aliases {
        for source in [operator, Some(event)].into_iter().flatten() {
            if let Some(id) = source
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                return id.into();
            }
        }
    }
    String::new()
}

fn request_of(value: &Map<String, Value>) -> Option<String> {
    value
        .get("requestId")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// A tap on an approval card, as the original's `normalizeActionEvent`.
pub fn approval_tap(event: &Value, id_type: &str) -> Option<Tap<Pick>> {
    let value = action_value(event)?;
    let request = request_of(&value)?;
    let what = match value.get("decision")?.as_str()? {
        "allow" => Pick::Allow,
        "deny" => Pick::Deny,
        "terminal" => Pick::Terminal,
        other => {
            let digits = other.strip_prefix("suggestion:")?;
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Pick::Suggestion(digits.parse().ok()?)
        }
    };
    Some(Tap {
        operator: operator(event, id_type),
        request,
        what,
    })
}

fn js_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(js_string).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
        other => other.to_string(),
    }
}

fn scalar(value: &Value) -> String {
    if let Value::Object(map) = value {
        let candidates = [
            map.get("value"),
            map.get("text").and_then(|t| t.get("content")),
            map.get("content"),
            map.get("label"),
        ];
        for candidate in candidates.into_iter().flatten() {
            let text = clamp(&js_string(candidate), MAX_TEXT);
            if !text.is_empty() {
                return text;
            }
        }
        return String::new();
    }
    clamp(&js_string(value), MAX_TEXT)
}

fn scalars(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items.iter().map(scalar).filter(|s| !s.is_empty()).collect(),
        Some(value) => Some(scalar(value))
            .filter(|s| !s.is_empty())
            .into_iter()
            .collect(),
        None => Vec::new(),
    }
}

fn form_value(event: &Value) -> Map<String, Value> {
    let action = event.get("action").filter(|a| a.is_object());
    let candidates = [
        action.and_then(|a| a.get("form_value")),
        action.and_then(|a| a.get("formValue")),
        event.get("form_value"),
        event.get("formValue"),
    ];
    let mut out = Map::new();
    for candidate in candidates.into_iter().flatten() {
        let Some(map) = candidate.as_object() else {
            continue;
        };
        for (key, value) in map {
            if let Value::Array(_) = value {
                let values = scalars(Some(value));
                if !values.is_empty() {
                    out.insert(key.clone(), json!(values));
                }
                continue;
            }
            let text = scalar(value);
            if !text.is_empty() {
                out.insert(key.clone(), text.into());
            }
        }
    }
    let input = (action.and_then(|a| a.get("input_value").or_else(|| a.get("inputValue"))))
        .map(|v| clamp(&js_string(v), MAX_TEXT))
        .unwrap_or_default();
    if !input.is_empty() {
        out.insert("input_value".into(), input.into());
    }
    out
}

fn answer(asked: &Asked, position: usize, form: &Map<String, Value>) -> String {
    let mut parts: Vec<String> = scalars(form.get(&format!("q_{position}")))
        .into_iter()
        .filter_map(|index| {
            let n: f64 = index.trim().parse().ok()?;
            (n.fract() == 0.0 && n >= 0.0 && (n as usize) < asked.options.len())
                .then(|| asked.options[n as usize].clone())
        })
        .collect();
    let other_value = (form.get(&format!("q_{position}_other")))
        .filter(|v| !js_string(v).is_empty())
        .or_else(|| form.get("input_value"));
    let other = other_value.map(scalar).unwrap_or_default();
    if !other.is_empty() {
        parts.push(other);
    }
    let mut seen = Vec::new();
    for part in parts {
        if !part.is_empty() && !seen.contains(&part) {
            seen.push(part);
        }
    }
    seen.join(", ")
}

fn integer(value: Option<&Value>) -> Option<i64> {
    let n = value?.as_f64()?;
    (n.fract() == 0.0).then_some(n as i64)
}

/// A tap on a question card, as the original's `normalizeElicitationActionEvent`.
pub fn question_tap(event: &Value, questions: &[Asked], id_type: &str) -> Option<Tap<Step>> {
    let value = action_value(event)?;
    let request = request_of(&value)?;
    let operator = operator(event, id_type);
    let tap = |what| {
        Some(Tap {
            operator: operator.clone(),
            request: request.clone(),
            what,
        })
    };
    if value.get("decision").and_then(Value::as_str) == Some("terminal") {
        return tap(Step::Terminal);
    }
    match value.get("kind").and_then(Value::as_str)? {
        "elicitation-back" => tap(Step::Back(
            integer(value.get("questionIndex")).unwrap_or(-1),
        )),
        "elicitation-step" => {
            let position = integer(value.get("questionIndex")).unwrap_or(-1);
            let asked = usize::try_from(position)
                .ok()
                .and_then(|p| questions.get(p))?;
            let text = answer(asked, position as usize, &form_value(event));
            if text.is_empty() {
                return None;
            }
            let answers = Answers::from([(asked.index, text)]);
            tap(Step::Answer {
                position,
                last: value.get("final") == Some(&Value::Bool(true)),
                answers,
            })
        }
        _ => None,
    }
}
