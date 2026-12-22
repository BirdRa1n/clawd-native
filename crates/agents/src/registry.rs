//! The agents the pet knows, as the original's `agents/registry.js` lists them. The table is
//! `registry.json`, written by `tools/record-agents.cjs`; nothing here is typed by hand.

use serde_json::Value;
use std::sync::LazyLock;

/// How the agent tells what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Runs a command for each event.
    Hook,
    /// Hooks, and a log the app reads for what they miss.
    HookAndLog,
    /// A plugin inside the agent posts the events.
    Plugin,
    /// An extension inside the agent posts the events.
    Extension,
}

/// What an agent can do, as the original's `capabilities`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    HttpHook,
    PermissionApproval,
    MobilePermissionObservation,
    NotificationHook,
    SessionEnd,
    Subagent,
    InteractiveBubble,
    TerminalWaitReminder,
    CustomPermissionUrl,
    ApprovalReminder,
}

impl Capability {
    fn key(self) -> &'static str {
        match self {
            Self::HttpHook => "httpHook",
            Self::PermissionApproval => "permissionApproval",
            Self::MobilePermissionObservation => "mobilePermissionObservation",
            Self::NotificationHook => "notificationHook",
            Self::SessionEnd => "sessionEnd",
            Self::Subagent => "subagent",
            Self::InteractiveBubble => "interactiveBubble",
            Self::TerminalWaitReminder => "terminalWaitReminder",
            Self::CustomPermissionUrl => "customPermissionUrl",
            Self::ApprovalReminder => "approvalReminder",
        }
    }
}

#[derive(Debug)]
pub struct Agent {
    pub id: String,
    pub name: String,
    /// `work` for office assistants; none for coding tools.
    pub category: Option<String>,
    /// On macOS.
    pub process_names: Vec<String>,
    pub source: Source,
    /// The original's name for the file format its installer writes.
    pub config_format: Option<String>,
    /// Event → state, in the original's order. `codex-turn-end` is decided by the turn.
    pub event_map: Vec<(String, String)>,
    /// Log record → state; `None` is a record that changes nothing.
    pub log_event_map: Vec<(String, Option<String>)>,
    capabilities: Vec<(String, bool)>,
}

impl Agent {
    pub fn state_for(&self, event: &str) -> Option<&str> {
        let found = self.event_map.iter().find(|(name, _)| name == event);
        found.map(|(_, state)| state.as_str())
    }

    pub fn log_state_for(&self, record: &str) -> Option<Option<&str>> {
        let found = self.log_event_map.iter().find(|(name, _)| name == record);
        found.map(|(_, state)| state.as_deref())
    }

    pub fn can(&self, capability: Capability) -> bool {
        let key = capability.key();
        self.capabilities
            .iter()
            .any(|(name, on)| name == key && *on)
    }
}

static AGENTS: LazyLock<Vec<Agent>> = LazyLock::new(|| {
    let table: Value = serde_json::from_str(include_str!("registry.json")).expect("registry.json");
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let texts = |value: &Value| {
        let list = value.as_array().into_iter().flatten();
        list.filter_map(text).collect()
    };
    let pairs = |value: &Value| -> Vec<(String, Value)> {
        let map = value.as_object().into_iter().flatten();
        map.map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    };
    let agents = table["agents"].as_array().expect("agents");
    agents
        .iter()
        .map(|agent| Agent {
            id: text(&agent["id"]).expect("id"),
            name: text(&agent["name"]).expect("name"),
            category: text(&agent["category"]),
            process_names: texts(&agent["process_names"]),
            source: match agent["event_source"].as_str() {
                Some("hook+log-poll") => Source::HookAndLog,
                Some("plugin-event") => Source::Plugin,
                Some("extension") => Source::Extension,
                _ => Source::Hook,
            },
            config_format: text(&agent["config_format"]),
            event_map: pairs(&agent["event_map"])
                .into_iter()
                .filter_map(|(event, state)| Some((event, text(&state)?)))
                .collect(),
            log_event_map: pairs(&agent["log_event_map"])
                .into_iter()
                .map(|(record, state)| (record, text(&state)))
                .collect(),
            capabilities: pairs(&agent["capabilities"])
                .into_iter()
                .map(|(name, on)| (name, on.as_bool() == Some(true)))
                .collect(),
        })
        .collect()
});

/// Every agent, in the original's order.
pub fn all() -> &'static [Agent] {
    &AGENTS
}

pub fn find(id: &str) -> Option<&'static Agent> {
    AGENTS.iter().find(|agent| agent.id == id)
}
