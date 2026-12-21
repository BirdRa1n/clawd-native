//! The agents table against the original's registry, recorded by `tools/record-agents.cjs`.

use agents::registry::{self, Capability, Source};

#[test]
fn has_the_originals_agents_in_order() {
    let ids: Vec<_> = registry::all()
        .iter()
        .map(|agent| agent.id.as_str())
        .collect();
    assert_eq!(ids.len(), 29);
    assert_eq!(ids[0], "claude-code");
    assert_eq!(ids[2], "codex");
    assert!(ids.contains(&"opencode") && ids.contains(&"minimax") && ids.contains(&"kiro-cli"));
}

#[test]
fn finds_by_id() {
    let codex = registry::find("codex").unwrap();
    assert_eq!(codex.name, "Codex CLI");
    assert_eq!(codex.source, Source::HookAndLog);
    assert_eq!(codex.process_names, ["codex"]);
    assert_eq!(codex.state_for("Stop"), Some("codex-turn-end"));
    assert_eq!(
        codex.log_state_for("event_msg:task_started"),
        Some(Some("thinking"))
    );
    // Known, but says nothing.
    assert_eq!(codex.log_state_for("event_msg:agent_message"), Some(None));
    assert_eq!(codex.log_state_for("nothing"), None);
    assert!(codex.can(Capability::PermissionApproval));
    assert!(registry::find("nobody").is_none());
}

#[test]
fn every_state_is_one_the_pet_knows() {
    for agent in registry::all() {
        for (event, state) in &agent.event_map {
            let known = state == "codex-turn-end" || clawd_core::State::from_name(state).is_some();
            assert!(known, "{} {event} -> {state}", agent.id);
        }
    }
}

#[test]
fn sources_and_formats() {
    let gemini = registry::find("gemini-cli").unwrap();
    assert_eq!(gemini.source, Source::Hook);
    assert_eq!(
        gemini.config_format.as_deref(),
        Some("gemini-settings-json")
    );
    assert!(!gemini.can(Capability::PermissionApproval));
    assert_eq!(registry::find("opencode").unwrap().source, Source::Plugin);
    assert_eq!(registry::find("pi").unwrap().source, Source::Extension);
    assert_eq!(
        registry::find("qoderwork").unwrap().category.as_deref(),
        Some("work")
    );
}
