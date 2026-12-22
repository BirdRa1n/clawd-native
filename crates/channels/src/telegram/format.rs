//! Telegram messages in the safe subset of its HTML, with a plain twin for when Telegram
//! refuses the HTML, as the original's `telegram-message-format.js` and `telegram-companion.js`.
//!
//! Every dynamic value is escaped; tags come only from the message's own structure, so a
//! value cannot add a link, a mention or a status line. Links in agent output stay text.

use crate::Lang;
use crate::remote::Approval;
use crate::text::utf16_len;
use clawd_core::markdown::{Block, Span, parse};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

/// The original's `MAX_MESSAGE_TEXT`.
pub const MAX: usize = 3800;
const NOTIFICATION_MAX: usize = 3600;
const MARKER: &str = "…";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Style {
    bold: bool,
    italic: bool,
    code: bool,
    pre: bool,
    /// `@name` becomes `＠name`, so Telegram does not mention anyone.
    neutralize: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Segment {
    text: String,
    style: Style,
}

impl Segment {
    fn shown(&self) -> String {
        if self.style.neutralize && !self.style.code && !self.style.pre {
            neutralize(&self.text)
        } else {
            self.text.clone()
        }
    }
}

/// A message ready to send: `html` with `parse_mode: HTML`, or `plain` without one.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub html: String,
    pub plain: String,
    pub truncated: bool,
    segments: Vec<Segment>,
}

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[^\p{L}\p{N}_])@([A-Za-z0-9_]{5,32})(?-u:\b)").unwrap());

/// The original's `neutralizeTelegramMentions`.
pub fn neutralize(text: &str) -> String {
    MENTION.replace_all(text, "$1＠$2").into_owned()
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn cut16(text: &str, max: usize) -> String {
    crate::settings_util::slice16(text, max)
}

fn build(segments: Vec<Segment>, max: usize, marker: &str, truncated: bool) -> Message {
    let total: usize = segments.iter().map(|s| utf16_len(&s.shown())).sum();
    let (segments, truncated) = if total <= max {
        (segments, truncated)
    } else {
        let mut budget = max.saturating_sub(utf16_len(marker));
        let mut kept = Vec::new();
        for segment in segments {
            let shown = segment.shown();
            let len = utf16_len(&shown);
            if len <= budget {
                budget -= len;
                kept.push(segment);
                continue;
            }
            // Cut the text before neutralizing: `＠` and `@` are one unit each.
            let text = cut16(&segment.text, budget);
            if !text.is_empty() {
                kept.push(Segment {
                    text,
                    style: segment.style,
                });
            }
            break;
        }
        kept.push(Segment {
            text: marker.into(),
            style: Style::default(),
        });
        (kept, true)
    };
    let mut html = String::new();
    let mut plain = String::new();
    for segment in &segments {
        let shown = segment.shown();
        plain.push_str(&shown);
        let mut part = escape(&shown);
        let s = segment.style;
        if s.pre {
            part = format!("<pre><code>{part}</code></pre>");
        } else if s.code {
            part = format!("<code>{part}</code>");
        }
        if s.italic {
            part = format!("<i>{part}</i>");
        }
        if s.bold {
            part = format!("<b>{part}</b>");
        }
        html.push_str(&part);
    }
    Message {
        html,
        plain,
        truncated,
        segments,
    }
}

fn text(text: impl Into<String>) -> Segment {
    Segment {
        text: text.into(),
        style: Style::default(),
    }
}

fn styled(text: impl Into<String>, bold: bool, neutralize: bool) -> Segment {
    Segment {
        text: text.into(),
        style: Style {
            bold,
            neutralize,
            ..Style::default()
        },
    }
}

/// Plain text, escaped and bounded.
pub fn plain(value: &str, max: usize) -> Message {
    build(vec![styled(value, false, true)], max, MARKER, false)
}

/// The original's `buildTelegramApprovalMessage`.
pub fn approval_message(approval: &Approval) -> Message {
    let mut segments = vec![styled(approval.title.trim(), true, true)];
    let fields: Vec<_> = (approval.fields.iter())
        .map(|(label, value)| (label.trim(), value.trim()))
        .filter(|(label, value)| !label.is_empty() && !value.is_empty())
        .collect();
    if fields.is_empty() {
        let detail = approval.detail.trim();
        if !detail.is_empty() {
            segments.push(text("\n\n"));
            segments.push(styled(detail, false, true));
        }
    }
    for (label, value) in fields {
        segments.push(text("\n\n"));
        segments.push(styled(format!("{label}:"), true, false));
        segments.push(text(" "));
        segments.push(styled(value, false, true));
    }
    build(segments, MAX, MARKER, false)
}

/// Lines of a question card, all plain text.
pub fn lines_message(lines: &[String], bold_first: bool) -> Message {
    let mut segments = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            segments.push(text("\n\n"));
        }
        segments.push(styled(line.as_str(), bold_first && index == 0, true));
    }
    build(segments, MAX, MARKER, false)
}

