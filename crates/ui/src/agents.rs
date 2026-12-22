//! A card for each agent other than Claude Code on the *AI Coding Tools* tab, as the original's
//! `src/settings-tab-agents.js`: how it is connected, whether the pet follows it, and the
//! switches its capabilities allow. Each switch is a flag of the agent's entry in `agents`.

use crate::tabs::switch;
use crate::{Command, Control, Row, Section, word};
use ::agents::registry::{self, Agent, Capability, Source};

fn row(label: &'static str, description: &'static str, control: Control) -> Row {
    Row {
        label,
        description: word(description),
        control,
        shows_when: vec![],
        enabled_when: vec![],
    }
}

fn flag(agent: &'static str, flag: &'static str) -> Control {
    Control::AgentSwitch { agent, flag }
}

fn card(agent: &'static Agent) -> Section {
    let id = agent.id.as_str();
    let receives = match agent.source {
        Source::Hook => "agentStatusReceivesHook",
        Source::HookAndLog if id == "codex" => "agentStatusReceivesHook",
        Source::HookAndLog => "agentStatusReceivesLogPoll",
        Source::Plugin => "agentStatusReceivesPlugin",
        Source::Extension => "agentStatusReceivesExtension",
    };
    let mut rows = vec![
        row(
            "agentIntegrationInstall",
            receives,
            Control::Button {
                command: Command::Connect(id),
                label: "agentIntegrationInstall",
            },
        ),
        row(
            "agentIntegrationUninstall",
            "agentIntegrationUninstallConfirm",
            Control::Button {
                command: Command::Disconnect(id),
                label: "agentIntegrationUninstall",
            },
        ),
        row("ownAgentFollow", "ownAgentFollowDesc", flag(id, "enabled")),
    ];
    if id == "codex" {
        rows.push(row(
            "rowCodexNativeNotificationSound",
            "rowCodexNativeNotificationSoundDesc",
            flag(id, "nativeNotificationSoundEnabled"),
        ));
        rows.push(row(
            "rowStartWithCodex",
            "rowStartWithCodexDesc",
            switch("autoStartWithCodex"),
        ));
        rows.push(row(
            "rowCodexHookHealthNotify",
            "rowCodexHookHealthNotifyDesc",
            switch("codexHookHealthNotifyEnabled"),
        ));
    }
    if agent.can(Capability::ApprovalReminder) {
        rows.push(row(
            "rowKiroReminder",
            "rowKiroReminderDesc",
            flag(id, "permissionsEnabled"),
        ));
    } else if agent.can(Capability::PermissionApproval) || agent.can(Capability::InteractiveBubble)
    {
        rows.push(row(
            "rowAgentPermissions",
            "rowAgentPermissionsDesc",
            flag(id, "permissionsEnabled"),
        ));
    }
    if agent.can(Capability::NotificationHook) {
        rows.push(row(
            "rowAgentIdleAlerts",
            "rowAgentIdleAlertsDesc",
            flag(id, "notificationHookEnabled"),
        ));
    }
    Section {
        title: Some(agent.name.as_str()),
        rows,
    }
}

/// The cards, in the original's order. Claude Code has its own section.
pub(crate) fn sections() -> Vec<Section> {
    registry::all()
        .iter()
        .filter(|agent| agent.id != "claude-code")
        .map(card)
        .collect()
}
