//! Installs, repairs and removes our hooks in the other agents' configuration, as the original's
//! `hooks/*-install.js`. One engine per file shape; each agent is a row of [`INTEGRATIONS`] with
//! its file, events and entries. Only our entries ever change: an entry is ours when it runs
//! our script or calls our permission address.

use crate::file::{Config, invalid, quote};
use crate::windows_command::{Form, decoded, encoded, in_single, is_windows_path, powershell};
use crate::{antigravity, codex, kirocrew, toml_hooks};
use serde_json::{Map, Value, json};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub const SCRIPT_NAME: &str = "clawd-native-agent-hook.js";
/// The scripts the hook needs, side by side.
const SCRIPTS: [(&str, &str); 5] = [
    (antigravity::LINE_NAME, antigravity::LINE),
    (
        SCRIPT_NAME,
        include_str!("../../../hooks/clawd-native-agent-hook.js"),
    ),
    (
        "clawd-native-permission.js",
        include_str!("../../../hooks/clawd-native-permission.js"),
    ),
    (
        "clawd-native-codex.js",
        include_str!("../../../hooks/clawd-native-codex.js"),
    ),
    (
        "clawd-native-start.js",
        include_str!("../../../hooks/clawd-native-start.js"),
    ),
];
/// The app's first port, as for Claude Code's permission hook.
pub const PERMISSION_URL: &str = "http://127.0.0.1:23433/permission";

/// Says a plugin folder is ours.
const PLUGIN_MARKER: &str = ".clawd-native-managed.json";

/// How the agent's hook is run.
#[derive(Clone, Debug)]
pub struct Command {
    pub node: PathBuf,
    pub script: PathBuf,
    pub agent: &'static str,
}

impl Command {
    fn parts(&self, event: &str) -> [String; 4] {
        [
            self.node.to_string_lossy().into_owned(),
            self.script.to_string_lossy().into_owned(),
            self.agent.to_owned(),
            event.to_owned(),
        ]
    }

    /// Whether it runs on Windows, here or not.
    fn is_windows(&self) -> bool {
        is_windows_path(&self.node.to_string_lossy())
    }

    /// For `sh`, or on Windows for what the agent runs its hooks with.
    pub fn shell(&self, event: &str) -> String {
        if self.is_windows() {
            Form::of(self.agent).write(&self.parts(event))
        } else {
            self.posix(event)
        }
    }

    fn posix(&self, event: &str) -> String {
        self.parts(event).map(|part| quote(&part)).join(" ")
    }

    fn powershell(&self, event: &str) -> String {
        powershell(&self.parts(event))
    }

    /// As [`Self::shell`], for an agent that waits for an answer even when Node.js is gone.
    fn answering(&self, event: &str, answer: &str) -> String {
        if !self.is_windows() {
            return format!("{} || echo '{answer}'", self.posix(event));
        }
        let (run, answer) = (self.powershell(event), in_single(answer));
        encoded(&format!(
            "$said = $null; try {{ $said = {run} 2>$null }} catch {{}}; \
             if ($LASTEXITCODE -eq 0 -and $said) {{ $said }} else {{ {answer} }}; exit 0"
        ))
    }

    /// The program's arguments, for agents that run a program without a shell.
    fn args(&self, event: &str) -> Vec<String> {
        self.parts(event)[1..].to_vec()
    }
}

/// The shape of an agent's file.
pub enum Shape {
    /// A JSON object with a list of entries per event at `at`.
    Json {
        at: &'static [&'static str],
        events: &'static [&'static str],
        /// The entry that runs our hook for an event.
        entry: fn(&Command, &str) -> Value,
        /// Set on install only, such as a switch that turns hooks on.
        setup: fn(&mut Map<String, Value>),
    },
    /// A file that is ours alone.
    Own(fn(&Command) -> Value),
    /// A plugin folder that is ours alone, two folders above the hooks file. These files go
    /// beside it, and the last one is what makes the agent load the folder.
    Folder {
        hooks: fn(&Command) -> Value,
        beside: fn() -> Vec<(&'static str, Value)>,
    },
    /// KiroCrew's list.
    KiroCrew,
    /// TOML arrays of tables, one per event.
    Toml(toml_hooks::Layout),
}

