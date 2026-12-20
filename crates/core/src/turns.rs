//! Hooks run at the same time, so their events can arrive late or out of order. This keeps just
//! enough of each turn to tell what still belongs to it. Follows `src/claude-tool-phase.js`.

use crate::Event;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_SESSIONS: usize = 200;
const MAX_TOOLS: usize = 256;
const MAX_PROMPTS: usize = 16;

/// What an event means for the turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// Nothing special.
    Normal,
    /// A tool starts now.
    ToolStart,
    /// All tools are done and the model is thinking. `failed` if this event is also a failure.
    Thinking { failed: bool },
    /// A failure of a tool that was already done: show the error, keep the session as it is.
    LateFailure,
    /// Belongs to something that is over.
    Ignore,
}

#[derive(Default)]
struct Tool {
    started: bool,
    finished: bool,
    settled: bool,
}

#[derive(Default)]
struct Turn {
    prompt: Option<String>,
    open: bool,
    /// Something could not be matched, so batches prove nothing until the next turn.
    uncertain: bool,
    tools: BTreeMap<String, Tool>,
    /// Batches that arrived before their tools.
    early: Vec<BTreeSet<String>>,
    old_tools: VecDeque<String>,
    old_prompts: VecDeque<String>,
}

/// Sessions with the most recently used last. Outlives the sessions, to recognise late events.
#[derive(Default)]
pub(crate) struct Turns(VecDeque<(String, Turn)>);

impl Turns {
    pub fn observe(&mut self, event: &Event) -> Phase {
        let name = event.name.as_str();
        let is_batch = name == "PostToolBatch";
        let is_prompt = name == "UserPromptSubmit";
        let is_start = name == "PreToolUse"
            || (name == "SubagentStart" && event.synthetic_subagent && event.tool_use.is_some());
        let is_result = matches!(name, "PostToolUse" | "PostToolUseFailure");
        let is_end = matches!(name, "Stop" | "StopFailure" | "ApiError" | "SessionEnd");
        let unmatched = if is_batch {
            Phase::Ignore
        } else {
            Phase::Normal
        };
        if event.subagent.is_some() || !(is_batch || is_prompt || is_start || is_result || is_end) {
            return unmatched;
        }

        let known = self.0.iter().position(|(id, _)| *id == event.session);
        let entry = match known.and_then(|index| self.0.remove(index)) {
            Some(entry) => entry,
            None if is_prompt || (event.prompt.is_some() && !is_batch) => {
                (event.session.clone(), Turn::default())
            }
            None => return unmatched,
        };
        self.0.push_back(entry);
        if self.0.len() > MAX_SESSIONS {
            self.0.pop_front();
        }
        let turn = &mut self.0.back_mut().expect("just added").1;

        if name == "SessionEnd" {
            turn.close();
            return Phase::Normal;
        }
        let prompt = event.prompt.as_ref();
        if prompt.is_some_and(|prompt| turn.old_prompts.contains(prompt)) {
            return Phase::Ignore;
        }
        if is_prompt {
            // Several messages can belong to one query.
            if prompt.is_none() || turn.prompt.as_ref() != prompt {
                turn.begin(prompt);
            }
            return Phase::Normal;
        }
        let tool = event.tool_use.as_ref();
        if (is_start || is_result) && tool.is_some_and(|id| turn.old_tools.contains(id)) {
            return Phase::Ignore;
        }
        if is_batch {
            return turn.batch(prompt, &event.batch);
        }
        // A queued message can start a turn without a prompt event.
        if prompt.is_some() && turn.prompt.as_ref() != prompt {
            if turn.open {
                turn.uncertain = true;
                turn.early.clear();
                return Phase::Normal;
            }
            turn.begin(prompt);
        }
        if turn.prompt.is_none() {
            return Phase::Normal;
        }
        if is_end {
            turn.close();
            return Phase::Normal;
        }
        turn.tool(event, is_start)
    }
}

impl Turn {
    fn begin(&mut self, prompt: Option<&String>) {
        remember(&mut self.old_prompts, self.prompt.take(), MAX_PROMPTS);
        self.close();
        self.prompt = prompt.cloned();
        self.open = true;
        self.uncertain = prompt.is_none();
    }

