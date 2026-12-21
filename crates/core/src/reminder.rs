//! The destructive-action reminder: should an automatic allow stop for the owner because the
//! command deletes, publishes or rewrites something? As upstream `permission-reminder.js` and the
//! irreversible-action reader in `bubble-format.js`.
//!
//! Two parts of the original are left out, and both only make this hold more often:
//! - its documented exceptions (`--dry-run`, `--force-with-lease`, disposable paths);
//! - its reading of a commit message written with a heredoc, which here is a scan error.
//!
//! The reader is a scanner, not a shell: separators outside quotes split commands, each command
//! is matched at its start, and what it cannot read is held.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

/// The tag for a command this cannot read.
pub const SCAN_ERROR: &str = "scan-error";
/// At most this many UTF-16 units of a command are read, as in the original.
pub const SCAN_MAX: usize = 4096;
const SEGMENT_MAX: usize = 50;
const COMMAND_KEYS: [&str; 5] = ["command", "CommandLine", "Command", "cmd", "script"];
const SHELL_TOOLS: [&str; 8] = [
    "bash",
    "exec",
    "execute_bash",
    "powershell",
    "run_command",
    "run_shell_command",
    "run_terminal_cmd",
    "shell",
];

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("reminder pattern")
}

/// `\b` as JavaScript reads it: ASCII words only.
const B: &str = r"(?-u:\b)";

static PATTERNS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    let p = |tag, pattern: &str| (tag, re(&pattern.replace(r"\b", B)));
    vec![
        p(
            "force-push",
            r"^git\s+push\b[^\n]*(\s--force(-with-lease)?\b|\s-f\b)",
        ),
        p("remote-delete", r"^git\s+push\b[^\n]*\s--delete\b"),
        p("branch-delete", r"^git\s+branch\b[^\n]*\s-D\b"),
        p(
            "history-rewrite",
            r"^git\s+(reset\s+--hard|filter-branch|filter-repo)\b",
        ),
        p("file-delete", r"^rm\s+-[a-zA-Z]*[rf]"),
        p("git-clean", r"^git\s+clean\b[^\n]*\s-[a-zA-Z]*f"),
        p(
            "publish",
            r"^(npm|pnpm|yarn)\s+publish\b|^twine\s+upload\b|^gem\s+push\b|^cargo\s+publish\b",
        ),
        p("repo-delete", r"^gh\s+(repo|release)\s+delete\b"),
        p(
            "go-public",
            r"^gh\s+repo\s+(create|edit)\b[^\n]*--(public\b|visibility[= ]public)",
        ),
        p(
            "infra-destroy",
            r"^terraform\s+destroy\b|^kubectl\s+delete\b",
        ),
    ]
});
static DB_CLIENTS: LazyLock<Regex> =
    LazyLock::new(|| re(&r"^(psql|mysql|mysqlsh|sqlite3|mongosh|mongo)\b".replace(r"\b", B)));
static DB_DESTROY: LazyLock<Regex> = LazyLock::new(|| {
    re(&r"(?i)\b(DROP\s+(TABLE|DATABASE|SCHEMA)|TRUNCATE\s+TABLE)\b".replace(r"\b", B))
});
static WRAPPER: LazyLock<Regex> = LazyLock::new(|| {
    re(r"^(sudo(\s+-[A-Za-z]+)*|env|nohup|time|command)\s+|^[A-Za-z_][A-Za-z0-9_]*=\S*\s+")
});
/// `sh -c '<command>'`, once for each quote (the original uses a back-reference).
static SHELL_C: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    let head = r"^(?:\S*/)?(?:ba|da|a|k|z)?sh(?:\s+-[A-Za-z]+)*\s+-[A-Za-z]*c[A-Za-z]*\s+";
    [
        re(&format!(r"{head}'((?s:.)*?)'(?:\s|$)")),
        re(&format!(r#"{head}"((?s:.)*?)"(?:\s|$)"#)),
    ]
});

/// The reminder's verdict on one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hold {
    pub tag: &'static str,
}