pub struct Integration {
    pub agent: &'static str,
    /// Relative to the home folder; [`Integration::file_in`] for agents that move it.
    pub file: &'static str,
    /// Must exist: the agent is installed. Nothing is created for an agent that is not.
    pub folder: &'static str,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Missing,
    /// Some entries are missing or out of date. Installing again repairs them.
    Partial,
    Installed,
    /// The file cannot be read, so it is left alone. Says why.
    Unreadable(String),
    /// The agent is not installed: its folder is missing.
    NoAgent,
}

fn nothing(_: &mut Map<String, Value>) {}

fn group(matcher: Option<&str>, hook: Value) -> Value {
    match matcher {
        Some(matcher) => json!({ "matcher": matcher, "hooks": [hook] }),
        None => json!({ "hooks": [hook] }),
    }
}

fn command(cmd: &Command, event: &str) -> Value {
    json!({ "type": "command", "command": cmd.shell(event) })
}

fn named(cmd: &Command, event: &str) -> Value {
    json!({ "name": "clawd-native", "type": "command", "command": cmd.shell(event) })
}

/// No `PermissionRequest`: MiniMax gives a hook ten seconds at most.
const MINIMAX_EVENTS: [&str; 10] = [
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "Stop",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
];

fn minimax_hooks(cmd: &Command) -> Value {
    let entry = |event: &&str| {
        // No shell. It refuses a time that is not a whole number from 1 to 10.
        let hook = json!({
            "type": "command",
            "command": cmd.node.to_string_lossy(),
            "args": cmd.args(event),
            "timeout": 2,
        });
        ((*event).to_owned(), json!([{ "hooks": [hook] }]))
    };
    json!({ "hooks": MINIMAX_EVENTS.iter().map(entry).collect::<Map<_, _>>() })
}

fn minimax_files() -> Vec<(&'static str, Value)> {
    vec![
        (
            PLUGIN_MARKER,
            json!({ "app": "clawd-native", "integration": "minimax", "managed": true, "version": 1 }),
        ),
        (
            ".claude-plugin/plugin.json",
            json!({
                "name": "clawd-native",
                "displayName": "Clawd Native",
                "version": "1.0.0",
                "description": "Tells the desktop pet what MiniMax Code is doing.",
                "hooks": ["hooks/hooks.json"],
            }),
        ),
    ]
}

