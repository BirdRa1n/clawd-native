//! Codex's turns, as the original's `src/server-codex-official-turns.js`: Codex reports the end
//! of every turn the same way, so whether it was finished work is decided here. A turn that used
//! a tool, or ended with a written answer, is; any other is a quiet stop.

use crate::{Event, State};
use std::collections::VecDeque;

/// As the original.
const MAX_TURNS: usize = 200;

/// What to do with a Codex event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// A stop that a stop hook refused: the turn goes on.
    Drop,
    Show {
        state: State,
        /// A subagent's: its work is not shown.
        headless: bool,
    },
}

/// The open turns, by session and turn id, and whether each used a tool.
#[derive(Debug, Default)]
pub struct CodexTurns {
    turns: VecDeque<(String, String, bool)>,
}

impl CodexTurns {
    pub fn resolve(&mut self, event: &Event) -> Turn {
        let headless = event.subagent_session;
        let show = |state| Turn::Show { state, headless };
        let name = event.name.as_str();
        let found = event.turn.as_ref().and_then(|turn| {
            let same =
                |(session, id, _): &(String, String, bool)| *session == event.session && id == turn;
            self.turns.iter().position(same)
        });
        if name == "Stop" && event.stop_hook_active {
            self.forget(found);
            return Turn::Drop;
        }
        let Some(turn) = &event.turn else {
            return show(if name == "Stop" {
                self.stop_state(false, event)
            } else {
                event.state
            });
        };
        match name {
            "UserPromptSubmit" => {
                self.forget(found);
                self.remember(&event.session, turn, false);
            }
            "PreToolUse" | "PostToolUse" => {
                self.forget(found);
                self.remember(&event.session, turn, true);
            }
            "Interrupt" => self.forget(found),
            "Stop" => {
                let had_tool = found.is_some_and(|index| self.turns[index].2);
                self.forget(found);
                return show(self.stop_state(had_tool, event));
            }
            _ => {}
        }
        show(event.state)
    }

    fn stop_state(&self, had_tool: bool, event: &Event) -> State {
        if !event.subagent_session && (had_tool || event.final_text) {
            State::Attention
        } else {
            State::Idle
        }
    }

    fn remember(&mut self, session: &str, turn: &str, had_tool: bool) {
        self.turns
            .push_back((session.into(), turn.into(), had_tool));
        if self.turns.len() > MAX_TURNS {
            self.turns.pop_front();
        }
    }

    fn forget(&mut self, found: Option<usize>) {
        if let Some(index) = found {
            self.turns.remove(index);
        }
    }
}