/// `Some` when the request must wait for the owner even under automation.
pub fn evaluate(tool: &str, input: &Value) -> Option<Hold> {
    let tool = tool.trim().to_lowercase();
    if !SHELL_TOOLS.contains(&tool.as_str()) {
        let deletes = matches!(tool.as_str(), "delete_file" | "deletefile" | "remove_file");
        return deletes.then_some(Hold { tag: "file-delete" });
    }
    let error = Some(Hold { tag: SCAN_ERROR });
    let Ok(command) = command_text(input) else {
        return error;
    };
    let (text, mut truncated) = command?;
    let Ok(scan) = segments(&text, 0) else {
        return error;
    };
    truncated |= scan.truncated;
    for segment in &scan.segments {
        if let Some((tag, _)) = PATTERNS
            .iter()
            .find(|(_, pattern)| pattern.is_match(segment))
        {
            return Some(Hold { tag });
        }
        if DB_CLIENTS.is_match(segment) && DB_DESTROY.is_match(segment) {
            return Some(Hold { tag: "db-destroy" });
        }
    }
    (scan.incomplete && !truncated).then_some(Hold { tag: SCAN_ERROR })
}

/// The first command field that has text, cut to [`SCAN_MAX`]; `Err` for one that cannot be read.
fn command_text(input: &Value) -> Result<Option<(Vec<u16>, bool)>, ()> {
    let Some(input) = input.as_object() else {
        return Ok(None);
    };
    for key in COMMAND_KEYS {
        let Some(value) = input.get(key) else {
            continue;
        };
        let (text, truncated) = match value {
            Value::String(text) => {
                let units: Vec<u16> = text.encode_utf16().collect();
                let truncated = units.len() > SCAN_MAX;
                (
                    units.into_iter().take(SCAN_MAX).collect::<Vec<u16>>(),
                    truncated,
                )
            }
            Value::Array(parts) => join_argv(parts)?,
            _ => return Err(()),
        };
        if String::from_utf16_lossy(&text).trim().is_empty() {
            continue;
        }
        return Ok(Some((text, truncated)));
    }
    Ok(None)
}

/// As upstream `joinArgvBoundedResult`.
fn join_argv(parts: &[Value]) -> Result<(Vec<u16>, bool), ()> {
    let mut out: Vec<u16> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            if out.len() >= SCAN_MAX {
                out.truncate(SCAN_MAX);
                return Ok((out, true));
            }
            out.push(u16::from(b' '));
            if out.len() >= SCAN_MAX {
                let empty_tail = i == parts.len() - 1 && part.as_str() == Some("");
                out.truncate(SCAN_MAX);
                return Ok((out, !empty_tail));
            }
        }
        let room = SCAN_MAX - out.len();
        let units: Vec<u16> = part.as_str().ok_or(())?.encode_utf16().collect();
        if units.len() > room {
            out.extend_from_slice(&units[..room]);
            return Ok((out, true));
        }
        out.extend_from_slice(&units);
        if out.len() >= SCAN_MAX && i < parts.len() - 1 {
            out.truncate(SCAN_MAX);
            return Ok((out, true));
        }
    }
    Ok((out, false))
}

struct Scan {
    segments: Vec<String>,
    incomplete: bool,
    truncated: bool,
}

/// Unreadable syntax inside a command substitution.
struct Incomplete;

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

fn at(cmd: &[u16], i: usize) -> Option<char> {
    cmd.get(i).and_then(|unit| char::from_u32(u32::from(*unit)))
}

fn is(cmd: &[u16], i: usize, c: char) -> bool {
    at(cmd, i) == Some(c)
}

fn newline_from(cmd: &[u16], i: usize) -> Option<usize> {
    cmd[i..]
        .iter()
        .position(|unit| *unit == u16::from(b'\n'))
        .map(|p| p + i)
}

