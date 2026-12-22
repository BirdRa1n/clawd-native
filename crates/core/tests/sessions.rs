use clawd_core::{Event, Machine, Rules, State};

fn machine() -> Machine {
    Machine::new(Rules::default(), 0)
}

fn event(session: &str, name: &str, state: State) -> Event {
    Event::new("claude-code", session, name, state)
}

fn tool(session: &str, name: &str, prompt: &str, tool_use: &str) -> Event {
    Event {
        prompt: Some(prompt.into()),
        tool_use: Some(tool_use.into()),
        tool: Some("Bash".into()),
        ..event(session, name, State::Working)
    }
}

#[test]
fn late_event_after_end_is_ignored() {
    let mut machine = machine();
    machine.on_event(tool("a", "PreToolUse", "p", "t"), 0);
    machine.on_event(event("a", "SessionEnd", State::Sleeping), 5_000);
    assert_eq!(
        machine.on_event(tool("a", "PostToolUse", "p", "t"), 5_100),
        None
    );
    assert!(machine.snapshot().sessions.is_empty(), "no ghost session");
}

#[test]
fn duplicate_event_changes_nothing() {
    let mut machine = machine();
    let stop = || event("a", "Stop", State::Attention);
    machine.on_event(event("a", "UserPromptSubmit", State::Thinking), 0);
    assert!(machine.on_event(stop(), 3_000).is_some());
    machine.tick(7_000);
    assert_eq!(machine.on_event(stop(), 8_000), None, "celebrated once");
}

#[test]
fn headless_work_is_invisible() {
    let mut machine = machine();
    let headless = |name, state| Event {
        headless: true,
        ..event("a", name, state)
    };
    assert_eq!(
        machine.on_event(headless("UserPromptSubmit", State::Thinking), 0),
        None
    );
    assert_eq!(
        machine.on_event(headless("PreToolUse", State::Working), 1_000),
        None
    );
}

#[test]
fn a_subagent_ending_does_not_end_the_session() {
    let mut machine = machine();
    machine.on_event(event("a", "PreToolUse", State::Working), 0);
    let end = Event {
        subagent: Some("s".into()),
        ..event("a", "SessionEnd", State::Sleeping)
    };
    machine.on_event(end, 1_000);
    assert_eq!(machine.snapshot().sessions.len(), 1);
}

#[test]
fn a_batch_that_overtakes_its_tools_still_counts() {
    let mut machine = machine();
    let prompt = Event {
        prompt: Some("p".into()),
        ..event("a", "UserPromptSubmit", State::Thinking)
    };
    machine.on_event(prompt, 0);
    let batch = Event {
        prompt: Some("p".into()),
        batch: vec!["t".into()],
        ..event("a", "PostToolBatch", State::Thinking)
    };
    machine.on_event(batch, 1_000);
    machine.on_event(tool("a", "PreToolUse", "p", "t"), 1_050);
    assert_eq!(machine.snapshot().sessions[0].state, State::Thinking);
    // The next tool is a new start, not blocked by the first one.
    machine.on_event(tool("a", "PreToolUse", "p", "t2"), 3_000);
    assert_eq!(machine.snapshot().sessions[0].state, State::Executing);
}

#[test]
fn a_question_is_not_execution() {
    let mut machine = machine();
    let prompt = Event {
        prompt: Some("p".into()),
        ..event("a", "UserPromptSubmit", State::Thinking)
    };
    machine.on_event(prompt, 0);
    let question = Event {
        tool: Some("AskUserQuestion".into()),
        ..tool("a", "PreToolUse", "p", "t")
    };
    machine.on_event(question, 2_000);
    assert_eq!(machine.snapshot().sessions[0].state, State::Working);
}

#[test]
fn the_oldest_session_makes_room() {
    let mut machine = machine();
    for index in 0..25 {
        machine.on_event(
            event(&format!("s{index}"), "PreToolUse", State::Working),
            index * 10,
        );
    }
    let sessions = machine.snapshot().sessions;
    assert_eq!(sessions.len(), 20);
    assert!(sessions.iter().all(|session| session.id != "s0"));
    assert!(sessions.iter().any(|session| session.id == "s24"));
}

