//! The owner's own check of what automation would allow, as the original's
//! `permission-review-command.js`: a program that gets the request and says with its exit code
//! whether the allow may go on. It can only turn an automatic allow back into a question. There
//! is no control for it; it is set in the settings file, as in the original.

use serde_json::{Value, json};

const MAX_PARTS: usize = 32;
const MAX_PART: usize = 4096;
const MAX_COMMAND: usize = 16 * 1024;
const MAX_PAYLOAD: usize = 1024 * 1024;
const MAX_NOTE: usize = 160;
const DEFAULT_MS: u64 = 5000;
/// How many may run at once; one more holds its request.
pub const MAX_RUNNING: usize = 4;
/// How much of what it prints is read.
pub const MAX_OUTPUT: usize = 64 * 1024;

/// The program and its arguments, run without a shell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub parts: Vec<String>,
    pub timeout_ms: u64,
}

impl Command {
    /// From `permissionReviewCommand` and `permissionReviewTimeoutMs`. `None` when there is none,
    /// or it is not a list of short texts.
    pub fn from_settings(command: &Value, timeout: &Value) -> Option<Self> {
        let parts: Option<Vec<String>> = (command.as_array()?.iter())
            .map(|part| part.as_str().map(str::to_owned))
            .collect();
        let parts = parts.filter(|parts| (1..=MAX_PARTS).contains(&parts.len()))?;
        // The original counts UTF-16 units.
        let length = |part: &String| part.encode_utf16().count();
        let fine = |part: &String| (1..=MAX_PART).contains(&length(part)) && !part.contains('\0');
        if !parts.iter().all(fine) || parts.iter().map(length).sum::<usize>() > MAX_COMMAND {
            return None;
        }
        let whole = timeout.as_f64().filter(|ms| ms.fract() == 0.0);
        let timeout_ms = whole
            .filter(|ms| (250.0..=60_000.0).contains(ms))
            .map_or(DEFAULT_MS, |ms| ms as u64);
        Some(Self { parts, timeout_ms })
    }
}

/// What the program reads: one JSON object. `None` when it is too large.
pub fn payload(tool: &str, input: &Value, agent: &str, session: &str, cwd: &str) -> Option<String> {
    let text = json!({
        "tool": tool,
        "toolInput": input,
        "agent": agent,
        "sessionId": session,
        "cwd": cwd,
    })
    .to_string();
    (text.len() <= MAX_PAYLOAD).then_some(text)
}

/// How the program ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Exit(i32),
    /// It could not start, took too long, was killed, or too many were running.
    Failed,
}

/// What came of it. Only one that ended with 0 does not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub holds: bool,
    /// The last line it printed, for the bubble.
    pub note: Option<String>,
    /// It ended with 2: worth a closer look.
    pub warning: bool,
}

impl Verdict {
    pub fn new(ended: Ended, output: &str) -> Self {
        Self {
            holds: ended != Ended::Exit(0),
            note: match ended {
                Ended::Exit(_) => note(output),
                Ended::Failed => None,
            },
            warning: ended == Ended::Exit(2),
        }
    }
}

/// The last line with something in it, on one line and short.
fn note(output: &str) -> Option<String> {
    output.lines().rev().find_map(|line| {
        let clean: String = line
            .chars()
            .map(|c| if c.is_control() && c != '\t' { ' ' } else { c })
            .collect();
        let clean = clean.trim();
        (!clean.is_empty()).then(|| clean.chars().take(MAX_NOTE).collect())
    })
}