/// As upstream `splitOutsideQuotes`.
fn split_outside_quotes(cmd: &[u16]) -> (Vec<Vec<u16>>, bool) {
    let mut segments = Vec::new();
    let mut current: Vec<u16> = Vec::new();
    let mut quote: Option<char> = None;
    let mut last_was_redirect = false;
    let mut at_word_start = true;
    let mut i = 0;
    while i < cmd.len() {
        let unit = cmd[i];
        let ch = at(cmd, i);
        if let Some(q) = quote {
            if q == '"' && ch == Some('\\') {
                current.push(unit);
                if let Some(next) = cmd.get(i + 1) {
                    current.push(*next);
                }
                i += 2;
                continue;
            }
            if ch == Some(q) {
                quote = None;
            }
            current.push(unit);
            i += 1;
            continue;
        }
        if ch == Some('\\') && is(cmd, i + 1, '\n') {
            i += 2;
            continue;
        }
        if ch == Some('\\') {
            current.push(unit);
            if let Some(next) = cmd.get(i + 1) {
                current.push(*next);
            }
            i += 2;
            last_was_redirect = false;
            at_word_start = false;
            continue;
        }
        if ch == Some('"') || ch == Some('\'') {
            quote = ch;
            current.push(unit);
            last_was_redirect = false;
            at_word_start = false;
            i += 1;
            continue;
        }
        if ch == Some('#') && at_word_start {
            match newline_from(cmd, i) {
                None => break,
                Some(nl) => {
                    i = nl;
                    last_was_redirect = false;
                    continue;
                }
            }
        }
        let amp = ch == Some('&') && !is(cmd, i + 1, '>') && !last_was_redirect;
        let pipe = ch == Some('|') && !last_was_redirect;
        if ch == Some('\n') || ch == Some(';') || pipe || amp {
            if ch == Some('&') && is(cmd, i + 1, '&') {
                i += 1;
            }
            if ch == Some('|') && is(cmd, i + 1, '|') {
                i += 1;
            }
            segments.push(std::mem::take(&mut current));
            at_word_start = true;
            if segments.len() >= SEGMENT_MAX {
                return (segments, true);
            }
            i += 1;
            continue;
        }
        current.push(unit);
        last_was_redirect = ch == Some('>') || ch == Some('<');
        at_word_start = matches!(ch, Some(' ' | '\t' | '\n'));
        i += 1;
    }
    segments.push(current);
    (segments, false)
}

fn backtick_end(cmd: &[u16], start: usize) -> Result<usize, Incomplete> {
    let mut i = start + 1;
    while i < cmd.len() {
        if is(cmd, i, '\\') {
            if i + 1 >= cmd.len() {
                break;
            }
            i += 2;
            continue;
        }
        if is(cmd, i, '`') {
            return Ok(i);
        }
        i += 1;
    }
    Err(Incomplete)
}

/// True for the backslash-escapes that count inside double quotes.
fn escapable(cmd: &[u16], i: usize) -> bool {
    matches!(at(cmd, i), Some('$' | '`' | '"' | '\\' | '\n'))
}

fn opens_substitution(cmd: &[u16], i: usize) -> bool {
    is(cmd, i, '$') && is(cmd, i + 1, '(') && !is(cmd, i + 2, '(')
}