#[test]
fn forgetting_an_old_session_does_not_wake_the_pet() {
    let mut machine = machine();
    machine.on_event(event("a", "SessionStart", State::Idle), 0);
    machine.tick(500_000);
    assert_eq!(machine.shown().state, State::Dozing);
    machine.tick(2_000_000);
    assert_eq!(machine.shown().state, State::Collapsing);
    assert!(machine.snapshot().sessions.is_empty());
    assert_eq!(machine.next_wake(), None, "nothing left to wait for");
}

#[test]
fn a_desktop_conversation_ends_by_age_even_with_a_live_process() {
    let mut machine = machine();
    let start = |session, desktop| Event {
        agent_pid: Some(1),
        source_pid: Some(2),
        desktop,
        ..event(session, "SessionStart", State::Idle)
    };
    machine.on_event(start("desktop", true), 0);
    machine.on_event(start("terminal", false), 0);
    machine.tick(601_000);
    let sessions = machine.snapshot().sessions;
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, "terminal");
}

#[test]
fn only_live_sessions_have_processes_to_watch() {
    let mut machine = machine();
    let start = Event {
        agent_pid: Some(1),
        source_pid: Some(2),
        ..event("a", "SessionStart", State::Idle)
    };
    machine.on_event(start, 0);
    assert_eq!(machine.pids().into_iter().collect::<Vec<_>>(), [1, 2]);
    machine.on_process_gone(1, 10);
    assert!(machine.pids().is_empty());
}

#[test]
fn the_snapshot_version_moves_with_its_content() {
    let mut machine = machine();
    let before = machine.snapshot().version;
    machine.on_event(event("a", "SessionStart", State::Idle), 0);
    let after = machine.snapshot().version;
    assert!(after > before);
    machine.on_cursor(10);
    assert_eq!(machine.snapshot().version, after);
}

#[test]
fn losing_the_terminal_after_the_limit_forgets_the_session_now() {
    let mut machine = machine();
    let start = Event {
        source_pid: Some(2),
        ..event("a", "SessionStart", State::Idle)
    };
    machine.on_event(start, 0);
    machine.tick(2_000_000);
    assert_eq!(
        machine.snapshot().sessions.len(),
        1,
        "the terminal is still open"
    );
    machine.on_event(event("b", "UserPromptSubmit", State::Thinking), 2_000_000);
    machine.on_process_gone(2, 2_000_100);
    assert_eq!(machine.snapshot().sessions.len(), 1);
    // Time does not run backwards: the new state keeps its full minimum.
    machine.on_event(event("b", "PreToolUse", State::Working), 2_000_200);
    assert_eq!(machine.shown().state, State::Thinking);
}

#[test]
fn nothing_late_revives_an_ended_session() {
    let prompt = |prompt: &str| Event {
        prompt: Some(prompt.into()),
        ..event("a", "UserPromptSubmit", State::Thinking)
    };
    let ended = || {
        let mut machine = machine();
        machine.on_event(prompt("p"), 0);
        machine.on_event(event("a", "SessionEnd", State::Sleeping), 5_000);
        machine
    };
    let late = [
        event("a", "Stop", State::Attention),
        event("a", "StopFailure", State::Error),
        event("a", "Notification", State::Notification),
        prompt("p"),
        tool("a", "PreToolUse", "p", "unseen"),
        Event {
            subagent: Some("s".into()),
            ..tool("a", "PreToolUse", "p", "unseen")
        },
    ];
    for late in late {
        let name = late.name.clone();
        let mut machine = ended();
        assert_eq!(machine.on_event(late, 5_100), None, "{name}");
        assert!(machine.snapshot().sessions.is_empty(), "{name}");
    }

    for again in [prompt("p2"), event("a", "SessionStart", State::Idle)] {
        let mut machine = ended();
        machine.on_event(again, 9_000);
        machine.on_event(tool("a", "PreToolUse", "p2", "t"), 9_500);
        assert_eq!(machine.snapshot().sessions.len(), 1, "resumed");
    }
}

#[test]
fn new_rules_keep_the_state() {
    let mut machine = machine();
    for session in ["a", "b"] {
        machine.on_event(
            Event::new("claude-code", session, "PreToolUse", State::Working),
            0,
        );
    }
    let before = machine.tick(5_000).unwrap_or(machine.shown());
    assert_eq!((before.state, before.tier), (State::Working, 2));

    let rules = Rules {
        working_tiers: vec![1],
        yawn_after: 10,
        ..Rules::default()
    };
    let after = machine.set_rules(rules, 5_000).unwrap();
    assert_eq!((after.state, after.tier), (State::Working, 1));
    let after = machine.set_rules(Rules::default(), 5_000).unwrap();
    assert_eq!(after.tier, 2, "the variants are counted again");
    assert_eq!(machine.snapshot().sessions.len(), 2);
}

