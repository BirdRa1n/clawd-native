use crate::State;

/// What an event says about the kind of work, for themes with a drawing for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Hint {
    /// Nothing: what was said before still counts.
    #[default]
    Keep,
    Clear,
    Set(String),
}

/// How full the agent's context is. At least one of `used` and `percent` is known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextUsage {
    pub used: Option<u64>,
    pub limit: Option<u64>,
    pub percent: Option<u8>,
}

/// One thing an agent reported. `agent_pid` and `source_pid` (the terminal or app it runs in) must
/// only be given for processes that are alive.
#[derive(Clone, Debug)]
pub struct Event {
    pub agent: String,
    pub session: String,
    /// Claude Code's name for it, such as `PreToolUse`.
    pub name: String,
    pub state: State,
    /// Runs without a window, such as `claude -p`.
    pub headless: bool,
    /// Runs in the Claude desktop app, whose process outlives the conversation.
    pub desktop: bool,
    pub agent_pid: Option<u32>,
    pub source_pid: Option<u32>,
    /// The processes from the hook up to the source, to find tabs and panes. Given with
    /// `source_pid`, as are the next two.
    pub pid_chain: Vec<u32>,
    pub tmux_socket: Option<String>,
    /// The tmux client in the terminal, such as its tty.
    pub tmux_client: Option<String>,
    /// Its pane in a terminal that names them.
    pub pane: Option<crate::focus::Pane>,
    /// Why a session started: `startup`, `clear`, `resume` or `compact`.
    pub start_source: Option<String>,
    /// The subagent it comes from, if not the main one.
    pub subagent: Option<String>,
    /// A subagent start guessed from the tool that launches it.
    pub synthetic_subagent: bool,
    pub tool: Option<String>,
    pub tool_use: Option<String>,
    pub prompt: Option<String>,
    /// Tool uses that a `PostToolBatch` closes.
    pub batch: Vec<String>,
    /// The turn ended with a written answer.
    pub final_text: bool,
    pub background_tasks: u32,
    /// `None` when the agent did not say.
    pub background_subagents: Option<u32>,
    pub session_crons: u32,
    /// A stop hook refused the stop, so the agent goes on.
    pub stop_hook_active: bool,
    pub hint: Hint,
    /// The session's own title. `None` leaves the one it had, as with the next two.
    pub title: Option<String>,
    /// Name of the folder it works in.
    pub folder: Option<String>,
    /// The folder it works in, for the session history and its resume command.
    pub cwd: Option<String>,
    pub context: Option<ContextUsage>,
    /// The language model, as the agent names it.
    pub model: Option<String>,
    /// The agent's own turn id, such as Codex's `turn_id`.
    pub turn: Option<String>,
    /// The whole session is a subagent's (Codex runs them as sessions of their own).
    pub subagent_session: bool,
    /// One of the agent's own helper threads (Codex's title and suggestion workers): never shown.
    pub internal: bool,
    /// Whether it is a chat with no saved record. `None` when the agent did not say.
    pub temporary: Option<bool>,
    /// The owner turned off this agent's idle alerts: a `Notification` is kept, not shown.
    pub muted: bool,
}

impl Event {
    pub fn new(agent: &str, session: &str, name: &str, state: State) -> Self {
        Self {
            agent: agent.into(),
            session: session.into(),
            name: name.into(),
            state,
            headless: false,
            desktop: false,
            agent_pid: None,
            source_pid: None,
            pid_chain: Vec::new(),
            tmux_socket: None,
            tmux_client: None,
            pane: None,
            start_source: None,
            subagent: None,
            synthetic_subagent: false,
            tool: None,
            tool_use: None,
            prompt: None,
            batch: Vec::new(),
            final_text: false,
            background_tasks: 0,
            background_subagents: None,
            session_crons: 0,
            stop_hook_active: false,
            hint: Hint::Keep,
            title: None,
            folder: None,
            cwd: None,
            context: None,
            model: None,
            turn: None,
            subagent_session: false,
            internal: false,
            temporary: None,
            muted: false,
        }
    }

    pub(crate) fn is_claude(&self) -> bool {
        self.agent == "claude-code"
    }
}
