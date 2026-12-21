//! Slack Block Kit messages, as the original's `slack-message-format.js`: a finished session, a
//! permission or question waiting somewhere else, and the Settings test message.
//!
//! Every agent-derived string is redacted. Strings Slack reads as mrkdwn (sections, context and
//! the fallback `text`) are also escaped, which is what keeps `<!channel>` from becoming a real
//! broadcast. Assistant output is never sent: the app does not keep it.

use crate::Lang;
use crate::remote::{Payload, folder_name};
use crate::telegram::format::{Completion, session_tag};
use crate::text::{redact, utf16_len};
use serde_json::{Value, json};

const HEADER_MAX: usize = 150;
const SECTION_MAX: usize = 2900;
const FALLBACK_MAX: usize = 3000;
const MAX_QUESTIONS: usize = 5;
const MAX_OPTIONS: usize = 5;
const QUESTION_MAX: usize = 240;
const QUESTION_HEADER_MAX: usize = 80;
const OPTION_LABEL_MAX: usize = 80;

struct Locale {
    session: &'static str,
    done: &'static str,
    interrupted: &'static str,
    permission_title: &'static str,
    permission_hint: &'static str,
    permission_hint_remote: &'static str,
    question_title: &'static str,
    question_hint: &'static str,
    question_hint_remote: &'static str,
    question_number: &'static str,
    and_more: &'static str,
    tool: &'static str,
    folder: &'static str,
    agent: &'static str,
    test_title: &'static str,
    test_body: &'static str,
}

fn locale(lang: Lang) -> Locale {
    match lang {
        Lang::English => Locale {
            session: "session",
            done: "done",
            interrupted: "interrupted",
            permission_title: "Permission needed",
            permission_hint: "Approve or deny in the desktop app.",
            permission_hint_remote: "Approve or deny in your remote approval channel (Telegram or Feishu).",
            question_title: "Answer needed",
            question_hint: "Answer in the desktop app.",
            question_hint_remote: "Answer in your remote approval channel (Telegram or Feishu).",
            question_number: "Question {n}",
            and_more: "+{n} more",
            tool: "Tool",
            folder: "Folder",
            agent: "Agent",
            test_title: "Slack notifications connected",
            test_body: "This is a test message from Clawd on Desk. If you can read this, notifications are working.",
        },
        Lang::Portuguese => Locale {
            session: "sessão",
            done: "concluída",
            interrupted: "interrompida",
            permission_title: "Aprovação necessária",
            permission_hint: "Aprove ou recuse no aplicativo de desktop.",
            permission_hint_remote: "Aprove ou recuse no seu canal remoto de aprovação (Telegram ou Feishu).",
            question_title: "Resposta necessária",
            question_hint: "Responda no aplicativo de desktop.",
            question_hint_remote: "Responda no seu canal remoto de aprovação (Telegram ou Feishu).",
            question_number: "Pergunta {n}",
            and_more: "+{n} restantes",
            tool: "Ferramenta",
            folder: "Pasta",
            agent: "Agente",
            test_title: "Notificações do Slack conectadas",
            test_body: "Esta é uma mensagem de teste do Clawd on Desk. Se você consegue ler isto, as notificações estão funcionando.",
        },
    }
}

/// A Slack message: the push-preview `text` and the card's `blocks`.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub text: String,
    pub blocks: Vec<Value>,
}

/// What a waiting permission or question shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Permission {
    pub question: bool,
    /// Answered in a remote channel (no bubble on the desk).
    pub remote: bool,
    pub title: String,
    pub tool: String,
    pub agent: String,
    pub folder: String,
    pub summary: String,
    pub questions: Vec<Asked>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    pub header: String,
    pub question: String,
    pub options: Vec<String>,
}

impl Permission {
    /// The heads-up for a remote payload, as the original's `announceSlackPermission`.
    pub fn from_payload(payload: &Payload, remote: bool) -> Self {
        match payload {
            Payload::Approval(a) => Self {
                question: false,
                remote,
                title: a.title.clone(),
                tool: a.tool.clone(),
                agent: a.agent.clone(),
                folder: a.folder.clone(),
                summary: a.summary.clone(),
                questions: Vec::new(),
            },
            Payload::Question(e) => Self {
                question: true,
                remote,
                title: e.title.clone(),
                tool: String::new(),
                agent: e.agent.clone(),
                folder: e.folder.clone(),
                summary: e.detail.clone(),
                questions: (e.questions.iter())
                    .map(|q| Asked {
                        header: q.header.clone(),
                        question: q.question.clone(),
                        options: q.options.iter().map(|o| o.label.clone()).collect(),
                    })
                    .collect(),
            },
        }
    }
}