/// Every agent this version installs, with the original's events and entries.
pub static INTEGRATIONS: &[Integration] = &[
    Integration {
        agent: "minimax",
        file: ".minimax/plugins/clawd-native/hooks/hooks.json",
        folder: ".minimax",
        shape: Shape::Folder {
            hooks: minimax_hooks,
            beside: minimax_files,
        },
    },
    Integration {
        agent: "antigravity-cli",
        file: ".gemini/config/hooks.json",
        folder: ".gemini/config",
        shape: Shape::Json {
            at: &["clawd-native"],
            // No `PreToolUse`: Antigravity asks by itself, and nothing can take its place.
            events: &["PreInvocation", "PostToolUse", "PostInvocation", "Stop"],
            entry: |cmd, event| {
                // It waits for an answer even when Node.js is gone.
                let answer = if event == "Stop" {
                    r#"{"decision":"allow"}"#
                } else {
                    "{}"
                };
                let hook = json!({
                    "type": "command",
                    "command": cmd.answering(event, answer),
                    "timeout": 10,
                });
                if event == "PostToolUse" {
                    group(Some("*"), hook)
                } else {
                    hook
                }
            },
            setup: nothing,
        },
    },
    Integration {
        agent: "kirocrew",
        file: ".kiro/crew/hooks.json",
        folder: ".kiro/crew",
        shape: Shape::KiroCrew,
    },
    Integration {
        agent: "codex",
        file: ".codex/hooks.json",
        folder: ".codex",
        shape: Shape::Json {
            at: &["hooks"],
            events: codex::EVENTS,
            entry: codex::entry,
            setup: nothing,
        },
    },
    Integration {
        agent: "codebuddy",
        file: ".codebuddy/settings.json",
        folder: ".codebuddy",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "SessionStart",
                "SessionEnd",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "Stop",
                "Notification",
                "PreCompact",
                "PermissionRequest",
            ],
            entry: |cmd, event| {
                if event == "PermissionRequest" {
                    let hook = json!({
                        "name": "clawd-native.permission.v1",
                        "type": "http",
                        "url": PERMISSION_URL,
                        "timeout": 600,
                    });
                    return group(Some(""), hook);
                }
                group(Some(""), command(cmd, event))
            },
            setup: nothing,
        },
    },
    Integration {
        agent: "copilot-cli",
        file: ".copilot/hooks/hooks.json",
        folder: ".copilot",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "sessionStart",
                "userPromptSubmitted",
                "preToolUse",
                "postToolUse",
                "postToolUseFailure",
                "sessionEnd",
                "errorOccurred",
                "agentStop",
                "subagentStart",
                "subagentStop",
                "preCompact",
                "notification",
                COPILOT_ASKS,
            ],
            entry: |cmd, event| {
                json!({
                    "type": "command",
                    "bash": cmd.posix(event),
                    "powershell": cmd.powershell(event),
                    "timeoutSec": if event == COPILOT_ASKS { 600 } else { 5 },
                })
            },
            setup: |root| {
                root.entry("version").or_insert(json!(1));
            },
        },
    },
    Integration {
        agent: "cursor-agent",
        file: ".cursor/hooks.json",
        folder: ".cursor",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "sessionStart",
                "sessionEnd",
                "beforeSubmitPrompt",
                "preToolUse",
                "postToolUse",
                "postToolUseFailure",
                "subagentStart",
                "subagentStop",
                "preCompact",
                "afterAgentThought",
                "stop",
            ],
            entry: |cmd, event| json!({ "command": cmd.shell(event) }),
            setup: |root| {
                root.entry("version").or_insert(json!(1));
            },
        },
    },
    Integration {
        agent: "gemini-cli",
        file: ".gemini/settings.json",
        folder: ".gemini",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "SessionStart",
                "SessionEnd",
                "BeforeAgent",
                "AfterAgent",
                "BeforeTool",
                "AfterTool",
                "Notification",
                "PreCompress",
            ],
            entry: |cmd, event| group(Some("*"), named(cmd, event)),
            setup: nothing,
        },
    },
    Integration {
        agent: "grok-build",
        file: ".grok/hooks/clawd-native.json",
        folder: ".grok",
        shape: Shape::Own(|cmd| {
            let events = [
                "SessionStart",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "PostToolUseFailure",
                "Stop",
                "StopFailure",
                "StopCancelled",
                "Notification",
                "PreCompact",
                "PostCompact",
                "PermissionDenied",
                "SessionEnd",
            ];
            let mut hooks = Map::new();
            for event in events {
                let mut hook = command(cmd, event);
                if event != "SessionEnd" {
                    hook["timeout"] = json!(5);
                }
                hook["env"] = json!({ "CLAWD_GROK_HOOK": "v1" });
                hooks.insert(event.into(), json!([group(Some(""), hook)]));
            }
            json!({ "hooks": hooks })
        }),
    },
    Integration {
        agent: "kimi-cli",
        file: ".kimi/config.toml",
        folder: ".kimi",
        shape: Shape::Toml(toml_hooks::KIMI),
    },
    Integration {
        agent: "kiro-cli",
        file: ".kiro/agents/clawd-native.json",
        folder: ".kiro",
        shape: Shape::Own(|cmd| {
            let events = [
                "agentSpawn",
                "userPromptSubmit",
                "preToolUse",
                "postToolUse",
                "stop",
            ];
            let hooks: Map<_, _> = events
                .into_iter()
                .map(|event| (event.into(), json!([{ "command": cmd.shell(event) }])))
                .collect();
            json!({
                "name": "clawd-native",
                "description": "Clawd desktop pet hook integration",
                "hooks": hooks,
            })
        }),
    },
    Integration {
        agent: "kiro-desktop",
        file: ".kiro/hooks/clawd-native.json",
        folder: ".kiro",
        shape: Shape::Own(|cmd| {
            let events = [
                "SessionStart",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "Stop",
            ];
            let hooks: Vec<_> = events
                .into_iter()
                .map(|event| {
                    json!({
                        "name": format!("Clawd {event}"),
                        "trigger": event,
                        "action": command(cmd, event),
                    })
                })
                .collect();
            json!({ "version": "v1", "hooks": hooks })
        }),
    },
    Integration {
        agent: "qoder",
        file: ".qoder/settings.json",
        folder: ".qoder",
        shape: Shape::Json {
            at: &["hooks"],
            events: QODER_EVENTS,
            entry: |cmd, event| group(Some("*"), named(cmd, event)),
            setup: nothing,
        },
    },
    Integration {
        agent: "qoderwork",
        file: ".qoderwork/settings.json",
        folder: ".qoderwork",
        shape: Shape::Json {
            at: &["hooks"],
            events: QODER_EVENTS,
            entry: |cmd, event| group(Some("*"), named(cmd, event)),
            setup: nothing,
        },
    },
    Integration {
        agent: "qwen-code",
        file: ".qwen/settings.json",
        folder: ".qwen",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "SessionStart",
                "SessionEnd",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "Stop",
                "Notification",
                "PermissionRequest",
            ],
            entry: |cmd, event| {
                let mut hook = named(cmd, event);
                hook["timeout"] = json!(if event == "PermissionRequest" {
                    600_000
                } else {
                    30_000
                });
                // Qwen Code rejects a matcher on these.
                let matcher = !matches!(event, "UserPromptSubmit" | "Stop");
                group(matcher.then_some("*"), hook)
            },
            setup: nothing,
        },
    },
    Integration {
        agent: "qwenwork",
        file: ".QwenWorkCN/settings.json",
        folder: ".QwenWorkCN",
        shape: Shape::Json {
            at: &["hooks"],
            events: QODER_EVENTS,
            entry: |cmd, event| group(Some("*"), named(cmd, event)),
            setup: nothing,
        },
    },
    Integration {
        agent: "reasonix",
        file: ".reasonix/settings.json",
        folder: ".reasonix",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "SessionStart",
                "SessionEnd",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "Stop",
                "SubagentStop",
                "Notification",
                "PreCompact",
            ],
            entry: |cmd, event| json!({ "match": "*", "command": cmd.shell(event) }),
            setup: nothing,
        },
    },
    Integration {
        agent: "traecode",
        file: ".trae-cn/hooks.json",
        folder: ".trae-cn",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "SessionStart",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "Stop",
                "Notification",
            ],
            entry: |cmd, event| group(Some(""), command(cmd, event)),
            setup: nothing,
        },
    },
    Integration {
        agent: "workbuddy",
        file: ".workbuddy-ai/settings.json",
        folder: ".workbuddy-ai",
        shape: Shape::Json {
            at: &["hooks"],
            events: &[
                "SessionStart",
                "SessionEnd",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "Stop",
                "Notification",
                "PreCompact",
            ],
            entry: |cmd, event| group(Some(""), command(cmd, event)),
            setup: nothing,
        },
    },
    Integration {
        agent: "zcode",
        file: ".zcode/cli/config.json",
        folder: ".zcode",
        shape: Shape::Json {
            at: &["hooks", "events"],
            events: &[
                "SessionStart",
                "UserPromptSubmit",
                "PreToolUse",
                "PostToolUse",
                "PostToolUseFailure",
                "Stop",
                "PermissionRequest",
            ],
            entry: |cmd, event| {
                let timeout = if event == "PermissionRequest" {
                    600_000
                } else {
                    8000
                };
                let hook = json!({
                    "type": "process",
                    "command": cmd.node.to_string_lossy(),
                    "args": cmd.args(event),
                    "timeoutMs": timeout,
                });
                group(None, hook)
            },
            setup: |root| {
                if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
                    hooks.insert("enabled".into(), json!(true));
                }
            },
        },
    },
    Integration {
        agent: "codewhale",
        file: ".codewhale/config.toml",
        folder: ".codewhale",
        shape: Shape::Toml(toml_hooks::CODEWHALE),
    },
];

