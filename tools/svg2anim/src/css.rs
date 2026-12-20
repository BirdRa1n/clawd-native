//! The small part of CSS that animated SVGs use.

use std::collections::HashMap;

pub type Declarations = Vec<(String, String)>;

#[derive(Default)]
pub struct Stylesheet {
    rules: Vec<Rule>,
    /// Keyframe position (0 to 1) and its declarations, sorted by position.
    pub keyframes: HashMap<String, Vec<(f64, Declarations)>>,
}

struct Rule {
    selector: Vec<Compound>,
    specificity: (usize, usize, usize),
    declarations: Declarations,
    important: Declarations,
}

#[derive(Default)]
struct Compound {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    /// Must match the direct parent of the next compound instead of any ancestor.
    direct: bool,
}

/// What selectors can see of an element.
pub struct Subject<'a> {
    pub tag: &'a str,
    pub id: Option<&'a str>,
    pub class: &'a str,
}

impl Compound {
    fn matches(&self, subject: &Subject) -> bool {
        self.tag.as_deref().is_none_or(|tag| tag == subject.tag)
            && self.id.as_deref().is_none_or(|id| subject.id == Some(id))
            && self
                .classes
                .iter()
                .all(|class| subject.class.split_whitespace().any(|own| own == class))
    }
}

impl Stylesheet {
    pub fn parse(source: &str, warnings: &mut Vec<String>) -> Self {
        let mut sheet = Stylesheet::default();
        sheet.add(&strip_comments(source), warnings);
        sheet
    }

    fn add(&mut self, text: &str, warnings: &mut Vec<String>) {
        for (prelude, body) in blocks(text) {
            let media = prelude
                .strip_prefix("@media")
                .map(|query| query.split_whitespace().collect::<String>());
            if let Some(name) = prelude.strip_prefix("@keyframes") {
                self.keyframes
                    .insert(name.trim().to_string(), keyframes(body));
            } else if media.as_deref() == Some("(prefers-reduced-motion:no-preference)") {
                self.add(body, warnings);
            } else if media.as_deref() == Some("(prefers-reduced-motion:reduce)") {
                // Reduced motion is the player's job: it stops the clip.
            } else if prelude.starts_with('@') {
                warnings.push(format!("unsupported CSS rule `{prelude}`"));
            } else {
                self.add_rule(prelude, body, warnings);
            }
        }
    }

    fn add_rule(&mut self, prelude: &str, body: &str, warnings: &mut Vec<String>) {
        for selector in prelude.split(',') {
            let Some(selector) = parse_selector(selector) else {
                warnings.push(format!("unsupported selector `{}`", selector.trim()));
                continue;
            };
            let specificity = selector.iter().fold((0, 0, 0), |sum, part| {
                (
                    sum.0 + part.id.iter().count(),
                    sum.1 + part.classes.len(),
                    sum.2 + part.tag.iter().count(),
                )
            });
            let (declarations, important) = declarations(body);
            self.rules.push(Rule {
                selector,
                specificity,
                declarations,
                important,
            });
        }
    }

    /// Declarations for the last element of `path`, weakest first. `own` is its `style`.
    pub fn declarations_for(&self, path: &[Subject], own: &str) -> Declarations {
        let mut matching: Vec<&Rule> = self
            .rules
            .iter()
            .filter(|rule| selector_matches(&rule.selector, path))
            .collect();
        matching.sort_by_key(|rule| rule.specificity);
        let (own, own_important) = declarations(own);
        let normal = matching.iter().flat_map(|rule| &rule.declarations);
        let important = matching.iter().flat_map(|rule| &rule.important);
        normal
            .chain(&own)
            .chain(important)
            .chain(&own_important)
            .cloned()
            .collect()
    }
}

