//! Permission automation, as upstream `permission-automation-policy.js` decides it for Claude
//! Code: off by default; *tools only* allows ordinary tool requests without asking; *everything*
//! (for this run only) also answers questions and approves plans.
//!
//! A hold (a destructive command the owner wants to see) only ever turns an automatic allow back
//! into a question; nothing here ever denies.

/// The answer the original gives each question when it answers for the owner.
pub const AUTO_ANSWER: &str = "You choose whatever is best.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Off,
    AutoTools,
    /// Never saved: back to [`Mode::AutoTools`] on the next start.
    Unattended,
}

impl Mode {
    /// As the original's `permissionAutomationMode`; anything else is off.
    pub fn from_setting(value: &str) -> Self {
        match value {
            "auto-tools" => Self::AutoTools,
            "unattended" => Self::Unattended,
            _ => Self::Off,
        }
    }

    /// As read at start: *everything* lasts one run only.
    pub fn from_saved(value: &str) -> Self {
        match Self::from_setting(value) {
            Self::Unattended => Self::AutoTools,
            mode => mode,
        }
    }

    /// What goes in the file.
    pub fn saved(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::AutoTools | Self::Unattended => "auto-tools",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Tool,
    Question,
    Plan,
    /// A name the original has not reviewed: only *everything* allows it.
    Unknown,
}

/// What a request is, and which modes may handle it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interaction {
    pub intent: Intent,
    pub auto_tools: bool,
    pub unattended: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Ask the owner.
    Defer,
    Allow,
    /// Answer each question with [`AUTO_ANSWER`].
    Answer,
}

/// Claude Code's tools whose approval is an ordinary yes or no, as the original lists them.
const TOOLS: [&str; 64] = [
    "agent",
    "activate_skill",
    "artifact",
    "bash",
    "bashoutput",
    "bashoutputtool",
    "croncreate",
    "crondelete",
    "cronlist",
    "edit",
    "edit_file",
    "enterplanmode",
    "enterworktree",
    "execute_bash",
    "exitworktree",
    "glob",
    "google_web_search",
    "grep",
    "grep_search",
    "kill_shell",
    "killshell",
    "listmcpresources",
    "listmcpresourcestool",
    "lsp",
    "monitor",
    "notebookedit",
    "powershell",
    "pushnotification",
    "read",
    "read_file",
    "readmcpresource",
    "readmcpresourcetool",
    "remotetrigger",
    "replace",
    "reportfindings",
    "run_command",
    "run_shell_command",
    "save_memory",
    "schedulewakeup",
    "search_file_content",
    "sendmessage",
    "senduserfile",
    "shareonboardingguide",
    "shell",
    "skill",
    "slashcommand",
    "slashcommandtool",
    "task",
    "taskcreate",
    "taskget",
    "tasklist",
    "taskoutput",
    "taskstop",
    "taskupdate",
    "todowrite",
    "toolsearch",
    "waitformcpservers",
    "web_fetch",
    "webfetch",
    "websearch",
    "workflow",
    "write",
    "write_file",
    "write_to_file",
];
/// Also on the original's list.
const MORE_TOOLS: [&str; 1] = ["write_todos"];

/// `askuserquestion`, `exitplanmode` or `clarify`, under any of the names the original accepts.
pub(crate) fn decision_kind(tool: &str) -> Option<&'static str> {
    let lower = tool.trim().to_lowercase();
    if lower == "ask_user_question" {
        return Some("askuserquestion");
    }
    let base = |name: &str| -> Option<&'static str> {
        ["askuserquestion", "exitplanmode", "clarify"]
            .into_iter()
            .find(|kind| *kind == name)
    };
    base(&lower).or_else(|| lower.strip_suffix("tool").and_then(base))
}

fn namespaced_mcp(tool: &str) -> bool {
    let parts: Vec<&str> = tool.split("__").collect();
    parts.len() >= 3
        && parts[0].eq_ignore_ascii_case("mcp")
        && parts[1..].iter().all(|p| !p.is_empty())
}

