//! The other AI coding tools: their hooks or plugins installed, repaired and removed on the
//! user's request, Codex's session logs read for what its hooks miss, the registered custom
//! applications handed to the server, and Doctor. Nothing is installed unless the user asks.

use agents::codex_log::{self, HookFence, Log, LogEvent, Reader};
use agents::install::{self, Command, Status};
use agents::kiro_log::{self, Record};
use agents::{node, plugins, registry, search_folders};
use clawd_core::{Event, State};
use doctor::connection::{self, Heard};
use remote::relay::Told;
use serde_json::{Map, Value};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

/// Codex sessions whose hooks were heard lately: their log says nothing the hooks said.
static FENCE: LazyLock<Mutex<HookFence>> = LazyLock::new(Mutex::default);

/// An agent the user has, and how it is connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub status: Status,
}

/// The agents installed on this Mac, with their status. Reads a few small files.
pub fn tools(home: &Path, node: Option<&Path>) -> Vec<Tool> {
    let name = |id: &str| registry::find(id).map_or("", |agent| agent.name.as_str());
    let command = |agent| Command {
        node: node.map(Path::to_path_buf).unwrap_or_default(),
        script: install::script_path(home),
        agent,
    };
    let hooks = install::INTEGRATIONS.iter().map(|integration| Tool {
        id: integration.agent,
        name: name(integration.agent),
        status: integration.status(home, &command(integration.agent)),
    });
    let plugins = plugins::PLUGINS.iter().map(|plugin| Tool {
        id: plugin.agent,
        name: name(plugin.agent),
        status: plugin.status(home),
    });
    let mut found: Vec<Tool> = hooks
        .chain(plugins)
        .filter(|tool| tool.status != Status::NoAgent)
        .collect();
    found.sort_by_key(|tool| tool.name.to_lowercase());
    found
}

/// The Node.js the hooks run with. Slow: it may run programs.
pub fn find_node(home: &Path) -> Option<PathBuf> {
    node::find(home, &search_folders(home))
}

/// Installs or repairs an agent's hooks or plugin. Returns a warning to show, if any. Slow.
pub fn connect(home: &Path, agent: &str) -> io::Result<Option<String>> {
    if let Some(plugin) = plugins::find(agent) {
        plugin.install(home)?;
        return Ok(None);
    }
    let integration = install::find(agent)
        .ok_or_else(|| io::Error::other(format!("{agent} cannot be connected yet")))?;
    let node = find_node(home)
        .ok_or_else(|| io::Error::other("Node.js was not found; the hooks need it to run"))?;
    let script = install::write_scripts(home)?;
    integration.install(
        home,
        &Command {
            node,
            script,
            agent: integration.agent,
        },
    )
}

/// Removes them, giving back the agent's files as they were where nothing else changed.
pub fn disconnect(home: &Path, agent: &str) -> io::Result<()> {
    if let Some(plugin) = plugins::find(agent) {
        return plugin.uninstall(home);
    }
    match install::find(agent) {
        Some(integration) => integration.uninstall(home),
        None => Ok(()),
    }
}

/// Takes our hooks and plugins out of every tool, Claude Code first. `tell` gets the name of
/// each before it. Gives back what failed. Slow: some remove their plugins themselves.
pub fn disconnect_all(places: &crate::hooks::Places, tell: impl Fn(&str)) -> Vec<String> {
    let mut problems = Vec::new();
    tell("Claude Code");
    if let Err(error) = agents::claude::uninstall(&places.claude) {
        problems.push(format!("Claude Code: {error}"));
    }
    for tool in tools(&places.home, None) {
        if matches!(tool.status, Status::Installed | Status::Partial) {
            tell(tool.name);
            if let Err(error) = disconnect(&places.home, tool.id) {
                problems.push(format!("{}: {error}", tool.name));
            }
        }
    }
    problems
}

/// The registered programs, by id and name, for the server's threads.
static CUSTOM: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub fn set_custom(programs: &[agents::custom::Application]) {
    let names = programs.iter().map(|it| (it.id.clone(), it.name.clone()));
    *CUSTOM.lock().unwrap_or_else(|poison| poison.into_inner()) = names.collect();
}

pub fn custom_name(agent: &str) -> Option<String> {
    let custom = CUSTOM.lock().unwrap_or_else(|poison| poison.into_inner());
    let found = custom.iter().find(|(id, _)| id == agent)?;
    Some(found.1.clone())
}

/// Whether the user follows this agent: a missing flag is on, as the original.
pub fn follows(agents: &Value, agent: &str) -> bool {
    agents[agent]["enabled"].as_bool() != Some(false)
}

/// The settings' `agents`, for the server's threads.
static AGENTS: Mutex<Value> = Mutex::new(Value::Null);

