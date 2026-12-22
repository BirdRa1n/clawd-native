//! What the Settings window changes in the machine: how long quiet sessions are kept, and
//! which agents are followed.

use clawd_core::{Event, Limits, Machine, Rules, State};

fn machine() -> Machine {
    let mut machine = Machine::new(Rules::default(), 0);
    for (agent, session) in [("claude-code", "a"), ("codex", "b")] {
        let event = Event::new(agent, session, "PreToolUse", State::Working);
        machine.on_event(event, 0);
    }
    machine
}

fn sessions(machine: &Machine) -> Vec<(String, State)> {
    let sessions = machine.snapshot().sessions.into_iter();
    sessions.map(|s| (s.id, s.state)).collect()
}

#[test]
fn new_limits_apply_to_the_sessions_there_are() {
    let mut machine = machine();
    let limits = Limits {
        idle: None,
        busy: 60_000,
        ..Limits::default()
    };
    machine.set_limits(limits, 1_000);
    machine.tick(60_000);
    assert!(sessions(&machine).iter().all(|(_, s)| *s == State::Working));
    machine.tick(60_001);
    assert!(sessions(&machine).iter().all(|(_, s)| *s == State::Idle));
    // Idle ones are kept until told otherwise.
    machine.tick(9_000_000);
    assert_eq!(sessions(&machine).len(), 2);
    let shown = machine.set_limits(Limits::default(), 9_000_000);
    assert_eq!(sessions(&machine).len(), 0, "{shown:?}");
}

#[test]
fn an_agent_no_longer_followed_leaves() {
    let mut machine = machine();
    let version = machine.version();
    machine.forget_agent("codex", 1_000);
    assert_eq!(sessions(&machine), [("a".into(), State::Working)]);
    assert!(machine.version() > version);
    assert_eq!(machine.shown().state, State::Working);
    machine.forget_agent("claude-code", 2_000);
    // The state shown before ends its shortest time first.
    machine.tick(20_000);
    assert_eq!(machine.shown().state, State::Idle);
}

#[test]
fn muted_idle_alerts_are_kept_but_not_shown() {
    for (muted, shown) in [(false, State::Notification), (true, State::Working)] {
        let mut machine = machine();
        let mut event = Event::new("claude-code", "a", "Notification", State::Notification);
        event.muted = muted;
        machine.on_event(event, 5_000);
        assert_eq!(machine.shown().state, shown);
        assert_eq!(sessions(&machine).len(), 2);
    }
}