/// As upstream `classifyPermissionInteraction` for a Claude Code permission request.
pub fn classify(tool: &str) -> Interaction {
    let tool = tool.trim();
    let made = |intent, auto_tools, unattended| Interaction {
        intent,
        auto_tools,
        unattended,
    };
    if tool.is_empty() || tool.eq_ignore_ascii_case("unknown") {
        return made(Intent::Unknown, false, false);
    }
    match decision_kind(tool) {
        Some("askuserquestion") => return made(Intent::Question, true, true),
        Some("exitplanmode") => return made(Intent::Plan, true, true),
        _ => {}
    }
    let lower = tool.to_lowercase();
    if TOOLS.contains(&lower.as_str())
        || MORE_TOOLS.contains(&lower.as_str())
        || namespaced_mcp(tool)
    {
        return made(Intent::Tool, true, true);
    }
    made(Intent::Unknown, false, true)
}

/// As upstream `evaluatePermissionAutomation`. `hold` is the destructive-action reminder.
pub fn evaluate(mode: Mode, interaction: &Interaction, hold: bool) -> Action {
    let eligible = match mode {
        Mode::Off => return Action::Defer,
        Mode::AutoTools => interaction.auto_tools,
        Mode::Unattended => interaction.unattended,
    };
    if !eligible {
        return Action::Defer;
    }
    match interaction.intent {
        Intent::Tool => {}
        Intent::Unknown if mode == Mode::Unattended => {}
        Intent::Question if mode == Mode::Unattended => return Action::Answer,
        Intent::Plan if mode == Mode::Unattended => return Action::Allow,
        _ => return Action::Defer,
    }
    // A tool request with no tool name cannot reach here: it is never eligible.
    if hold { Action::Defer } else { Action::Allow }
}

/// The most sessions that may have a rule of their own, as the original's.
const MAX_SESSIONS: usize = 64;

/// The rule of one session, kept only while the app runs, as `src/session-automation-store.js`:
/// it asks every time, or approves the ordinary tools of that session alone. Never *everything*.
#[derive(Debug, Default)]
pub struct SessionModes(Vec<(String, Mode)>);

impl SessionModes {
    pub fn get(&self, session: &str) -> Option<Mode> {
        (self.0.iter())
            .find(|(id, _)| id == session)
            .map(|(_, mode)| *mode)
    }

    /// `None` follows the rule of all. Says whether there was room for it.
    pub fn set(&mut self, session: &str, mode: Option<Mode>) -> bool {
        let before = self.0.iter().position(|(id, _)| id == session);
        let Some(mode) = mode else {
            before.map(|at| self.0.remove(at));
            return true;
        };
        let mode = match mode {
            Mode::Off => Mode::Off,
            Mode::AutoTools | Mode::Unattended => Mode::AutoTools,
        };
        match before {
            Some(at) => self.0[at].1 = mode,
            None if self.0.len() >= MAX_SESSIONS => return false,
            None => self.0.push((session.into(), mode)),
        }
        true
    }

    /// Trust ends with the sight of its session. *Ask every time* stays, as the session may
    /// only be hidden, until its place is needed.
    pub fn keep(&mut self, is_open: impl Fn(&str) -> bool) {
        self.0
            .retain(|(id, mode)| *mode == Mode::Off || is_open(id));
        while self.0.len() >= MAX_SESSIONS {
            let Some(at) = self.0.iter().position(|(id, _)| !is_open(id)) else {
                break;
            };
            self.0.remove(at);
        }
    }

    /// The rule for a request. When it is not certain that the request is of the session it
    /// names, that session's rule can only make it stricter.
    pub fn effective(&self, session: &str, certain: bool, all: Mode) -> Mode {
        let rank = |mode: Mode| match mode {
            Mode::Off => 0,
            Mode::AutoTools => 1,
            Mode::Unattended => 2,
        };
        match self.get(session) {
            Some(own) if certain || rank(own) < rank(all) => own,
            _ => all,
        }
    }
}