#[test]
fn a_session_knows_where_to_focus() {
    use clawd_core::focus::Target;
    let mut machine = machine();
    let start = Event {
        agent_pid: Some(1),
        source_pid: Some(9),
        pid_chain: vec![1, 5, 9],
        tmux_socket: Some("/tmp/tmux-501/default".into()),
        tmux_client: Some("/dev/ttys004".into()),
        ..event("a", "SessionStart", State::Idle)
    };
    machine.on_event(start, 0);
    let want = Target::new(
        9,
        vec![1, 5, 9],
        Some("/tmp/tmux-501/default".into()),
        Some("/dev/ttys004".into()),
    );
    assert_eq!(machine.snapshot().sessions[0].focus, Some(want.clone()));
    // An event that found no processes leaves what was known.
    machine.on_event(event("a", "UserPromptSubmit", State::Thinking), 10);
    assert_eq!(machine.snapshot().sessions[0].focus, Some(want));
    // A new terminal replaces all of it.
    let moved = Event {
        source_pid: Some(20),
        pid_chain: vec![1, 20],
        ..event("a", "PreToolUse", State::Working)
    };
    machine.on_event(moved, 20);
    let focus = machine.snapshot().sessions[0].focus.clone().unwrap();
    assert_eq!((focus.source, focus.chain()), (20, &[1, 20][..]));
    assert_eq!(focus.tmux_socket, None);
    // Nothing to focus once the terminal is gone.
    machine.on_process_gone(20, 30);
    assert_eq!(machine.snapshot().sessions[0].focus, None);
}

#[test]
fn work_in_progress_keeps_the_mac_awake() {
    // As the original's `isSessionInProgress`: any state but idle and sleeping, never headless.
    let mut machine = machine();
    assert!(!machine.snapshot().in_progress());
    machine.on_event(event("a", "SessionStart", State::Idle), 0);
    assert!(!machine.snapshot().in_progress());
    machine.on_event(event("a", "UserPromptSubmit", State::Thinking), 10);
    assert!(machine.snapshot().in_progress());
    let headless = Event {
        headless: true,
        ..event("b", "PreToolUse", State::Working)
    };
    machine.on_event(event("a", "Stop", State::Attention), 20);
    machine.on_event(headless, 30);
    let busy: Vec<_> = (machine.snapshot().sessions.iter())
        .filter(|s| s.state != State::Idle && s.state != State::Sleeping)
        .map(|s| (s.id.clone(), s.headless))
        .collect();
    assert_eq!(
        machine.snapshot().in_progress(),
        busy.iter().any(|(_, headless)| !headless)
    );
}

#[test]
fn an_agent_shown_by_another_pet_does_not_move_this_one() {
    let mut machine = machine();
    let codex = |name: &str, state| Event::new("gemini-cli", "g", name, state);
    machine.on_event(codex("BeforeTool", State::Working), 0);
    assert_eq!(machine.shown().state, State::Working);
    // Given away while it works: this pet has nothing more to show.
    machine.set_elsewhere(vec!["gemini-cli".into()], 5_000);
    machine.tick(10_000);
    assert_eq!(machine.shown().state, State::Idle);
    machine.on_event(codex("AfterAgent", State::Attention), 11_000);
    machine.tick(12_000);
    assert_eq!(machine.shown().state, State::Idle, "no celebration here");
    assert_eq!(machine.snapshot().sessions.len(), 1, "still followed");
    // The others still move it, and it comes back when returned.
    machine.on_event(event("a", "UserPromptSubmit", State::Thinking), 13_000);
    assert_eq!(machine.shown().state, State::Thinking);
    machine.on_event(event("a", "SessionEnd", State::Sleeping), 20_000);
    machine.on_event(codex("BeforeTool", State::Working), 25_000);
    machine.set_elsewhere(Vec::new(), 30_000);
    machine.tick(35_000);
    assert_eq!(machine.shown().state, State::Working);
}