fn selector_matches(selector: &[Compound], path: &[Subject]) -> bool {
    let (Some((last, rest)), Some((subject, ancestors))) =
        (selector.split_last(), path.split_last())
    else {
        return selector.is_empty();
    };
    if !last.matches(subject) {
        return false;
    }
    match rest.last() {
        None => true,
        Some(next) if next.direct => selector_matches(rest, ancestors),
        Some(_) => (0..=ancestors.len()).any(|end| selector_matches(rest, &ancestors[..end])),
    }
}

fn parse_selector(text: &str) -> Option<Vec<Compound>> {
    let mut parts: Vec<Compound> = Vec::new();
    for word in text.replace('>', " > ").split_whitespace() {
        if word == ">" {
            parts.last_mut()?.direct = true;
            continue;
        }
        let mut part = Compound::default();
        let starts: Vec<usize> = word
            .char_indices()
            .filter(|(i, c)| *i == 0 || matches!(c, '.' | '#'))
            .map(|(i, _)| i)
            .collect();
        for (n, start) in starts.iter().enumerate() {
            let token = &word[*start..starts.get(n + 1).copied().unwrap_or(word.len())];
            let name = token.trim_start_matches(['.', '#']);
            let plain = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
            if token == "*" {
                continue;
            }
            if name.is_empty() || !name.chars().all(plain) {
                return None;
            }
            match token.as_bytes()[0] {
                b'.' => part.classes.push(name.to_string()),
                b'#' => part.id = Some(name.to_string()),
                _ => part.tag = Some(name.to_string()),
            }
        }
        parts.push(part);
    }
    (!parts.is_empty()).then_some(parts)
}

fn keyframes(body: &str) -> Vec<(f64, Declarations)> {
    let mut keys: Vec<(f64, Declarations)> = Vec::new();
    for (positions, body) in blocks(body) {
        for position in positions.split(',') {
            let at = match position.trim() {
                "from" => Some(0.0),
                "to" => Some(1.0),
                other => other
                    .strip_suffix('%')
                    .and_then(|n| n.trim().parse::<f64>().ok())
                    .map(|n| n / 100.0),
            };
            let Some(at) = at.filter(|at| (0.0..=1.0).contains(at)) else {
                continue;
            };
            match keys.iter_mut().find(|(own, _)| *own == at) {
                Some((_, own)) => own.extend(declarations(body).0),
                None => keys.push((at, declarations(body).0)),
            }
        }
    }
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    keys
}

/// The normal declarations and the `!important` ones. Keyframes ignore the second kind.
fn declarations(body: &str) -> (Declarations, Declarations) {
    let (mut normal, mut important) = (Vec::new(), Vec::new());
    for declaration in split_top_level(body, ';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let marked = value.rsplit_once('!').filter(|(_, word)| {
            let word = word.trim();
            word.eq_ignore_ascii_case("important")
        });
        let (list, value) = match marked {
            Some((value, _)) => (&mut important, value),
            None => (&mut normal, value),
        };
        list.push((name.trim().to_ascii_lowercase(), value.trim().to_string()));
    }
    (normal, important)
}

/// Splits on `separator` outside parentheses and quotes.
pub fn split_top_level(text: &str, separator: char) -> Vec<&str> {
    let (mut depth, mut quote, mut start) = (0usize, None, 0);
    let mut parts = Vec::new();
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), _) if q == c => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, _)
                if depth == 0 && (c == separator || separator == ' ' && c.is_whitespace()) =>
            {
                parts.push(&text[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

/// `prelude { body }` pairs at the top level.
fn blocks(text: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let (mut depth, mut prelude_start, mut body_start) = (0usize, 0, 0);
    for (i, c) in text.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    body_start = i + 1;
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    let prelude = text[prelude_start..body_start - 1].trim();
                    found.push((prelude, &text[body_start..i]));
                    prelude_start = i + 1;
                }
            }
            _ => {}
        }
    }
    found
}

fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |end| &rest[start + 2 + end + 2..]);
    }
    out.push_str(rest);
    out
}