    fn close(&mut self) {
        let early = std::mem::take(&mut self.early).into_iter().flatten();
        for id in std::mem::take(&mut self.tools).into_keys().chain(early) {
            remember(&mut self.old_tools, Some(id), MAX_TOOLS);
        }
        self.open = false;
        self.uncertain = true;
    }

    fn batch(&mut self, prompt: Option<&String>, ids: &[String]) -> Phase {
        let ids: BTreeSet<String> = ids.iter().cloned().collect();
        let matches =
            self.open && !self.uncertain && prompt.is_some() && self.prompt.as_ref() == prompt;
        let done = |id: &String| self.tools.get(id).is_some_and(|tool| tool.settled);
        if !matches
            || ids.is_empty()
            || ids.iter().any(|id| done(id) || self.old_tools.contains(id))
        {
            return Phase::Ignore;
        }
        if self.has_others(&ids) {
            return Phase::Ignore;
        }
        if ids.iter().any(|id| !self.tools.contains_key(id)) {
            if self.early.iter().map(BTreeSet::len).sum::<usize>() + ids.len() > MAX_TOOLS {
                self.uncertain = true;
                self.early.clear();
            } else if !self.early.contains(&ids) {
                self.early.push(ids);
            }
            return Phase::Ignore;
        }
        self.settle(&ids);
        Phase::Thinking { failed: false }
    }

    fn tool(&mut self, event: &Event, is_start: bool) -> Phase {
        let failed = event.name == "PostToolUseFailure";
        let id = event.tool_use.as_ref();
        if let Some(tool) = id.and_then(|id| self.tools.get_mut(id))
            && tool.settled
        {
            tool.started |= is_start;
            return match event.name.as_str() {
                // The tool is done, but the subagent it launched is not.
                "SubagentStart" => Phase::Normal,
                "PostToolUseFailure" => Phase::LateFailure,
                _ => Phase::Ignore,
            };
        }
        if !self.open {
            // A stop that was refused goes on without a new prompt.
            if !is_start || event.prompt.is_none() || id.is_none() {
                return Phase::Normal;
            }
            self.open = true;
            self.uncertain = false;
        }
        let Some(id) = id.filter(|_| event.prompt.is_some()) else {
            self.uncertain = true;
            return Phase::Normal;
        };
        if !self.tools.contains_key(id) && self.tools.len() >= MAX_TOOLS {
            self.uncertain = true;
            return Phase::Normal;
        }
        let was_early = self.early.iter().any(|batch| batch.contains(id));
        let tool = self.tools.entry(id.clone()).or_default();
        let is_new = !tool.started && !tool.finished;
        tool.started |= is_start;
        tool.finished |= !is_start;

        let complete =
            |batch: &BTreeSet<String>| batch.iter().all(|id| self.tools.contains_key(id));
        if !self.uncertain
            && let Some(index) = self.early.iter().position(complete)
        {
            let batch = self.early.remove(index);
            self.settle(&batch);
            return match self.has_others(&batch) {
                false => Phase::Thinking { failed },
                true if failed => Phase::LateFailure,
                true => Phase::Ignore,
            };
        }
        if event.name == "PreToolUse" && is_new && !was_early && !self.uncertain {
            Phase::ToolStart
        } else {
            Phase::Normal
        }
    }

    /// A tool outside the batch is still open.
    fn has_others(&self, batch: &BTreeSet<String>) -> bool {
        let mut tools = self.tools.iter();
        tools.any(|(id, tool)| !tool.settled && !batch.contains(id))
    }

    fn settle(&mut self, batch: &BTreeSet<String>) {
        for id in batch {
            if let Some(tool) = self.tools.get_mut(id) {
                tool.settled = true;
            }
        }
    }
}

fn remember(list: &mut VecDeque<String>, id: Option<String>, limit: usize) {
    let Some(id) = id else { return };
    if !list.contains(&id) {
        list.push_back(id);
        if list.len() > limit {
            list.pop_front();
        }
    }
}