const COPILOT_ASKS: &str = "permissionRequest";

const QODER_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "Stop",
    "Notification",
    "PermissionRequest",
    "PermissionDenied",
    "SessionEnd",
];

pub fn find(agent: &str) -> Option<&'static Integration> {
    INTEGRATIONS
        .iter()
        .find(|integration| integration.agent == agent)
}

/// Kimi's second generation, with a folder of its own. Either may be installed, or both.
static KIMI_CODE: Integration = Integration {
    agent: "kimi-cli",
    file: ".kimi-code/config.toml",
    folder: ".kimi-code",
    shape: Shape::Toml(toml_hooks::KIMI_CODE),
};

/// As Kimi Code finds its own folder.
fn kimi_code_home(home: &Path) -> PathBuf {
    let set = std::env::var_os("KIMI_CODE_HOME").filter(|folder| !folder.is_empty());
    set.map_or_else(|| home.join(KIMI_CODE.folder), PathBuf::from)
}

impl Integration {
    /// The agent's other generation, whose folder is another.
    fn other(&self) -> Option<&'static Integration> {
        (self.agent == KIMI_CODE.agent && self.folder != KIMI_CODE.folder).then_some(&KIMI_CODE)
    }

    /// Whether the agent is on this computer.
    pub fn is_here(&self, home: &Path) -> bool {
        self.folder_in(home).is_dir() || self.other().is_some_and(|other| other.is_here(home))
    }

    /// Where the file is. Codex's moves with `CODEX_HOME`, and Kimi Code's with `KIMI_CODE_HOME`.
    pub fn file_in(&self, home: &Path) -> PathBuf {
        match self.agent {
            "codex" => codex::home(home).join("hooks.json"),
            _ if self.folder == KIMI_CODE.folder => kimi_code_home(home).join("config.toml"),
            _ => home.join(self.file),
        }
    }

    fn folder_in(&self, home: &Path) -> PathBuf {
        match self.agent {
            "codex" => codex::home(home),
            _ if self.folder == KIMI_CODE.folder => kimi_code_home(home),
            _ => home.join(self.folder),
        }
    }

    /// Of both generations, where there are two.
    pub fn status(&self, home: &Path, cmd: &Command) -> Status {
        let own = self.own_status(home, cmd);
        match self.other().map(|other| other.own_status(home, cmd)) {
            None | Some(Status::NoAgent) => own,
            Some(other) if own == Status::NoAgent || own == other => other,
            Some(other @ Status::Unreadable(_)) => other,
            Some(_) if matches!(own, Status::Unreadable(_)) => own,
            Some(_) => Status::Partial,
        }
    }

    fn own_status(&self, home: &Path, cmd: &Command) -> Status {
        if !self.folder_in(home).is_dir() {
            return Status::NoAgent;
        }
        let config = match Config::read(&self.file_in(home)) {
            Ok(config) => config,
            Err(error) => return Status::Unreadable(error.to_string()),
        };
        let found = match &self.shape {
            Shape::Json {
                at, events, entry, ..
            } => json_status(&config, at, &self.events_in(home, events), |event| {
                entry(cmd, event)
            }),
            Shape::Own(make) => Ok(own_status(&config, &make(cmd))),
            Shape::Folder { hooks, beside } => self.folder_status(home, &hooks(cmd), beside()),
            Shape::KiroCrew => kirocrew::status(&config, cmd),
            Shape::Toml(layout) => layout.status(&config, cmd),
        };
        let found = match found {
            Ok(status) => status,
            Err(error) => return Status::Unreadable(error.to_string()),
        };
        if self.agent == "codex" && found == Status::Installed && !codex::feature_on(home) {
            return Status::Partial;
        }
        found
    }

    /// The events to have. Copilot joins every file's hooks and a later allow undoes an earlier
    /// deny, so beside a permission hook of the user's we have none, as the original.
    fn events_in(&self, home: &Path, events: &[&'static str]) -> Vec<&'static str> {
        let mut events = events.to_vec();
        if self.agent == "copilot-cli" && copilot_asks_elsewhere(home) {
            events.retain(|event| *event != COPILOT_ASKS);
        }
        events
    }

    /// The plugin's folder, for [`Shape::Folder`].
    fn plugin_in(&self, home: &Path) -> PathBuf {
        let file = self.file_in(home);
        let folder = file.parent().and_then(Path::parent);
        folder.map_or_else(|| file.clone(), Path::to_path_buf)
    }

    /// Fails if a folder with our name is not ours: only our marker says so, and a link never
    /// does.
    fn own_plugin(&self, home: &Path) -> io::Result<()> {
        let plugin = self.plugin_in(home);
        let is_link = |path: &Path| fs::symlink_metadata(path).is_ok_and(|it| it.is_symlink());
        let marked = plugin.join(PLUGIN_MARKER);
        let is_empty = || fs::read_dir(&plugin).is_ok_and(|mut items| items.next().is_none());
        if is_link(&plugin)
            || is_link(&marked)
            || (plugin.exists() && !marked.is_file() && !is_empty())
        {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                format!("{} is not ours", plugin.display()),
            ));
        }
        Ok(())
    }

    fn folder_status(
        &self,
        home: &Path,
        hooks: &Value,
        beside: Vec<(&'static str, Value)>,
    ) -> io::Result<Status> {
        let plugin = self.plugin_in(home);
        if !plugin.exists() {
            return Ok(Status::Missing);
        }
        self.own_plugin(home)?;
        if !plugin.join(PLUGIN_MARKER).is_file() {
            return Ok(Status::Missing);
        }
        let same = |name: &str, value: &Value| {
            fs::read(plugin.join(name)).is_ok_and(|bytes| bytes == pretty(value).as_bytes())
        };
        let whole =
            same("hooks/hooks.json", hooks) && beside.iter().all(|(name, value)| same(name, value));
        Ok(if whole {
            Status::Installed
        } else {
            Status::Partial
        })
    }

    /// Adds our hooks or repairs them. Returns a warning to show, if any.
    pub fn install(&self, home: &Path, cmd: &Command) -> io::Result<Option<String>> {
        let folder = self.folder_in(home);
        if let Some(other) = self.other().filter(|other| other.is_here(home)) {
            let warning = other.install(home, cmd)?;
            if !folder.is_dir() {
                return Ok(warning);
            }
        }
        if !folder.is_dir() {
            return Err(io::Error::new(
                ErrorKind::NotFound,
                format!("{} does not exist", folder.display()),
            ));
        }
        let config = Config::read(&self.file_in(home))?;
        match &self.shape {
            Shape::Json {
                at,
                events,
                entry,
                setup,
            } => json_install(
                &config,
                at,
                &self.events_in(home, events),
                |event| entry(cmd, event),
                *setup,
            )?,
            Shape::Own(make) => {
                let text = pretty(&make(cmd));
                if config.before.as_deref() != Some(text.as_bytes()) {
                    config.replace(text.as_bytes())?;
                }
            }
            Shape::Folder { hooks, beside } => {
                self.own_plugin(home)?;
                let mut files = beside();
                files.insert(files.len() - 1, ("hooks/hooks.json", hooks(cmd)));
                for (name, value) in files {
                    let config = Config::read(&self.plugin_in(home).join(name))?;
                    let text = pretty(&value);
                    if config.before.as_deref() != Some(text.as_bytes()) {
                        config.replace(text.as_bytes())?;
                    }
                }
            }
            Shape::KiroCrew => kirocrew::install(&self.file_in(home), cmd)?,
            Shape::Toml(layout) => layout.install(&config, cmd)?,
        }
        if self.agent == "codex" {
            return codex::enable_feature(home);
        }
        if self.agent == "antigravity-cli" {
            antigravity::install_line(home, &cmd.node)?;
        }
        Ok(None)
    }

    /// Removes our hooks. Gives back the file as it was, if nothing else changed since.
    pub fn uninstall(&self, home: &Path) -> io::Result<()> {
        if let Some(other) = self.other() {
            other.uninstall(home)?;
        }
        let config = Config::read(&self.file_in(home))?;
        match &self.shape {
            Shape::Json { at, .. } => json_uninstall(&config, at)?,
            Shape::Own(_) => {
                if config.before.is_some() {
                    config.remove()?;
                }
            }
            Shape::Folder { beside, .. } => {
                let plugin = self.plugin_in(home);
                if !plugin.join(PLUGIN_MARKER).is_file() {
                    return Ok(());
                }
                self.own_plugin(home)?;
                // What loads it first, and what says it is ours last.
                let mut names: Vec<&str> = beside().iter().map(|(name, _)| *name).rev().collect();
                names.insert(1, "hooks/hooks.json");
                for name in names {
                    let path = plugin.join(name);
                    Config::read(&path)?.remove()?;
                    // Only when nothing else is left in it.
                    let _ = path.parent().map(fs::remove_dir);
                }
            }
            Shape::KiroCrew => kirocrew::uninstall(&self.file_in(home))?,
            Shape::Toml(layout) => layout.uninstall(&config)?,
        }
        if self.agent == "codex" {
            codex::restore_feature(home)?;
        }
        if self.agent == "antigravity-cli" {
            antigravity::uninstall_line(home)?;
        }
        Ok(())
    }
}

