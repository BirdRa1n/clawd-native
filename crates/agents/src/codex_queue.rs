// Adapted from src/codex-queue-delivery.js and codex-thread-id.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Hands a message to a conversation of Codex with Codex's own command, `codex queue`.

use crate::program::{program_in, run, search_folders};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The programs whose conversations are in the store that `codex queue` writes to.
const KNOWN: [&str; 4] = [
    "codex desktop",
    "codex_work_desktop",
    "codex-tui",
    "codex_cli_rs",
];
const WAIT: Duration = Duration::from_secs(8);
const MAX_FIRST_LINE: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Queued,
    /// It did not reach Codex: safe to hand over another way.
    NotSent,
    /// It may have. Never send it again.
    Unknown,
}

fn is_thread(id: &str) -> bool {
    let parts: Vec<usize> = id.split('-').map(str::len).collect();
    parts == [8, 4, 4, 4, 12] && id.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
}

/// The conversation's log, which names the thread.
fn log_of(sessions: &Path, thread: &str) -> Option<PathBuf> {
    let end = format!("-{thread}.jsonl");
    let sorted = |folder: &Path| {
        let items = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut paths: Vec<PathBuf> = items.map(|item| item.path()).collect();
        paths.sort_unstable();
        paths.into_iter().rev()
    };
    let days = (sorted(sessions).flat_map(|year| sorted(&year))).flat_map(|month| sorted(&month));
    days.flat_map(|day| sorted(&day)).find(|path| {
        let name = path.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name.starts_with("rollout-") && name.ends_with(&end))
    })
}

/// Only a conversation that a person started in a program we know.
fn takes_messages(log: &Path) -> bool {
    let first = || -> Option<Value> {
        let mut line = String::new();
        let file = File::open(log).ok()?;
        BufReader::new(file.take(MAX_FIRST_LINE))
            .read_line(&mut line)
            .ok()?;
        serde_json::from_str(&line).ok()
    };
    first().is_some_and(|first| {
        let originator = first["payload"]["originator"].as_str().unwrap_or_default();
        let originator = originator.trim().to_lowercase();
        first["type"] == "session_meta" && KNOWN.contains(&originator.as_str())
    })
}

/// `session` as its hook names it. Waits for Codex.
pub fn send(home: &Path, session: &str, text: &str) -> Outcome {
    let set = std::env::var_os("CODEX_CLI_PATH").map(PathBuf::from);
    let found = search_folders(home);
    let found = found
        .iter()
        .filter_map(|folder| program_in(folder, "codex"));
    let programs: Vec<PathBuf> = set.into_iter().chain(found).collect();
    send_through(&programs, home, session, text)
}

/// Through the first of these programs that is there and has a queue.
pub fn send_through(programs: &[PathBuf], home: &Path, session: &str, text: &str) -> Outcome {
    let thread = session.strip_prefix("codex:").unwrap_or(session);
    let thread = thread.to_lowercase();
    let codex = crate::codex::home(home);
    if !is_thread(&thread)
        || !log_of(&codex.join("sessions"), &thread).is_some_and(|log| takes_messages(&log))
    {
        return Outcome::NotSent;
    }
    let folders = search_folders(home);
    for program in programs.iter().filter(|path| path.is_file()) {
        match send_with(program, &codex, &folders, &thread, text) {
            Some(outcome) => return outcome,
            None => continue,
        }
    }
    Outcome::NotSent
}

/// `None` when this program has no queue: another one may.
fn send_with(
    program: &Path,
    codex: &Path,
    folders: &[PathBuf],
    thread: &str,
    text: &str,
) -> Option<Outcome> {
    let mut command = Command::new(program);
    command
        .arg("queue")
        .arg(format!("--thread={thread}"))
        .arg(format!("--message={text}"))
        .env("CODEX_HOME", codex)
        .env_remove("CODEX_SQLITE_HOME");
    // An npm install is a script that looks for Node.js.
    if let Ok(path) = std::env::join_paths(folders) {
        command.env("PATH", path);
    }
    let output = match run(&mut command, WAIT) {
        Ok(output) => output,
        Err(error) if error.kind() == ErrorKind::TimedOut => return Some(Outcome::Unknown),
        Err(_) => return None,
    };
    if output.status.success() {
        return Some(Outcome::Queued);
    }
    if output.status.code().is_none() {
        return Some(Outcome::Unknown);
    }
    let said = [output.stderr, output.stdout].concat();
    let said = String::from_utf8_lossy(&said).to_lowercase();
    let no_queue = [
        "unexpected argument",
        "unrecognized",
        "unknown",
        "invalid subcommand",
    ];
    if no_queue.iter().any(|words| said.contains(words)) {
        return None;
    }
    Some(Outcome::NotSent)
}