/// As upstream `dollarSubstitutionEnd`: `i` is on `$(`.
fn dollar_end(cmd: &[u16], start: usize) -> Result<usize, Incomplete> {
    let mut depth = 1;
    let mut quote: Option<char> = None;
    let mut at_word_start = true;
    let mut last_was_redirect = false;
    let mut i = start + 2;
    while i < cmd.len() {
        let ch = at(cmd, i);
        if quote == Some('\'') {
            if ch == Some('\'') {
                quote = None;
            }
            i += 1;
            continue;
        }
        if quote == Some('"') {
            if ch == Some('\\') && i + 1 < cmd.len() && escapable(cmd, i + 1) {
                i += 2;
                continue;
            }
            if ch == Some('"') {
                quote = None;
            } else if opens_substitution(cmd, i) {
                i = dollar_end(cmd, i)?;
            } else if ch == Some('`') {
                i = backtick_end(cmd, i)?;
            }
            i += 1;
            continue;
        }
        if ch == Some('\\') && is(cmd, i + 1, '\n') {
            i += 2;
            continue;
        }
        if ch == Some('\\') {
            if i + 1 >= cmd.len() {
                break;
            }
            i += 2;
            at_word_start = false;
            last_was_redirect = false;
            continue;
        }
        if ch == Some('\'') || ch == Some('"') {
            quote = ch;
            at_word_start = false;
            last_was_redirect = false;
            i += 1;
            continue;
        }
        if ch == Some('#') && at_word_start {
            match newline_from(cmd, i) {
                None => break,
                Some(nl) => {
                    i = nl;
                    at_word_start = true;
                    last_was_redirect = false;
                    continue;
                }
            }
        }
        if ch == Some('`') {
            i = backtick_end(cmd, i)? + 1;
            at_word_start = false;
            last_was_redirect = false;
            continue;
        }
        if ch == Some('(') {
            depth += 1;
            at_word_start = true;
            last_was_redirect = false;
            i += 1;
            continue;
        }
        if ch == Some(')') {
            depth -= 1;
            if depth == 0 {
                return Ok(i);
            }
            at_word_start = true;
            last_was_redirect = false;
            i += 1;
            continue;
        }
        let amp = ch == Some('&') && !is(cmd, i + 1, '>') && !last_was_redirect;
        let pipe = ch == Some('|') && !last_was_redirect;
        if ch == Some('\n') || ch == Some(';') || pipe || amp {
            if (ch == Some('&') && is(cmd, i + 1, '&')) || (ch == Some('|') && is(cmd, i + 1, '|'))
            {
                i += 1;
            }
            at_word_start = true;
            last_was_redirect = false;
            i += 1;
            continue;
        }
        last_was_redirect = ch == Some('>') || ch == Some('<');
        at_word_start = matches!(ch, Some(' ' | '\t' | '\n'));
        i += 1;
    }
    Err(Incomplete)
}

/// As upstream `substitutionBodies`: the commands inside `$( … )` and backticks.
fn substitution_bodies(cmd: &[u16]) -> (Vec<Vec<u16>>, bool) {
    let mut out: Vec<(Vec<u16>, usize)> = Vec::new();
    let mut quote: Option<char> = None;
    let mut quote_start = 0;
    let mut incomplete = false;
    let mut at_word_start = true;
    let mut last_was_redirect = false;
    let push = |out: &mut Vec<(Vec<u16>, usize)>, body: &[u16], start| {
        if !text(body).trim().is_empty() {
            out.push((body.to_vec(), start));
        }
    };
    let mut i = 0;
    while i < cmd.len() {
        let ch = at(cmd, i);
        if quote == Some('\'') {
            if ch == Some('\'') {
                quote = None;
            }
            i += 1;
            continue;
        }
        if quote == Some('"') {
            if ch == Some('\\') && i + 1 < cmd.len() && escapable(cmd, i + 1) {
                i += 2;
                continue;
            }
            if ch == Some('"') {
                quote = None;
            } else if opens_substitution(cmd, i) {
                let Ok(end) = dollar_end(cmd, i) else {
                    incomplete = true;
                    break;
                };
                push(&mut out, &cmd[i + 2..end], i);
                i = end;
            } else if ch == Some('`') {
                let Ok(end) = backtick_end(cmd, i) else {
                    incomplete = true;
                    break;
                };
                push(&mut out, &cmd[i + 1..end], i);
                i = end;
            }
            i += 1;
            continue;
        }
        if ch == Some('\\') && is(cmd, i + 1, '\n') {
            i += 2;
            continue;
        }
        if ch == Some('\\') {
            if i + 1 >= cmd.len() {
                break;
            }
            i += 2;
            at_word_start = false;
            last_was_redirect = false;
            continue;
        }
        if ch == Some('\'') || ch == Some('"') {
            quote = ch;
            quote_start = i;
            at_word_start = false;
            last_was_redirect = false;
            i += 1;
            continue;
        }
        if ch == Some('#') && at_word_start {
            match newline_from(cmd, i) {
                None => break,
                Some(nl) => {
                    i = nl;
                    at_word_start = true;
                    last_was_redirect = false;
                    continue;
                }
            }
        }
        let amp = ch == Some('&') && !is(cmd, i + 1, '>') && !last_was_redirect;
        let pipe = ch == Some('|') && !last_was_redirect;
        if ch == Some('\n') || ch == Some(';') || pipe || amp {
            if (ch == Some('&') && is(cmd, i + 1, '&')) || (ch == Some('|') && is(cmd, i + 1, '|'))
            {
                i += 1;
            }
            at_word_start = true;
            last_was_redirect = false;
            i += 1;
            continue;
        }
        if opens_substitution(cmd, i) || ch == Some('`') {
            let end = if ch == Some('`') {
                backtick_end(cmd, i)
            } else {
                dollar_end(cmd, i)
            };
            let Ok(end) = end else {
                incomplete = true;
                break;
            };
            let body = if ch == Some('`') {
                &cmd[i + 1..end]
            } else {
                &cmd[i + 2..end]
            };
            push(&mut out, body, i);
            i = end + 1;
            at_word_start = false;
            last_was_redirect = false;
            continue;
        }
        last_was_redirect = ch == Some('>') || ch == Some('<');
        at_word_start = matches!(ch, Some(' ' | '\t' | '\n'));
        i += 1;
    }
    let open_quote = quote.is_some();
    incomplete |= open_quote;
    let bodies = out
        .into_iter()
        .filter(|(_, start)| !open_quote || *start < quote_start)
        .map(|(body, _)| body)
        .collect();
    (bodies, incomplete)
}