pub fn set_agents(agents: Value) {
    *AGENTS.lock().unwrap_or_else(|poison| poison.into_inner()) = agents;
}

/// Whether the user follows this agent now.
pub fn is_followed(agent: &str) -> bool {
    follows(
        &AGENTS.lock().unwrap_or_else(|poison| poison.into_inner()),
        agent,
    )
}

/// Whether this agent's requests get a bubble: a missing flag is on.
pub fn asks_here(agent: &str) -> bool {
    let agents = AGENTS.lock().unwrap_or_else(|poison| poison.into_inner());
    follows(&agents, agent) && agents[agent]["permissionsEnabled"].as_bool() != Some(false)
}

/// Whether the pet reacts when this agent waits for the user: a missing flag is on.
pub fn alerts(agent: &str) -> bool {
    let agents = AGENTS.lock().unwrap_or_else(|poison| poison.into_inner());
    agents[agent]["notificationHookEnabled"].as_bool() != Some(false)
}

/// A hook event was heard: for Codex, its log is quiet about what the hooks tell.
pub fn heard(event: &Event) {
    if event.agent == "codex"
        && let Ok(mut fence) = FENCE.lock()
    {
        fence.heard(&event.session, SystemTime::now());
    }
}

pub fn to_event(log: &LogEvent) -> Option<Event> {
    let state = State::from_name(&log.state)?;
    let mut event = Event::new("codex", &log.session, &log.record, state);
    event.folder.clone_from(&log.folder);
    event.cwd.clone_from(&log.cwd);
    event.subagent_session = log.helper;
    event.headless = log.helper;
    Some(event)
}

/// An event that its hooks told already is only its details.
fn beside_hooks(log: Log, now: SystemTime) -> Log {
    match log {
        Log::Event(event) if FENCE.lock().is_ok_and(|fence| fence.covers(&event, now)) => {
            Log::Details {
                session: event.session,
                details: event.details,
            }
        }
        other => other,
    }
}

/// What Codex's logs on another computer say, by the name the app has for its sessions there.
fn there(log: Log, profile: &str, label: &str) -> Log {
    let name = |session: String| format!("ssh:{profile}:{session}");
    let place = |folder: Option<String>| match folder {
        Some(folder) => Some(format!("{folder} · {label}")),
        None => Some(label.to_owned()),
    };
    // Who writes there is not known for certain, so no rule of one session is offered.
    let details = |details: codex_log::Details| codex_log::Details {
        cli: false,
        ..details
    };
    match log {
        Log::Event(event) => Log::Event(LogEvent {
            session: name(event.session),
            folder: place(event.folder),
            cwd: None,
            details: details(event.details),
            ..event
        }),
        Log::Details {
            session,
            details: of,
        } => Log::Details {
            session: name(session),
            details: details(of),
        },
        Log::Question {
            session,
            call,
            questions,
            folder,
            details: of,
            ..
        } => Log::Question {
            session: name(session),
            call,
            questions,
            folder: place(folder),
            cwd: None,
            details: details(of),
        },
        Log::Answered { session, call } => Log::Answered {
            session: name(session),
            call,
        },
        Log::Child {
            parent,
            child,
            turn,
            phase,
        } => Log::Child {
            parent: name(parent),
            child: name(child),
            turn,
            phase,
        },
        limits @ Log::Limits { .. } => limits,
    }
}

/// Reads what our program on another computer tells of Codex's logs there.
pub fn remote_codex_log(
    profile: String,
    label: String,
    deliver: impl Fn(Log) + Send + Sync + 'static,
) -> impl Fn(Told) + Send + Sync + 'static {
    let reader = std::sync::Mutex::new(None);
    let at = |ms: u64| SystemTime::UNIX_EPOCH + std::time::Duration::from_millis(ms);
    move |told| {
        let Ok(mut reader) = reader.lock() else {
            return;
        };
        let logs = match told {
            // By the clock there: its lines are.
            Told::Hello { now_ms } => {
                *reader = Some(Reader::new(std::path::PathBuf::new(), at(now_ms)));
                return;
            }
            Told::Names(names) => match reader.as_mut() {
                Some(reader) => reader.feed_names(names),
                None => return,
            },
            Told::Log {
                file,
                first,
                last,
                now_ms,
                lines,
            } => match reader.as_mut() {
                Some(reader) => {
                    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                    reader.feed(&file, &lines, (first, last), at(now_ms))
                }
                None => return,
            },
        };
        if !is_followed("codex") {
            return;
        }
        for log in codex_log::newest(logs) {
            deliver(beside_hooks(
                there(log, &profile, &label),
                SystemTime::now(),
            ));
        }
    }
}