/// Whether a permission hook that is not ours is in one of the files Copilot reads.
fn copilot_asks_elsewhere(home: &Path) -> bool {
    let copilot = home.join(".copilot");
    let hooks = fs::read_dir(copilot.join("hooks")).into_iter().flatten();
    let files = hooks
        .flatten()
        .map(|item| item.path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "json"));
    files.chain([copilot.join("settings.json")]).any(|path| {
        let root = Config::read(&path).and_then(|config| parse_object(&config));
        root.is_ok_and(|root| {
            let hooks = root.get("hooks").and_then(|hooks| hooks.get(COPILOT_ASKS));
            let hooks = hooks.and_then(Value::as_array);
            hooks.is_some_and(|hooks| hooks.iter().any(|hook| !is_ours(hook)))
        })
    })
}

/// Our scripts, where they stay when the app moves.
pub fn script_path(home: &Path) -> PathBuf {
    home.join(".clawd-native/hooks").join(SCRIPT_NAME)
}

/// Writes the scripts or brings them up to date.
pub fn write_scripts(home: &Path) -> io::Result<PathBuf> {
    let folder = home.join(".clawd-native/hooks");
    fs::create_dir_all(&folder)?;
    for (name, text) in SCRIPTS {
        let path = folder.join(name);
        if fs::read(&path).is_ok_and(|bytes| bytes == text.as_bytes()) {
            continue;
        }
        // A hook can start at any moment.
        let draft = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&draft, text)?;
        fs::rename(&draft, &path)?;
    }
    Ok(script_path(home))
}

