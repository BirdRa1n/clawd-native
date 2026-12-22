//! Finds what keeps the pet from following the agents, as the original's Doctor (`src/doctor.js`
//! and `src/doctor-detectors/*`): the settings file, the app's address, each connected agent's
//! hooks or plugin, Codex's feature and trust, and the permission bubbles. It only reads; a fix is
//! something the app offers the user, never done here.

pub mod codex;
pub mod connection;

use agents::install::{self, Status};
use agents::plugins;
use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    #[default]
    Pass,
    Info,
    Warning,
    Critical,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

/// What the app can offer to set right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    RestartApp,
    /// Install the agent's hooks or plugin again.
    Repair(String),
    TurnOnPermissionBubbles,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub id: &'static str,
    pub level: Level,
    pub detail: String,
    pub hint: Option<String>,
    pub fixes: Vec<Fix>,
}

impl Check {
    fn new(id: &'static str, level: Level, detail: impl Into<String>) -> Self {
        Self {
            id,
            level,
            detail: detail.into(),
            hint: None,
            fixes: Vec::new(),
        }
    }

    fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overall {
    /// `Pass` when nothing needs looking at; info never counts.
    pub level: Level,
    pub issues: usize,
}

/// As the original's `computeOverall`.
pub fn overall(checks: &[Check]) -> Overall {
    let count = |level| checks.iter().filter(|c| c.level == level).count();
    let (critical, warning) = (count(Level::Critical), count(Level::Warning));
    if critical > 0 {
        Overall {
            level: Level::Critical,
            issues: critical + warning,
        }
    } else if warning > 0 {
        Overall {
            level: Level::Warning,
            issues: warning,
        }
    } else {
        Overall {
            level: Level::Pass,
            issues: 0,
        }
    }
}

/// The app's address as the app sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    /// The port it listens on, if it does.
    pub port: Option<u16>,
    /// What `~/.clawd-native/runtime.json` says, if it says it is ours.
    pub runtime_port: Option<u16>,
    /// The runtime file names a live owner.
    pub runtime_owner_alive: bool,
}

pub struct Input<'a> {
    pub home: &'a Path,
    pub settings: &'a Map<String, Value>,
    /// The settings file could not be read and the defaults are in use.
    pub settings_unreadable: bool,
    pub server: Server,
    /// The Node.js the hooks run with.
    pub node: Option<PathBuf>,
    pub do_not_disturb: bool,
    /// Why the chosen theme is not the one shown, if so.
    pub theme_problem: Option<String>,
    /// The computers followed through SSH: name, state, and whether it is a problem.
    pub computers: Vec<(String, String, bool)>,
    /// What keeps Feishu from working, if it is on.
    pub feishu: Feishu,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Feishu {
    #[default]
    Off,
    Ready,
    Broken(String),
}

pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn overall(&self) -> Overall {
        overall(&self.checks)
    }

    /// For the user to copy into a bug report: no settings values, no file contents.
    pub fn text(&self) -> String {
        let overall = self.overall();
        let mut out = format!(
            "clawd-native Doctor: {} ({} issue(s))\n",
            overall.level.name(),
            overall.issues
        );
        for check in &self.checks {
            let _ = writeln!(
                out,
                "\n[{}] {}\n  {}",
                check.level.name(),
                check.id,
                check.detail.replace('\n', "\n  ")
            );
            if let Some(hint) = &check.hint {
                let _ = writeln!(out, "  → {hint}");
            }
        }
        out
    }
}

pub fn run(input: &Input) -> Report {
    Report {
        checks: vec![
            settings(input.settings_unreadable),
            server(&input.server),
            agents(input),
            permission_bubbles(input.settings, input.do_not_disturb),
            theme(input.theme_problem.as_deref()),
            feishu(&input.feishu),
        ]
        .into_iter()
        .chain(computers(&input.computers))
        .collect(),
    }
}

fn theme(problem: Option<&str>) -> Check {
    match problem {
        Some(problem) => Check::new("theme-health", Level::Warning, problem)
            .hint("Open Settings → Theme and pick another theme."),
        None => Check::new("theme-health", Level::Pass, "The chosen theme is shown"),
    }
}

fn feishu(state: &Feishu) -> Check {
    let id = "feishu-approval";
    match state {
        Feishu::Off => Check::new(id, Level::Pass, "Feishu/Lark remote approval is disabled"),
        Feishu::Ready => Check::new(id, Level::Pass, "Feishu/Lark remote approval is configured"),
        Feishu::Broken(why) => Check::new(
            id,
            Level::Warning,
            format!("Feishu/Lark remote approval is enabled but unavailable: {why}"),
        )
        .hint(if why.ends_with("provenance-unknown") {
            "The saved credentials predate the choice of platform: choose Feishu or Lark, then save the app and the approver again."
        } else {
            "Open Settings → Remote approval and finish Feishu / Lark."
        }),
    }
}