/// Reads Codex's logs on a thread of its own while Codex is installed, and hands `deliver` what
/// they say. An event its hooks told already is only its details. `follows` is asked before each look.
pub fn follow_codex_log(
    home: &Path,
    follows: impl Fn() -> bool + Send + 'static,
    deliver: impl Fn(Log) + Send + 'static,
) {
    let codex = agents::codex::home(home);
    if !codex.is_dir() {
        return;
    }
    let mut reader = Reader::new(codex.join("sessions"), SystemTime::now());
    let spawned = std::thread::Builder::new()
        .name("codex-log".into())
        .spawn(move || {
            loop {
                std::thread::sleep(codex_log::POLL);
                if !follows() {
                    continue;
                }
                let now = SystemTime::now();
                for log in codex_log::newest(reader.poll(now)) {
                    deliver(beside_hooks(log, now));
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("codex log: {error}");
    }
}

/// Reads the conversations of Kiro IDE on a thread of its own while it is installed and the owner
/// wants its reminders, and hands over what it waits for, by conversation.
pub fn follow_kiro_log(home: &Path, deliver: impl Fn(String, Record) + Send + 'static) {
    let folder = home.join(".kiro");
    if !folder.is_dir() {
        return;
    }
    let work = move || {
        let mut reader: Option<kiro_log::Reader> = None;
        let mut waiting = std::collections::BTreeSet::new();
        loop {
            std::thread::sleep(kiro_log::POLL);
            if !asks_here("kiro-desktop") {
                reader = None;
                for session in std::mem::take(&mut waiting) {
                    deliver(session, Record::Lost);
                }
                continue;
            }
            let now = SystemTime::now();
            let reader =
                reader.get_or_insert_with(|| kiro_log::Reader::new(folder.join("sessions"), now));
            for (session, record) in reader.poll(now) {
                if matches!(record, Record::Asked(_)) {
                    waiting.insert(session.clone());
                }
                deliver(session, record);
            }
        }
    };
    let spawned = std::thread::Builder::new()
        .name("kiro-log".into())
        .spawn(work);
    if let Err(error) = spawned {
        eprintln!("kiro log: {error}");
    }
}

/// Leaves this program's path where Codex's hook looks for what to open, or takes it away.
pub fn let_codex_start(home: &Path, wanted: bool) -> std::io::Result<()> {
    let file = home.join(".clawd-native/codex-start");
    if wanted {
        let program = std::env::current_exe()?;
        return std::fs::write(file, program.to_string_lossy().as_bytes());
    }
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// What the tools sent while the Doctor listens; `None` while it does not.
static HEARD: Mutex<Option<Vec<Heard>>> = Mutex::new(None);

/// An event or a request came, wanted or not.
pub fn note_arrival(agent: &str) {
    if let Ok(mut heard) = HEARD.lock()
        && let Some(heard) = heard.as_mut()
    {
        heard.push(Heard {
            agent: agent.into(),
            followed: is_followed(agent),
        });
    }
}

/// The Doctor's connection test. Takes as long as it listens.
pub fn test_connection(
    home: &Path,
    settings: &Map<String, Value>,
    portuguese: bool,
) -> connection::Outcome {
    let start = SystemTime::now();
    let swap = |to| {
        HEARD
            .lock()
            .map(|mut heard| std::mem::replace(&mut *heard, to))
    };
    let _ = swap(Some(Vec::new()));
    std::thread::sleep(connection::LISTEN);
    let heard = swap(None).ok().flatten().unwrap_or_default();
    let wrote = heard.is_empty() && connection::codex_wrote(home, start);
    let problem = wrote.then(|| doctor::codex_problem(home, settings, find_node(home)));
    connection::evaluate(&heard, wrote, problem.flatten(), portuguese)
}

/// Doctor's report, for the user to read and copy. Slow.
pub fn doctor_report(
    home: &Path,
    settings: &Map<String, Value>,
    port: Option<u16>,
    (do_not_disturb, portuguese): (bool, bool),
    theme_problem: Option<String>,
    computers: Vec<(String, String, bool)>,
    feishu: doctor::Feishu,
) -> doctor::Report {
    let runtime = std::fs::read_to_string(home.join(".clawd-native/runtime.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(|runtime| runtime["app"] == "clawd-native");
    let runtime_port = runtime
        .as_ref()
        .and_then(|runtime| runtime["port"].as_u64())
        .and_then(|port| u16::try_from(port).ok());
    let owner_alive = runtime
        .as_ref()
        .and_then(|runtime| runtime["ownerPid"].as_u64())
        .is_some_and(|pid| pid == u64::from(std::process::id()));
    doctor::run(&doctor::Input {
        home,
        settings,
        settings_unreadable: false,
        server: doctor::Server {
            port,
            runtime_port,
            runtime_owner_alive: owner_alive,
        },
        node: find_node(home),
        do_not_disturb,
        theme_problem,
        computers,
        feishu,
        portuguese,
    })
}