pub(crate) fn runs_ours(command: &str) -> bool {
    command.contains(SCRIPT_NAME) || decoded(command).is_some_and(|it| it.contains(SCRIPT_NAME))
}

/// Whether a value anywhere inside runs our script or calls our address.
pub(crate) fn is_ours(value: &Value) -> bool {
    match value {
        Value::String(text) => runs_ours(text) || text == PERMISSION_URL,
        Value::Array(items) => items.iter().any(is_ours),
        Value::Object(map) => map.values().any(is_ours),
        _ => false,
    }
}

pub(crate) fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

pub(crate) fn parse_object(config: &Config) -> io::Result<Map<String, Value>> {
    if config.before.is_none() {
        return Ok(Map::new());
    }
    let text = config.text()?;
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    match serde_json::from_str(text) {
        Ok(Value::Object(root)) => Ok(root),
        Ok(_) => Err(invalid("not a JSON object".into())),
        Err(error) => Err(invalid(format!("not JSON: {error}"))),
    }
}

/// The object at `at`, made if missing. Fails on anything that is not an object.
fn events_at<'a>(
    root: &'a mut Map<String, Value>,
    at: &[&str],
    create: bool,
) -> io::Result<Option<&'a mut Map<String, Value>>> {
    let mut here = root;
    for key in at {
        if !here.contains_key(*key) {
            if !create {
                return Ok(None);
            }
            here.insert((*key).into(), json!({}));
        }
        here = match here.get_mut(*key) {
            Some(Value::Object(map)) => map,
            _ => return Err(invalid(format!("\"{}\" is not an object", at.join(".")))),
        };
    }
    Ok(Some(here))
}