/// Trim as JavaScript does (its whitespace set is close enough to Rust's for shell text).
fn js_trim(units: &[u16]) -> String {
    text(units).trim().to_string()
}

/// As upstream `segmentCommands`.
fn segments(cmd: &[u16], depth: usize) -> Result<Scan, Incomplete> {
    let mut out: Vec<String> = Vec::new();
    let mut incomplete = false;
    let (direct, mut truncated) = split_outside_quotes(cmd);
    for segment in direct {
        let mut segment = js_trim(&segment);
        let mut groups = 0;
        while groups < 5
            && ((segment.starts_with('(') && !segment.starts_with("(("))
                || (segment.starts_with('{')
                    && segment[1..].starts_with(|c: char| c.is_whitespace())))
        {
            groups += 1;
            segment = segment[1..].trim().to_string();
        }
        let mut guard = 0;
        while guard < 5 && WRAPPER.is_match(&segment) {
            guard += 1;
            segment = WRAPPER.replace(&segment, "").into_owned();
        }
        if segment.is_empty() {
            continue;
        }
        out.push(segment.clone());
        let carried = SHELL_C
            .iter()
            .find_map(|pattern| pattern.captures(&segment).map(|c| c[1].to_string()));
        if let Some(carried) = carried.filter(|c| !c.trim().is_empty())
            && depth < 3
            && out.len() < SEGMENT_MAX
        {
            let units: Vec<u16> = carried.encode_utf16().collect();
            let inner = segments(&units, depth + 1)?;
            incomplete |= inner.incomplete;
            truncated |= inner.truncated;
            for segment in inner.segments {
                if out.len() >= SEGMENT_MAX {
                    truncated = true;
                    break;
                }
                out.push(segment);
            }
        }
    }
    if depth < 3 && !truncated {
        let (bodies, open) = substitution_bodies(cmd);
        incomplete = open;
        let count = bodies.len();
        for (index, body) in bodies.into_iter().enumerate() {
            if out.len() >= SEGMENT_MAX {
                truncated = true;
                break;
            }
            let nested = segments(&body, depth + 1)?;
            incomplete |= nested.incomplete;
            truncated |= nested.truncated;
            for segment in nested.segments {
                if out.len() >= SEGMENT_MAX {
                    truncated = true;
                    break;
                }
                out.push(segment);
            }
            if out.len() >= SEGMENT_MAX && index < count - 1 {
                truncated = true;
            }
        }
    }
    Ok(Scan {
        segments: out,
        incomplete,
        truncated,
    })
}