/// What keeps Codex from asking through our hooks, by a name that stays the same while the
/// problem does. `None` when all is well, or there is no Codex or no hook that was asked for.
pub fn codex_problem(
    home: &Path,
    settings: &Map<String, Value>,
    node: Option<PathBuf>,
) -> Option<&'static str> {
    let integration = install::find("codex")?;
    let command = install::Command {
        node: node.unwrap_or_default(),
        script: install::script_path(home),
        agent: "codex",
    };
    let folder = agents::codex::home(home);
    let config = fs::read_to_string(folder.join("config.toml")).unwrap_or_default();
    match integration.status(home, &command) {
        Status::NoAgent => return None,
        Status::Missing => {
            return flag(settings, "codex", "integrationInstalled").then_some("not-registered");
        }
        Status::Partial if codex::feature(&config).0 == codex::Found::Disabled => {
            return Some("feature-disabled");
        }
        Status::Partial => return Some("broken-path"),
        Status::Unreadable(_) => return Some("unreadable"),
        Status::Installed => {}
    }
    let path = folder.join("hooks.json");
    let hooks = fs::read(&path).ok()?;
    let hooks = serde_json::from_slice(&hooks).ok()?;
    match codex::trust(&config, &hooks, &path.to_string_lossy()) {
        codex::Trust::NeedsReview { missing, .. } => {
            let asks = missing.iter().any(|it| it.starts_with("PermissionRequest"));
            Some(if asks {
                "needs-review"
            } else {
                REVIEW_OPTIONAL
            })
        }
        _ => None,
    }
}

/// Codex still asks; only some of its news are missing.
pub const REVIEW_OPTIONAL: &str = "needs-review-optional";

/// Whether to tell the owner of this problem, and what to remember of it: each is told once, and
/// again if it comes back.
pub fn tell_once(problem: Option<&str>, told: &str, may_tell: bool) -> (bool, String) {
    match problem {
        None => (false, String::new()),
        Some(problem) if may_tell && problem != told => (true, problem.into()),
        Some(_) => (false, told.into()),
    }
}

/// Nothing when no computer is followed.
fn computers(computers: &[(String, String, bool)]) -> Option<Check> {
    if computers.is_empty() {
        return None;
    }
    let bad = computers.iter().any(|(.., bad)| *bad);
    let lines: Vec<_> = (computers.iter())
        .map(|(name, state, _)| format!("{name}: {state}"))
        .collect();
    let level = if bad { Level::Warning } else { Level::Pass };
    let check = Check::new("remote-ssh", level, lines.join("\n"));
    Some(if bad {
        check.hint("Open Settings → SSH computers.")
    } else {
        check
    })
}

fn settings(unreadable: bool) -> Check {
    if unreadable {
        Check::new(
            "prefs-readability",
            Level::Warning,
            "The settings file could not be read; the defaults are in use",
        )
        .hint("Open the settings file and fix or remove it, then restart.")
    } else {
        Check::new("prefs-readability", Level::Pass, "Settings read")
    }
}

fn server(server: &Server) -> Check {
    let Some(port) = server.port else {
        let mut check = Check::new(
            "local-server",
            Level::Critical,
            "Local server is not listening",
        )
        .hint("Restart clawd-native. If it persists, check ~/.clawd-native/ permissions.");
        check.fixes.push(Fix::RestartApp);
        return check;
    };
    if server.runtime_port != Some(port) || !server.runtime_owner_alive {
        let runtime = server
            .runtime_port
            .map_or_else(|| "missing".to_owned(), |p| p.to_string());
        let owner = if server.runtime_owner_alive {
            ""
        } else {
            "; runtime owner is not running — hooks will omit process metadata"
        };
        let mut check = Check::new(
            "local-server",
            Level::Warning,
            format!("Listening on 127.0.0.1:{port}; runtime port is {runtime}{owner}"),
        )
        .hint("Restart clawd-native to write the runtime file again.");
        check.fixes.push(Fix::RestartApp);
        return check;
    }
    Check::new(
        "local-server",
        Level::Pass,
        format!("Listening on 127.0.0.1:{port}"),
    )
}

/// The agent's flag in `agents`; a missing one is on, as the original.
fn flag(settings: &Map<String, Value>, agent: &str, flag: &str) -> bool {
    settings
        .get("agents")
        .and_then(|agents| agents.get(agent))
        .and_then(|entry| entry.get(flag))
        != Some(&Value::Bool(false))
}

