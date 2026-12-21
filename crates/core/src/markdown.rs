//! The bit of Markdown a plan uses, read into blocks a bubble can style: headings, paragraphs,
//! list items, quotes, code blocks and rules, with bold, italic and code inside them.
//!
//! It never loses text: what it does not understand stays as written.

/// A run of text in one style.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// `level` from 1 to 6.
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    /// `marker` is "•" for a bullet, or the number as written, such as "1.".
    Item {
        marker: String,
        depth: usize,
        spans: Vec<Span>,
    },
    Quote(Vec<Span>),
    /// Shown as written, in a fixed-width font. Tables are kept this way too.
    Code(String),
    Rule,
}

/// Blocks before their inline styles are read.
enum Raw {
    Heading(u8, String),
    Paragraph(String),
    Item(String, usize, String),
    Quote(String),
    Code(Vec<String>),
    Rule,
}

pub fn parse(text: &str) -> Vec<Block> {
    let mut raw: Vec<Raw> = Vec::new();
    // While inside a fence: its indent.
    let mut fence: Option<usize> = None;
    // Whether the last block can take the next line.
    let mut open = false;
    for line in text.lines() {
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start().len();
        if let Some(fence_indent) = fence {
            if trimmed.starts_with("```") {
                fence = None;
                open = false;
            } else if let Some(Raw::Code(lines)) = raw.last_mut() {
                let cut = indent.min(fence_indent);
                lines.push(line[cut..].trim_end().to_string());
            }
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some(indent);
            raw.push(Raw::Code(Vec::new()));
            open = false;
            continue;
        }
        if trimmed.is_empty() {
            open = false;
            continue;
        }
        if trimmed.starts_with('|') {
            match raw.last_mut() {
                Some(Raw::Code(lines)) if open => lines.push(trimmed.to_string()),
                _ => raw.push(Raw::Code(vec![trimmed.to_string()])),
            }
            open = true;
            continue;
        }
        if let Some((level, rest)) = heading(trimmed) {
            raw.push(Raw::Heading(level, rest.to_string()));
            open = false;
            continue;
        }
        if is_rule(trimmed) {
            raw.push(Raw::Rule);
            open = false;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            let rest = rest.trim();
            match raw.last_mut() {
                Some(Raw::Quote(text)) if open => join(text, rest),
                _ => raw.push(Raw::Quote(rest.to_string())),
            }
            open = true;
            continue;
        }
        if let Some((marker, rest)) = item(trimmed) {
            raw.push(Raw::Item(marker, (indent / 2).min(4), rest.to_string()));
            open = true;
            continue;
        }
        match raw.last_mut() {
            Some(Raw::Paragraph(text) | Raw::Item(_, _, text)) if open => join(text, trimmed),
            _ => raw.push(Raw::Paragraph(trimmed.to_string())),
        }
        open = true;
    }
    raw.into_iter()
        .map(|block| match block {
            Raw::Heading(level, text) => Block::Heading {
                level,
                spans: spans(&text),
            },
            Raw::Paragraph(text) => Block::Paragraph(spans(&text)),
            Raw::Item(marker, depth, text) => Block::Item {
                marker,
                depth,
                spans: spans(&text),
            },
            Raw::Quote(text) => Block::Quote(spans(&text)),
            Raw::Code(lines) => Block::Code(lines.join("\n")),
            Raw::Rule => Block::Rule,
        })
        .collect()
}

fn join(text: &mut String, line: &str) {
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(line);
}

fn heading(line: &str) -> Option<(u8, &str)> {
    let level = line.chars().take_while(|c| *c == '#').count();
    let rest = &line[level..];
    let ok = (1..=6).contains(&level) && (rest.is_empty() || rest.starts_with(' '));
    ok.then(|| (level as u8, rest.trim()))
}

fn is_rule(line: &str) -> bool {
    let marks: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3
        && ['-', '*', '_']
            .iter()
            .any(|mark| marks.chars().all(|c| c == *mark))
}

fn item(line: &str) -> Option<(String, &str)> {
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(bullet) {
            return Some(("•".into(), rest.trim()));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 || digits > 3 {
        return None;
    }
    let after = &line[digits..];
    for end in [". ", ") "] {
        if let Some(rest) = after.strip_prefix(end) {
            return Some((line[..=digits].to_string(), rest.trim()));
        }
    }
    None
}

/// Bold, italic, code and links, read as plans write them. Underscores make bold only when
/// doubled, so `snake_case` stays as it is.
fn spans(text: &str) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<Span> = Vec::new();
    let mut push = |text: String, bold: bool, italic: bool, code: bool| {
        if text.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut()
            && (last.bold, last.italic, last.code) == (bold, italic, code)
        {
            last.text.push_str(&text);
            return;
        }
        out.push(Span {
            text,
            bold,
            italic,
            code,
        });
    };
    let find = |from: usize, close: &[char]| -> Option<usize> {
        (from..chars.len()).find(|&at| chars[at..].starts_with(close))
    };
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        if c == '\\' && next.is_some_and(|n| n.is_ascii_punctuation()) {
            push(next.unwrap_or_default().to_string(), false, false, false);
            at += 2;
            continue;
        }
        if c == '`'
            && let Some(end) = find(at + 1, &['`'])
        {
            push(chars[at + 1..end].iter().collect(), false, false, true);
            at = end + 1;
            continue;
        }
        if (c == '*' || c == '_') && next == Some(c) {
            let close = [c, c];
            if let Some(end) = find(at + 2, &close).filter(|end| *end > at + 2) {
                push(chars[at + 2..end].iter().collect(), true, false, false);
                at = end + 2;
            } else {
                push(close.iter().collect(), false, false, false);
                at += 2;
            }
            continue;
        }
        if c == '*' && next.is_some_and(|n| !n.is_whitespace()) {
            let end = (at + 2..chars.len())
                .find(|&end| chars[end] == '*' && !chars[end - 1].is_whitespace());
            if let Some(end) = end {
                push(chars[at + 1..end].iter().collect(), false, true, false);
                at = end + 1;
                continue;
            }
        }
        if c == '['
            && let Some(middle) = find(at + 1, &[']', '('])
            && let Some(end) = find(middle + 2, &[')'])
        {
            push(chars[at + 1..middle].iter().collect(), false, false, false);
            at = end + 1;
            continue;
        }
        push(c.to_string(), false, false, false);
        at += 1;
    }
    out
}
