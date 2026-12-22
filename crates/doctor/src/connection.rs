// Adapted from src/doctor-hook-activity.js of clawd-on-desk, Copyright (C) the clawd-on-desk
// authors, AGPL-3.0-only.
//! Whether events of the tools reach the app: what came while the user made a tool do something.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// How long to listen.
pub const LISTEN: Duration = Duration::from_secs(10);
const MOST_ENTRIES: usize = 1500;
const DEPTH: usize = 4;

/// An event that came: the tool's name, and whether the pet follows that tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub agent: String,
    pub followed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub status: &'static str,
    pub is_well: bool,
    pub detail: String,
}

fn names<'a>(events: impl Iterator<Item = &'a Heard>) -> String {
    let names: BTreeSet<&str> = events.map(|event| event.agent.as_str()).collect();
    Vec::from_iter(names).join(", ")
}

/// `codex_wrote`: its log changed meanwhile. `codex_problem` as [`crate::codex_problem`].
pub fn evaluate(
    heard: &[Heard],
    codex_wrote: bool,
    codex_problem: Option<&str>,
    portuguese: bool,
) -> Outcome {
    let pick = |english, other| crate::pick(portuguese, english, other);
    let outcome = |status, detail: String| Outcome {
        status,
        is_well: status == "http-verified",
        detail,
    };
    let accepted = heard.iter().filter(|event| event.followed);
    let count = accepted.clone().count();
    if count > 0 {
        let plural = if count == 1 { "" } else { "s" };
        let from = names(accepted);
        let detail = if portuguese {
            format!("O caminho funciona ({count} evento{plural} recebido{plural}: {from}).")
        } else {
            format!("HTTP path verified ({count} accepted event{plural}: {from}).")
        };
        return outcome("http-verified", detail);
    }
    if !heard.is_empty() {
        let from = names(heard.iter());
        let words = pick(
            "HTTP works, but the events were of tools that are off",
            "O caminho funciona, mas os eventos eram de ferramentas desligadas",
        );
        let detail = format!("{words}: {from}.");
        return outcome("http-dropped", detail);
    }
    if codex_wrote && codex_problem.is_some_and(|problem| problem.starts_with("needs-review")) {
        let detail = pick(
            "Codex did something, but its hooks still need review. Run /hooks in Codex, review ours, then test again.",
            "O Codex fez algo, mas os hooks dele ainda precisam de revisão. Use /hooks no Codex, revise os nossos e teste de novo.",
        );
        return outcome("hooks-need-review", detail);
    }
    if codex_wrote {
        let detail = pick(
            "Codex did something, but no event of its hooks came. A firewall, a security program or a proxy may stop them.",
            "O Codex fez algo, mas nenhum evento dos hooks dele chegou. Um firewall, um programa de segurança ou um proxy pode estar barrando.",
        );
        return outcome("http-blocked", detail);
    }
    let detail = pick(
        "No event came during the test, and Codex wrote nothing. Ask a tool for something while the test runs.",
        "Nenhum evento chegou durante o teste, e o Codex não escreveu nada. Peça algo a uma ferramenta enquanto o teste roda.",
    );
    outcome("no-activity", detail)
}

/// Whether one of Codex's logs changed since then.
pub fn codex_wrote(home: &Path, since: SystemTime) -> bool {
    let mut folders = vec![(agents::codex::home(home).join("sessions"), 0)];
    let mut seen = 0;
    while let Some((folder, depth)) = folders.pop() {
        for item in fs::read_dir(folder).into_iter().flatten().flatten() {
            seen += 1;
            if seen > MOST_ENTRIES {
                return false;
            }
            let Ok(info) = item.metadata() else { continue };
            let name = item.file_name().to_string_lossy().into_owned();
            if info.is_dir() && depth < DEPTH {
                folders.push((item.path(), depth + 1));
            } else if name.starts_with("rollout-")
                && name.ends_with(".jsonl")
                && info.modified().is_ok_and(|at| at >= since)
            {
                return true;
            }
        }
    }
    false
}