#[derive(Default)]
struct Notes {
    lines: Vec<String>,
    level: Level,
    fixes: Vec<Fix>,
}

impl Notes {
    fn note(&mut self, line: String, at: Level, fix: Option<Fix>) {
        self.lines.push(format!("{}: {line}", at.name()));
        self.level = self.level.max(at);
        self.fixes.extend(fix);
    }
}

fn agents(input: &Input) -> Check {
    let node = input.node.as_ref().filter(|node| node.is_file());
    let command = |agent: &'static str| install::Command {
        node: node.cloned().unwrap_or_default(),
        script: install::script_path(input.home),
        agent,
    };
    let mut notes = Notes::default();
    let mut needs_node = false;
    let statuses = install::INTEGRATIONS
        .iter()
        .map(|i| (i.agent, i.status(input.home, &command(i.agent)), true))
        .chain(
            plugins::PLUGINS
                .iter()
                .map(|p| (p.agent, p.status(input.home), false)),
        );
    for (agent, status, runs_node) in statuses {
        let installed = status == Status::Installed;
        let enabled = flag(input.settings, agent, "enabled");
        let repair = Some(Fix::Repair(agent.to_owned()));
        match status {
            Status::NoAgent => continue,
            Status::Installed => {
                needs_node |= runs_node;
                notes.lines.push(format!(
                    "pass: {agent} connected{}",
                    if enabled { "" } else { " (paused)" }
                ));
            }
            Status::Missing if enabled && flag(input.settings, agent, "integrationInstalled") => {
                notes.note(
                    format!("{agent} is turned on but not connected"),
                    Level::Warning,
                    repair,
                )
            }
            Status::Missing => continue,
            Status::Partial => {
                needs_node |= runs_node;
                notes.note(
                    format!("{agent} is partly connected or out of date"),
                    Level::Warning,
                    repair,
                )
            }
            Status::Unreadable(why) => notes.note(
                format!("{agent}'s configuration is left alone: {why}"),
                Level::Warning,
                None,
            ),
        }
        if agent == "codex" && installed {
            let codex_home = agents::codex::home(input.home);
            let config = fs::read_to_string(codex_home.join("config.toml")).unwrap_or_default();
            let (found, detail) = codex::feature(&config);
            if found != codex::Found::Enabled {
                notes.note(
                    format!("Codex hooks feature: {detail}"),
                    Level::Warning,
                    None,
                );
            }
            let hooks_path = codex_home.join("hooks.json");
            let hooks = fs::read_to_string(&hooks_path)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or(Value::Null);
            match codex::trust(&config, &hooks, &hooks_path.to_string_lossy()) {
                trust @ codex::Trust::NeedsReview { .. } => {
                    notes.note(trust.detail(), Level::Warning, None);
                }
                trust => notes.lines.push(format!("pass: {}", trust.detail())),
            }
        }
    }
    if needs_node && node.is_none() {
        notes.note(
            "Node.js was not found: the hooks cannot run".into(),
            Level::Critical,
            None,
        );
    }
    let Notes {
        lines,
        level,
        fixes,
    } = notes;
    let detail = if lines.is_empty() {
        "No agent is connected".to_owned()
    } else {
        lines.join("\n")
    };
    let mut check = Check::new("agent-integrations", level, detail);
    if level > Level::Pass {
        check = check.hint(
            "Repair the agent under AI Coding Tools. For Codex hooks that need review, run /hooks in Codex and trust them.",
        );
    }
    check.fixes = fixes;
    check
}

fn permission_bubbles(settings: &Map<String, Value>, do_not_disturb: bool) -> Check {
    let off = |key: &str| settings.get(key) == Some(&Value::Bool(false));
    let hidden = settings.get("hideBubbles") == Some(&Value::Bool(true));
    if off("permissionBubblesEnabled") || hidden {
        let mut check = Check::new(
            "permission-bubble-policy",
            Level::Warning,
            "Permission bubbles are globally disabled",
        )
        .hint("Open Settings → Notifications → Bubbles and turn on permission bubbles.");
        check.fixes.push(Fix::TurnOnPermissionBubbles);
        return check;
    }
    if do_not_disturb {
        return Check::new(
            "permission-bubble-policy",
            Level::Info,
            "DND is on; bubbles are suppressed",
        )
        .hint("Right-click the pet and toggle DND off if you want bubbles back.");
    }
    Check::new(
        "permission-bubble-policy",
        Level::Pass,
        "Permission bubbles are enabled",
    )
}