fn check_lists(events: &Map<String, Value>) -> io::Result<()> {
    if let Some((event, _)) = events
        .iter()
        .find(|(_, list)| !list.is_array() && !list.is_boolean())
    {
        return Err(invalid(format!("\"{event}\" is not a list")));
    }
    Ok(())
}

fn json_status(
    config: &Config,
    at: &[&str],
    wanted: &[&str],
    entry: impl Fn(&str) -> Value,
) -> io::Result<Status> {
    let mut root = parse_object(config)?;
    let Some(events) = events_at(&mut root, at, false)? else {
        return Ok(Status::Missing);
    };
    check_lists(events)?;
    let ours = |event: &str| -> Vec<Value> {
        let list = events.get(event).and_then(Value::as_array);
        list.into_iter()
            .flatten()
            .filter(|item| is_ours(item))
            .cloned()
            .collect()
    };
    let any = events.keys().any(|event| !ours(event).is_empty());
    if !any {
        return Ok(Status::Missing);
    }
    let exact = wanted.iter().all(|event| ours(event) == [entry(event)])
        && events
            .keys()
            .all(|event| wanted.contains(&event.as_str()) || ours(event).is_empty());
    Ok(if exact {
        Status::Installed
    } else {
        Status::Partial
    })
}

fn json_install(
    config: &Config,
    at: &[&str],
    wanted: &[&str],
    entry: impl Fn(&str) -> Value,
    setup: fn(&mut Map<String, Value>),
) -> io::Result<()> {
    let mut root = parse_object(config)?;
    let before = root.clone();
    let events = events_at(&mut root, at, true)?.expect("made");
    check_lists(events)?;
    for list in events.values_mut().filter_map(Value::as_array_mut) {
        list.retain(|item| !is_ours(item));
    }
    events.retain(|_, list| list.as_array().is_none_or(|list| !list.is_empty()));
    for event in wanted {
        let list = events.entry(*event).or_insert_with(|| json!([]));
        if let Some(list) = list.as_array_mut() {
            list.push(entry(event));
        }
    }
    setup(&mut root);
    if root == before && config.before.is_some() {
        return Ok(());
    }
    if !has_ours_anywhere(&before) {
        config.back_up()?;
    }
    config.replace(pretty(&Value::Object(root)).as_bytes())
}

