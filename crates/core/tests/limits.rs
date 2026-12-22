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
        codex: Some(60_000),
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

#[test]
fn codex_and_opencode_think_for_longer_in_silence() {
    let busy_at = |agent: &str, codex: Option<u64>, at: u64| {
        let mut machine = Machine::new(Rules::default(), 0);
        let limits = Limits {
            codex,
            ..Limits::default()
        };
        machine.set_limits(limits, 0);
        machine.on_event(Event::new(agent, "a", "PreToolUse", State::Working), 0);
        machine.tick(at);
        sessions(&machine)[0].1 == State::Working
    };
    let default = Limits::default().codex;
    assert_eq!(default, Some(1_200_000));
    assert!(!busy_at("claude-code", default, 300_001));
    assert!(busy_at("codex", default, 1_200_000));
    assert!(!busy_at("codex", default, 1_200_001));
    assert!(!busy_at("codex", Some(60_000), 60_001));
    assert!(busy_at("codex", None, 90_000_000));
    assert!(busy_at("opencode", default, 1_200_000));
    assert!(!busy_at("opencode", default, 1_200_001));
}

#[test]
fn a_temporary_codex_chat_may_be_left_out() {
    use clawd_core::hud;
    let chat = |name: &str, state: State, temporary: bool| {
        let mut event = Event::new("codex", "side", name, state);
        event.temporary = Some(temporary);
        event
    };
    let shown = |machine: &Machine, done: bool, active: bool, waits: bool| {
        let sessions = machine.snapshot().sessions;
        let hide = hud::Temporary { done, active };
        !hud::without_temporary(hud::visible(&sessions), hide, |_| waits).is_empty()
    };
    let mut machine = Machine::new(Rules::default(), 0);
    machine.set_quiet_temporary(true, 0);
    machine.on_event(chat("UserPromptSubmit", State::Thinking, true), 0);
    assert_eq!(machine.shown().state, State::Idle);
    assert!(shown(&machine, true, false, false));
    assert!(!shown(&machine, false, true, false));
    // A request for the owner is never hidden.
    assert!(shown(&machine, false, true, true));
    machine.set_quiet_temporary(false, 1);
    assert_eq!(machine.shown().state, State::Thinking);
    machine.set_quiet_temporary(true, 2);
    // An event that does not say keeps what was known.
    machine.on_event(
        Event::new("codex", "side", "PostToolUseFailure", State::Working),
        3,
    );
    assert!(shown(&machine, false, true, false));

    let mut machine = Machine::new(Rules::default(), 0);
    machine.on_event(chat("UserPromptSubmit", State::Thinking, true), 0);
    let mut stop = chat("Stop", State::Attention, true);
    stop.final_text = true;
    machine.on_event(stop, 1);
    machine.tick(10_000);
    assert!(!shown(&machine, true, false, false));
    assert!(shown(&machine, false, true, false));
    // It has a record after all.
    machine.on_event(chat("Stop", State::Attention, false), 11_000);
    assert!(shown(&machine, true, true, false));
}

#[test]
fn a_session_with_no_program_leaves_sooner_only_if_asked() {
    for (detached, left) in [(Some(30_000), 0), (None, 1)] {
        let mut machine = Machine::new(Rules::default(), 0);
        let mut event = Event::new("claude-code", "a", "Stop", State::Attention);
        event.source_pid = Some(7);
        machine.on_event(event, 0);
        machine.on_process_gone(7, 1_000);
        let limits = Limits {
            detached,
            ..Limits::default()
        };
        machine.set_limits(limits, 1_000);
        machine.tick(60_000);
        assert_eq!(sessions(&machine).len(), left, "{detached:?}");
    }
}
