use crate::hud::Badge;
use crate::{ContextUsage, State};
use std::collections::BTreeSet;

/// How long a quiet session is kept, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// `None` keeps it.
    pub idle: Option<u64>,
    pub busy: u64,
    /// After a finished session lost its terminal.
    pub detached: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            idle: Some(600_000),
            busy: 300_000,
            detached: 30_000,
        }
    }
}

/// What to do with a session that went quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stale {
    Forget,
    Settle,
}

#[derive(Clone, Debug)]
pub(crate) struct Session {
    pub id: String,
    pub agent: String,
    pub state: State,
    pub updated_at: u64,
    pub headless: bool,
    pub desktop: bool,
    pub agent_pid: Option<u32>,
    pub prompt: Option<String>,
    pub source_pid: Option<u32>,
    pub source_gone: bool,
    pub pid_chain: Vec<u32>,
    pub tmux_socket: Option<String>,
    pub tmux_client: Option<String>,
    /// Named subagents that are running.
    pub subagents: BTreeSet<String>,
    /// At least one subagent without a name is running.
    pub unnamed_subagent: bool,
    /// The last stop said subagents were still running.
    pub background_subagents: bool,
    /// Where to go when the last subagent ends.
    pub resume: Option<State>,
    /// When a stop counts as the end, unless something happens before.
    pub completes_at: Option<u64>,
    /// The end of the turn was already celebrated.
    pub celebrated: bool,
    /// The last thing that happened was the end of a turn or a failure.
    pub ended: bool,
    /// The kind of work, if a theme has a drawing for it.
    pub hint: Option<String>,
    pub title: Option<String>,
    pub folder: Option<String>,
    pub cwd: Option<String>,
    pub context: Option<ContextUsage>,
    /// The last event, for the HUD: empty for a stop that is not the end yet.
    pub event: String,
    pub event_at: u64,
}

impl Session {
    pub fn new(id: &str, agent: &str, now_ms: u64) -> Self {
        Self {
            id: id.into(),
            agent: agent.into(),
            state: State::Idle,
            updated_at: now_ms,
            headless: false,
            desktop: false,
            agent_pid: None,
            prompt: None,
            source_pid: None,
            source_gone: false,
            pid_chain: Vec::new(),
            tmux_socket: None,
            tmux_client: None,
            subagents: BTreeSet::new(),
            unnamed_subagent: false,
            background_subagents: false,
            resume: None,
            completes_at: None,
            celebrated: false,
            ended: false,
            hint: None,
            title: None,
            folder: None,
            cwd: None,
            context: None,
            event: String::new(),
            event_at: now_ms,
        }
    }

    /// As upstream `deriveSessionBadge`.
    pub fn badge(&self) -> Badge {
        match self.event.as_str() {
            _ if self.state != State::Idle => Badge::Running,
            "StopFailure" | "PostToolUseFailure" | "ApiError" => Badge::Interrupted,
            "Stop" => Badge::Done,
            _ => Badge::Idle,
        }
    }

    pub fn has_subagents(&self) -> bool {
        self.unnamed_subagent || !self.subagents.is_empty()
    }

    pub fn forget_subagents(&mut self) {
        self.subagents.clear();
        self.unnamed_subagent = false;
    }

    /// When the silence limit ends and what happens then, if nothing changes.
    pub fn stale(&self, limits: &Limits) -> Option<(u64, Stale)> {
        // The app may be open for days: it does not vouch for one conversation.
        let alive = !self.desktop && (self.agent_pid.is_some() || self.has_source());
        let (limit, action) = if self.state.is_busy() {
            let orphan = self.agent_pid.is_none() && self.source_gone;
            (
                limits.busy,
                if orphan { Stale::Forget } else { Stale::Settle },
            )
        } else if self.is_detached() {
            (limits.detached, Stale::Forget)
        } else if alive && self.source_pid.is_some() {
            return None;
        } else {
            (limits.idle?, Stale::Forget)
        };
        Some((self.updated_at + limit + 1, action))
    }

    fn has_source(&self) -> bool {
        self.source_pid.is_some() && !self.source_gone
    }

    pub fn is_detached(&self) -> bool {
        !self.headless && self.agent_pid.is_none() && self.source_gone && self.ended
    }
}