fn has_ours_anywhere(root: &Map<String, Value>) -> bool {
    root.values().any(is_ours)
}

fn json_uninstall(config: &Config, at: &[&str]) -> io::Result<()> {
    let mut root = parse_object(config)?;
    if !has_ours_anywhere(&root) {
        return Ok(());
    }
    if let Some(events) = events_at(&mut root, at, false)? {
        check_lists(events)?;
        for list in events.values_mut().filter_map(Value::as_array_mut) {
            list.retain(|item| !is_ours(item));
        }
        events.retain(|_, list| list.as_array().is_none_or(|list| !list.is_empty()));
    }
    tidy(&mut root, at);
    let backup_path = config.backup_path();
    let backup = fs::read(&backup_path).ok();
    let backup_root = backup.as_deref().and_then(|bytes| {
        let old = Config {
            path: backup_path.clone(),
            before: Some(bytes.to_vec()),
        };
        let mut old = parse_object(&old).ok()?;
        tidy(&mut old, at);
        Some(old)
    });
    match (&backup, backup_root) {
        (Some(bytes), Some(old)) if same_but_switches(&old, &root) => config.replace(bytes)?,
        // We made the file.
        (None, _) if same_but_switches(&Map::new(), &root) => config.remove()?,
        _ => config.replace(pretty(&Value::Object(root)).as_bytes())?,
    }
    if backup.is_some() {
        fs::remove_file(backup_path)?;
    }
    Ok(())
}

/// Equal, leaving aside what `setup` turns on (`version`, `hooks.enabled`).
fn same_but_switches(old: &Map<String, Value>, new: &Map<String, Value>) -> bool {
    let strip = |root: &Map<String, Value>| {
        let mut root = root.clone();
        if !old.contains_key("version") {
            root.remove("version");
        }
        if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut)
            && old
                .get("hooks")
                .and_then(|hooks| hooks.get("enabled"))
                .is_none()
        {
            hooks.remove("enabled");
        }
        tidy(&mut root, &["hooks"]);
        root
    };
    strip(old) == strip(new)
}

/// Drops empty containers on the way to `at`.
fn tidy(root: &mut Map<String, Value>, at: &[&str]) {
    let Some((first, rest)) = at.split_first() else {
        return;
    };
    if let Some(Value::Object(inner)) = root.get_mut(*first) {
        tidy(inner, rest);
        if inner.is_empty() {
            root.remove(*first);
        }
    }
}

fn own_status(config: &Config, wanted: &Value) -> Status {
    match &config.before {
        None => Status::Missing,
        Some(bytes) if *bytes == pretty(wanted).as_bytes() => Status::Installed,
        Some(_) => Status::Partial,
    }
}
