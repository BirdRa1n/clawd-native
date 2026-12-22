use crate::hud::Badge;
use crate::{ContextUsage, State};
use std::collections::BTreeSet;

/// How long a quiet session is kept, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// `None` keeps it.
    pub idle: Option<u64>,
    pub busy: u64,
    /// For a busy Codex session, whose turns are long and silent. `None` never settles it.
    pub codex: Option<u64>,
    /// After a finished session lost its terminal. `None` treats it as any other idle one.
    pub detached: Option<u64>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            idle: Some(600_000),
            busy: 300_000,
            codex: Some(QUIET_TURN),
            detached: Some(30_000),
        }
    }
}

/// Steps of the agent's own to-do list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub done: u32,
    pub steps: u32,
}

impl Plan {
    pub fn percent(self) -> u32 {
        (f64::from(self.done) / f64::from(self.steps.max(1)) * 100.0).round() as u32
    }
}

/// How long a turn of Codex or OpenCode may say nothing, as the original's
/// `CODEX_LOCAL_WORKING_STALE_FLOOR_MS`.
const QUIET_TURN: u64 = 20 * 60 * 1000;

/// How long a helper that says nothing still counts, as the original's
/// `CODEX_LOCAL_WORKING_STALE_FLOOR_MS`.
pub(crate) const HELPER_TTL: u64 = 20 * 60 * 1000;

/// A session that works for another one (a Codex subagent).
#[derive(Clone, Debug)]
pub(crate) struct Helper {
    pub id: String,
    pub turn: String,
    pub at: u64,
    /// Heard within the limit. A quiet one may still come back with the same turn.
    pub live: bool,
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
    /// A Codex chat with no saved record, such as a side chat.
    pub temporary: bool,
    pub agent_pid: Option<u32>,
    pub prompt: Option<String>,
    pub source_pid: Option<u32>,
    pub source_gone: bool,
    pub pid_chain: Vec<u32>,
    pub tmux_socket: Option<String>,
    pub tmux_client: Option<String>,
    pub pane: Option<crate::focus::Pane>,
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
    pub model: Option<String>,
    /// See [`crate::SessionView::certain`].
    pub certain: bool,
    pub plan: Option<Plan>,
    pub helpers: Vec<Helper>,
    /// When a helper was last heard: the session is not quiet until then.
    pub helped_at: u64,
    /// Its turn ended while helpers still work: the celebration waits for them.
    pub cue_held: bool,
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
            temporary: false,
            agent_pid: None,
            prompt: None,
            source_pid: None,
            source_gone: false,
            pid_chain: Vec::new(),
            tmux_socket: None,
            tmux_client: None,
            pane: None,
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
            model: None,
            certain: false,
            plan: None,
            helpers: Vec::new(),
            helped_at: 0,
            cue_held: false,
            event: String::new(),
            event_at: now_ms,
        }
    }

    /// As upstream `deriveSessionBadge`.
    pub fn badge(&self) -> Badge {
        match self.event.as_str() {
            _ if self.state != State::Idle => Badge::Running,
            "StopFailure" | "PostToolUseFailure" | "ApiError" => Badge::Interrupted,
            "Stop" | "event_msg:task_complete" => Badge::Done,
            _ => Badge::Idle,
        }
    }

    pub fn live_helpers(&self) -> usize {
        self.helpers.iter().filter(|helper| helper.live).count()
    }

    /// When the first of them has been quiet for too long.
    pub fn helper_wake(&self) -> Option<u64> {
        (self.helpers.iter())
            .filter(|helper| helper.live)
            .map(|helper| helper.at + HELPER_TTL + 1)
            .min()
    }

    /// The state for the pet: with helpers at work, the session is juggling.
    pub fn visual(&self) -> State {
        let strong = matches!(
            self.state,
            State::Notification | State::Sweeping | State::Error
        );
        if self.live_helpers() > 0 && !strong {
            State::Juggling
        } else {
            self.state
        }
    }

    /// A temporary chat that only thinks or works: the owner may not want to hear of it.
    pub fn is_background(&self) -> bool {
        self.temporary
            && self.live_helpers() == 0
            && crate::hud::is_only_working(self.state, &self.event)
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
        if self.live_helpers() > 0 {
            return None;
        }
        // The app may be open for days: it does not vouch for one conversation.
        let alive = !self.desktop && (self.agent_pid.is_some() || self.has_source());
        let (limit, action) = if self.state.is_busy() {
            let orphan = self.agent_pid.is_none() && self.source_gone;
            if orphan {
                (limits.busy, Stale::Forget)
            } else {
                let limit = match self.agent.as_str() {
                    "codex" => limits.codex?,
                    "opencode" => limits.busy.max(QUIET_TURN),
                    _ => limits.busy,
                };
                (limit, Stale::Settle)
            }
        } else if let Some(limit) = limits.detached.filter(|_| self.is_detached()) {
            (limit, Stale::Forget)
        } else if alive && self.source_pid.is_some() {
            return None;
        } else {
            (limits.idle?, Stale::Forget)
        };
        Some((self.updated_at.max(self.helped_at) + limit + 1, action))
    }

    fn has_source(&self) -> bool {
        self.source_pid.is_some() && !self.source_gone
    }

    pub fn is_detached(&self) -> bool {
        !self.headless && self.agent_pid.is_none() && self.source_gone && self.ended
    }
}