/// Line breaks made plain, and control characters turned into a space.
fn safe(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        let control =
            matches!(c, '\u{0}'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{7f}');
        if control {
            if !in_run {
                out.push(' ');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}

/// Slack mrkdwn needs only `&`, `<` and `>` escaped.
pub fn escape(text: &str) -> String {
    safe(text)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn redact_plain(text: &str) -> String {
    redact(&safe(text))
}

fn redact_mrkdwn(text: &str) -> String {
    escape(&redact(&safe(text)))
}

/// At most `max` UTF-16 units, never splitting a character.
fn clip(text: &str, max: usize) -> String {
    let text = safe(text);
    let mut length = 0;
    let mut out = String::new();
    for c in text.chars() {
        if length + c.len_utf16() > max {
            break;
        }
        length += c.len_utf16();
        out.push(c);
    }
    out
}

/// Clipped without leaving half an entity (`&am`) at the end.
fn clip_mrkdwn(text: &str, max: usize) -> String {
    let mut out = clip(text, max);
    if let Some(at) = out.rfind('&') {
        let tail = &out[at + 1..];
        if tail.len() <= 4 && tail.chars().all(|c| c.is_ascii_alphabetic()) {
            out.truncate(at);
        }
    }
    out
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

fn header_block(text: &str) -> Value {
    let mut text = clip(text, HEADER_MAX);
    if text.is_empty() {
        text = " ".into();
    }
    json!({"type": "header", "text": {"type": "plain_text", "text": text, "emoji": true}})
}

fn section_block(text: &str) -> Value {
    json!({"type": "section", "text": {"type": "mrkdwn", "text": clip_mrkdwn(text, SECTION_MAX)}})
}

fn context_block(text: &str) -> Value {
    json!({"type": "context", "elements": [{"type": "mrkdwn", "text": clip_mrkdwn(text, SECTION_MAX)}]})
}

fn tag(session: &str) -> String {
    let tag = session_tag(session);
    if tag.is_empty() {
        tag
    } else {
        format!("#{tag}")
    }
}

/// A finished or interrupted session, as the original's `buildCompletionMessage` with the
/// output left out.
pub fn completion(completion: &Completion, lang: Lang) -> Message {
    let words = locale(lang);
    let (icon, status) = if completion.interrupted {
        ("⚠️", words.interrupted)
    } else {
        ("✅", words.done)
    };
    let title = (completion.title.as_deref())
        .filter(|t| !js_trim(t).is_empty())
        .unwrap_or(words.session);
    let folder = folder_name(completion.folder.as_deref().unwrap_or_default());
    let tag = tag(&completion.session);

    let mut meta = Vec::new();
    if !completion.agent.is_empty() {
        meta.push(redact_mrkdwn(&completion.agent));
    }
    if !folder.is_empty() {
        meta.push(redact_mrkdwn(folder));
    }
    if let Some(host) = completion.host.as_deref().filter(|h| !h.is_empty()) {
        meta.push(redact_mrkdwn(host));
    }
    if !tag.is_empty() {
        meta.push(tag.clone());
    }
    let mut status_line = format!("*{}*", escape(status));
    if !meta.is_empty() {
        status_line.push_str(&format!("  ·  {}", meta.join(" · ")));
    }
    let blocks = vec![
        header_block(&format!("{icon} {}", redact_plain(title))),
        section_block(&status_line),
    ];

    let mut fallback_meta = Vec::new();
    let folder = redact_mrkdwn(folder);
    if !folder.is_empty() {
        fallback_meta.push(folder);
    }
    if !tag.is_empty() {
        fallback_meta.push(tag);
    }
    let mut fallback = format!("{icon} {} ({status})", redact_mrkdwn(title));
    if !fallback_meta.is_empty() {
        fallback.push_str(&format!(" — {}", fallback_meta.join(" · ")));
    }
    Message {
        text: clip_mrkdwn(&fallback, FALLBACK_MAX),
        blocks,
    }
}

fn questions(asked: &[Asked], words: &Locale) -> Vec<String> {
    let shown = &asked[..asked.len().min(MAX_QUESTIONS)];
    let omitted_questions = asked.len() - shown.len();
    let mut sections = Vec::new();
    for (index, question) in shown.iter().enumerate() {
        let mut header = clip_mrkdwn(
            js_trim(&redact_mrkdwn(&question.header)),
            QUESTION_HEADER_MAX,
        );
        if header.is_empty() {
            header = words
                .question_number
                .replace("{n}", &(index + 1).to_string());
        }
        let body = clip_mrkdwn(&redact_mrkdwn(&question.question), QUESTION_MAX);
        let labels: Vec<String> = (question.options.iter())
            .map(|label| clip_mrkdwn(js_trim(&redact_mrkdwn(label)), OPTION_LABEL_MAX))
            .filter(|label| !label.is_empty())
            .collect();
        let base: Vec<String> = [format!("*{header}*"), body]
            .into_iter()
            .filter(|line| !line.is_empty())
            .collect();
        let question_omission = if index == shown.len() - 1 && omitted_questions > 0 {
            words
                .and_more
                .replace("{n}", &omitted_questions.to_string())
        } else {
            String::new()
        };
        let mut lines: Vec<String> = Vec::new();
        for label in labels.iter().take(MAX_OPTIONS) {
            let candidate = format!("  • {label}");
            let left = labels.len() - lines.len() - 1;
            let mut trial: Vec<String> = base.iter().chain(&lines).cloned().collect();
            trial.push(candidate.clone());
            if left > 0 {
                trial.push(format!(
                    "  • {}",
                    words.and_more.replace("{n}", &left.to_string())
                ));
            }
            if !question_omission.is_empty() {
                trial.push(String::new());
                trial.push(question_omission.clone());
            }
            if utf16_len(&trial.join("\n")) > SECTION_MAX {
                break;
            }
            lines.push(candidate);
        }
        let omitted = labels.len() - lines.len();
        if omitted > 0 {
            lines.push(format!(
                "  • {}",
                words.and_more.replace("{n}", &omitted.to_string())
            ));
        }
        let mut section: Vec<String> = base.into_iter().chain(lines).collect();
        if !question_omission.is_empty() {
            section.push(String::new());
            section.push(question_omission);
        }
        sections.push(section.join("\n"));
    }
    sections
}

/// The read-only heads-up for a waiting permission or question, as the original's
/// `buildPermissionMessage`.
pub fn permission(p: &Permission, lang: Lang) -> Message {
    let words = locale(lang);
    let (icon, title) = if p.question {
        ("❓", words.question_title)
    } else {
        ("⏳", words.permission_title)
    };
    let hint = match (p.question, p.remote) {
        (true, true) => words.question_hint_remote,
        (true, false) => words.question_hint,
        (false, true) => words.permission_hint_remote,
        (false, false) => words.permission_hint,
    };
    let own_title = safe(&p.title);
    let raw_title = match js_trim(&own_title) {
        "" => title,
        trimmed => trimmed,
    };
    let mut blocks = vec![header_block(&format!("{icon} {title}"))];
    let mut lines = Vec::new();
    if !p.question {
        lines.push(format!("*{}*", redact_mrkdwn(raw_title)));
    }
    let mut fields = Vec::new();
    if !p.question && !p.tool.is_empty() {
        fields.push(format!(
            "*{}:* {}",
            escape(words.tool),
            redact_mrkdwn(&p.tool)
        ));
    }
    if !p.agent.is_empty() {
        fields.push(format!(
            "*{}:* {}",
            escape(words.agent),
            redact_mrkdwn(&p.agent)
        ));
    }
    let folder = folder_name(&p.folder);
    if !folder.is_empty() {
        fields.push(format!(
            "*{}:* {}",
            escape(words.folder),
            redact_mrkdwn(folder)
        ));
    }
    if !fields.is_empty() {
        lines.push(fields.join("\n"));
    }
    if p.question {
        if !lines.is_empty() {
            blocks.push(section_block(&lines.join("\n\n")));
        }
        for section in questions(&p.questions, &words) {
            blocks.push(section_block(&section));
        }
    } else {
        let detail = safe(&p.summary);
        let detail = js_trim(&detail);
        if !detail.is_empty() {
            lines.push(redact_mrkdwn(detail));
        }
        blocks.push(section_block(&lines.join("\n\n")));
    }
    blocks.push(context_block(&format!("ℹ️ {}", escape(hint))));

    let subject = if p.question {
        redact_mrkdwn(&p.agent)
    } else {
        redact_mrkdwn(raw_title)
    };
    let fallback = if subject.is_empty() {
        format!("{icon} {title}")
    } else {
        format!("{icon} {title}: {subject}")
    };
    Message {
        text: clip_mrkdwn(&fallback, FALLBACK_MAX),
        blocks,
    }
}

/// The Settings "send test" message.
pub fn test(lang: Lang) -> Message {
    let words = locale(lang);
    Message {
        text: words.test_title.into(),
        blocks: vec![
            header_block(&format!("🦀 {}", words.test_title)),
            section_block(&escape(words.test_body)),
        ],
    }
}