/// The original's `appendTelegramStatus`: the message, cut to leave room, and a bold status.
pub fn append_status(message: &Message, status: &str, max: usize) -> Message {
    let separator = "\n\n";
    let status_len = utf16_len(status).min(max.saturating_sub(2));
    let budget = max.saturating_sub(separator.len() + status_len);
    let base = build(message.segments.clone(), budget, MARKER, message.truncated);
    let mut segments = base.segments;
    segments.push(text(separator));
    segments.push(styled(cut16(status, status_len), true, false));
    build(segments, max, MARKER, base.truncated)
}

fn spans(spans: &[Span], bold: bool, into: &mut Vec<Segment>) {
    for span in spans {
        into.push(Segment {
            text: span.text.clone(),
            style: Style {
                bold: bold || span.bold,
                italic: span.italic,
                code: span.code,
                pre: false,
                neutralize: true,
            },
        });
    }
}

/// Agent output in the safe subset: headings and bold, italic, inline and block code, lists,
/// quotes and rules. What it does not understand stays as text.
pub fn render_markdown(markdown: &str, max: usize) -> Message {
    let mut segments = Vec::new();
    let mut previous_item = false;
    for (index, block) in parse(markdown).iter().enumerate() {
        let item = matches!(block, Block::Item { .. });
        if index > 0 {
            segments.push(text(if item && previous_item { "\n" } else { "\n\n" }));
        }
        previous_item = item;
        match block {
            Block::Heading { spans: s, .. } => spans(s, true, &mut segments),
            Block::Paragraph(s) => spans(s, false, &mut segments),
            Block::Item {
                marker,
                depth,
                spans: s,
            } => {
                segments.push(text(format!("{}{marker} ", "  ".repeat(*depth))));
                spans(s, false, &mut segments);
            }
            Block::Quote(s) => {
                segments.push(text("▎ "));
                spans(s, false, &mut segments);
            }
            Block::Code(code) => segments.push(Segment {
                text: code.clone(),
                style: Style {
                    pre: true,
                    ..Style::default()
                },
            }),
            Block::Rule => segments.push(text("———")),
        }
    }
    build(segments, max, MARKER, false)
}

/// A finished session, as the snapshot shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completion {
    pub session: String,
    pub title: Option<String>,
    pub agent: String,
    pub folder: Option<String>,
    pub host: Option<String>,
    pub interrupted: bool,
}

/// The original's `buildDisplaySessionTag`: ten hex digits of the session id's SHA-256.
pub fn session_tag(id: &str) -> String {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let digest = Sha256::digest(trimmed.as_bytes());
    digest
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()[..10]
        .to_owned()
}

struct Locale {
    session: &'static str,
    done: &'static str,
    interrupted: &'static str,
    truncated: &'static str,
}

fn locale(lang: Lang) -> Locale {
    match lang {
        Lang::English => Locale {
            session: "session",
            done: "done",
            interrupted: "interrupted",
            truncated: "truncated",
        },
        Lang::Portuguese => Locale {
            session: "sessão",
            done: "concluída",
            interrupted: "interrompida",
            truncated: "truncado",
        },
    }
}

/// The original's `formatTelegramNotificationMessage`, without the assistant's output.
pub fn completion_message(completion: &Completion, lang: Lang) -> Message {
    let words = locale(lang);
    let (icon, status) = if completion.interrupted {
        ("⚠️", words.interrupted)
    } else {
        ("✅", words.done)
    };
    let title = (completion.title.as_deref())
        .filter(|t| !t.is_empty())
        .unwrap_or(words.session);
    let mut meta: Vec<String> = Vec::new();
    if !completion.agent.is_empty() {
        meta.push(completion.agent.clone());
    }
    meta.extend(completion.folder.iter().filter(|f| !f.is_empty()).cloned());
    meta.extend(completion.host.iter().filter(|h| !h.is_empty()).cloned());
    let tag = session_tag(&completion.session);
    if !tag.is_empty() {
        meta.push(format!("#{tag}"));
    }
    let mut segments = vec![
        text(format!("{icon} ")),
        styled(title, true, true),
        text(format!(" ({status})")),
    ];
    if !meta.is_empty() {
        segments.push(text("\n"));
        segments.push(styled(meta.join(" · "), false, true));
    }
    let marker = format!("\n... {}", words.truncated);
    build(segments, NOTIFICATION_MAX, &marker, false)
}
