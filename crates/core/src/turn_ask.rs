// Adapted from src/claude-turn-ask.js and src/claude-turn-ask-reminder.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! The question Claude Desktop leaves in its box at the end of a turn. It can only be answered
//! there, so it is only told, and told again if it waits for long.

use crate::Event;
use std::collections::BTreeMap;

/// Claude Desktop's own tool that fills the box.
pub const WRAP_UP: &str = "mcp__ccd_turn__wrap_up";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnAsk {
    pub ask: String,
    /// The labels of the box's buttons.
    pub actions: Vec<String>,
}

impl TurnAsk {
    const MAX_ASK: usize = 300;
    const MAX_ACTIONS: usize = 4;
    const MAX_ACTION: usize = 60;

    /// `None` without a question. Long texts are cut.
    pub fn new(ask: &str, actions: impl IntoIterator<Item = String>) -> Option<Self> {
        let ask = cut(ask, Self::MAX_ASK);
        let actions = actions.into_iter().take(Self::MAX_ACTIONS);
        let actions = actions.map(|label| cut(&label, Self::MAX_ACTION));
        (!ask.is_empty()).then(|| Self {
            ask,
            actions: actions.filter(|label| !label.is_empty()).collect(),
        })
    }
}

fn cut(text: &str, most: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= most {
        return text.into();
    }
    text.chars().take(most - 1).chain(['…']).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Show,
    /// Claude moved on: the question is gone there too.
    Clear,
    Ignore,
}

/// What an event of Claude Code does to the question of its session.
pub fn step(event: &Event, asks: bool) -> Step {
    if event.agent != "claude-code" || event.subagent.is_some() {
        return Step::Ignore;
    }
    match event.name.as_str() {
        "PreToolUse" if event.tool.as_deref() == Some(WRAP_UP) && asks => Step::Show,
        "PreToolUse" | "UserPromptSubmit" | "SessionEnd" => Step::Clear,
        // The hook's name for Claude handing work to a helper.
        "SubagentStart" if event.synthetic_subagent => Step::Clear,
        _ => Step::Ignore,
    }
}

/// The questions that wait, each told again once when its time comes. Closing its card does not
/// stop that; only the session moving on does.
#[derive(Debug, Default)]
pub struct Reminders(BTreeMap<String, (u64, TurnAsk)>);

impl Reminders {
    pub fn track(&mut self, session: &str, asked: TurnAsk, at_ms: u64) {
        self.0.insert(session.into(), (at_ms, asked));
    }

    pub fn resolve(&mut self, session: &str) {
        self.0.remove(session);
    }

    /// Those whose time came, which are forgotten.
    pub fn due(&mut self, now_ms: u64) -> Vec<(String, TurnAsk)> {
        let due: Vec<String> = (self.0.iter())
            .filter(|(_, (at, _))| *at <= now_ms)
            .map(|(session, _)| session.clone())
            .collect();
        let taken = due.into_iter().filter_map(|session| {
            let (_, asked) = self.0.remove(&session)?;
            Some((session, asked))
        });
        taken.collect()
    }

    pub fn next_wake(&self) -> Option<u64> {
        self.0.values().map(|(at, _)| *at).min()
    }
}
