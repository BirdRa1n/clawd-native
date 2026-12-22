//! Text on its way out of the machine: the original's `redactSecrets` (`secret-redact.js`), its
//! `compactRemoteApprovalText` (`permission.js`) and `stripInvisible` (`feishu-approval-client.js`).
//!
//! Redaction is a best-effort safety net for shapes that are almost always secrets, not a
//! scanner. JavaScript's word boundary and `\d` are ASCII; the patterns say so explicitly.

use regex::Regex;
use std::sync::LazyLock;

/// `\b` as JavaScript reads it.
const B: &str = r"(?-u:\b)";

struct Rule {
    pattern: Regex,
    with: &'static str,
}

fn rule(pattern: &str, with: &'static str) -> Rule {
    Rule {
        pattern: Regex::new(&pattern.replace(r"\b", B)).expect("pattern"),
        with,
    }
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    let value = r#"(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|[^\s"',;}{]+)"#;
    vec![
        rule(
            r"\b[0-9]+:[A-Za-z0-9_-]{20,}\b",
            "<redacted:telegram-token>",
        ),
        rule(
            r"(?i)\b(?:proxy-)?authorization\b\s*[:=]\s*[^\r\n]*",
            "authorization=<redacted>",
        ),
        rule(
            r#"(?i)\bhttps?://hooks\.slack\.com(?::[0-9]{1,5})?/[^\s<>"']+"#,
            "<redacted:slack-webhook>",
        ),
        rule(
            r"\bsk-(?:proj-|ant-)?[A-Za-z0-9_-]{12,}\b",
            "<redacted:token>",
        ),
        rule(r"\bxox[abprs]-[A-Za-z0-9-]{10,}\b", "<redacted:token>"),
        rule(
            r"\b(?:github_pat_[A-Za-z0-9_]{20,}|gh[pousr]_[A-Za-z0-9]{20,})\b",
            "<redacted:token>",
        ),
        rule(r"\bglpat-[A-Za-z0-9_-]{16,}\b", "<redacted:token>"),
        rule(r"\bAIza[A-Za-z0-9_-]{20,}\b", "<redacted:token>"),
        rule(r"\bAKIA[A-Z0-9]{12,}\b", "<redacted:token>"),
        rule(
            &format!(
                r#"(?i)\b(api[_-]?key|access[_-]?key|secret[_-]?access[_-]?key|secret[_-]?key|access[_-]?token|refresh[_-]?token|auth[_-]?token|api[_-]?token|private[_-]?key|client[_-]?secret|password|passwd|secret|token|cookie)"?\s*[:=]\s*{value}"#
            ),
            "${1}=<redacted>",
        ),
        rule(
            &format!(
                r#"\b([A-Z][A-Z0-9]*(?:_[A-Z0-9]+)*_(?:API_KEY|ACCESS_KEY|SECRET_ACCESS_KEY|SECRET_KEY|ACCESS_TOKEN|REFRESH_TOKEN|AUTH_TOKEN|API_TOKEN|TOKEN|SECRET|PASSWORD|PASSWD|PRIVATE_KEY|CLIENT_SECRET|COOKIE|CREDENTIALS?))"?\s*[:=]\s*{value}"#
            ),
            "${1}=<redacted>",
        ),
        rule(
            r"\b(?:telegram:)?-?[0-9]{7,}(?::[0-9]+){0,2}\b",
            "<redacted:id>",
        ),
    ]
});

/// The original's `redactSecrets`.
pub fn redact(text: &str) -> String {
    let mut text = text.to_owned();
    for rule in RULES.iter() {
        if let std::borrow::Cow::Owned(changed) = rule.pattern.replace_all(&text, rule.with) {
            text = changed;
        }
    }
    text
}

static CONTROLS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x00-\x1f\x7f]+").unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

/// The original's `compactRemoteApprovalText`: one line, redacted, at most `max` UTF-16 units
/// with an ellipsis.
pub fn compact(text: &str, max: usize) -> String {
    let text = CONTROLS.replace_all(text, " ");
    let text = SPACES.replace_all(&text, " ");
    cut(&redact(text.trim()), max)
}

/// At most `max` UTF-16 units, the last of them an ellipsis when cut, as JavaScript's
/// `slice(0, max - 1) + "…"`.
pub fn cut(text: &str, max: usize) -> String {
    if utf16_len(text) <= max {
        return text.to_owned();
    }
    let keep = max.saturating_sub(1);
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        used += ch.len_utf16();
        if used > keep {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Line breaks become spaces and bidi or zero-width controls go, so a value cannot forge a line
/// of its own or reorder what is shown.
pub fn strip_invisible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let cp = ch as u32;
        if matches!(cp, 0x0a | 0x0d | 0x0b | 0x0c | 0x85 | 0x2028 | 0x2029) {
            out.push(' ');
        } else if !(cp == 0x180e
            || cp == 0x061c
            || (0x200b..=0x200f).contains(&cp)
            || (0x202a..=0x202e).contains(&cp)
            || (0x2060..=0x206f).contains(&cp)
            || cp == 0xfeff)
        {
            out.push(ch);
        }
    }
    out
}
