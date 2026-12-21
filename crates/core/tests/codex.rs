//! Codex turns against the original's `resolveCodexOfficialHookState`, recorded by
//! `tools/record-codex-turns.cjs`, and the pet's answer to them.

use clawd_core::codex::{CodexTurns, Turn};
use clawd_core::{Event, Machine, Rules, State};
use serde_json::Value;

fn event(step: &Value) -> Event {
    let name = step["event"].as_str().unwrap();
    let state = match name {
        "UserPromptSubmit" => State::Thinking,
        "PreToolUse" | "PostToolUse" => State::Working,
        "PreCompact" | "PostCompact" => State::Sweeping,
        "SessionEnd" => State::Sleeping,
        // What the hook sends; the turn decides.
        _ => State::Idle,
    };
    Event {
        turn: step["turn"].as_str().map(str::to_owned),
        final_text: step["answer"] == true,
        stop_hook_active: step["stop_hook_active"] == true,
        subagent_session: step["role"] == "subagent",
        ..Event::new("codex", step["session"].as_str().unwrap(), name, state)
    }
}

#[test]
fn turns_follow_the_original() {
    let cases: Value = serde_json::from_str(include_str!("codex_cases.json")).unwrap();
    for (name, steps) in cases.as_object().unwrap() {
        let mut turns = CodexTurns::default();
        for (index, step) in steps.as_array().unwrap().iter().enumerate() {
            let got = turns.resolve(&event(&step["step"]));
            let expected = if step["drop"] == true {
                Turn::Drop
            } else {
                Turn::Show {
                    state: State::from_name(step["state"].as_str().unwrap()).unwrap(),
                    headless: step["headless"] == true,
                }
            };
            assert_eq!(got, expected, "{name} step {index}");
        }
    }
}

#[test]
fn remembers_at_most_200_turns() {
    let mut turns = CodexTurns::default();
    let tool = |turn: usize| Event {
        turn: Some(format!("t{turn}")),
        ..Event::new("codex", "a", "PreToolUse", State::Working)
    };
    let stop = |turn: usize| Event {
        turn: Some(format!("t{turn}")),
        ..Event::new("codex", "a", "Stop", State::Idle)
    };
    for turn in 0..201 {
        turns.resolve(&tool(turn));
    }
    let attention = Turn::Show {
        state: State::Attention,
        headless: false,
    };
    let idle = Turn::Show {
        state: State::Idle,
        headless: false,
    };
    assert_eq!(turns.resolve(&stop(0)), idle, "the oldest is forgotten");
    assert_eq!(turns.resolve(&stop(200)), attention);
}

fn codex(name: &str, state: State) -> Event {
    Event {
        turn: Some("t1".into()),
        ..Event::new("codex", "codex:a", name, state)
    }
}

#[test]
fn the_pet_celebrates_a_codex_turn_once() {
    let mut machine = Machine::new(Rules::default(), 0);
    machine.on_event(codex("UserPromptSubmit", State::Thinking), 0);
    machine.on_event(codex("PreToolUse", State::Working), 1_000);
    let shown = machine.on_event(codex("Stop", State::Idle), 2_000).unwrap();
    assert_eq!(shown.state, State::Attention);
    assert_eq!(machine.on_event(codex("Stop", State::Idle), 2_500), None);
}

#[test]
fn a_quiet_codex_stop_is_not_celebrated() {
    let mut machine = Machine::new(Rules::default(), 0);
    machine.on_event(codex("UserPromptSubmit", State::Thinking), 0);
    let shown = machine.on_event(codex("Stop", State::Idle), 2_000);
    assert_ne!(shown.map(|shown| shown.state), Some(State::Attention));
}

#[test]
fn a_codex_helper_thread_never_shows() {
    let mut machine = Machine::new(Rules::default(), 0);
    let internal = Event {
        internal: true,
        ..codex("UserPromptSubmit", State::Thinking)
    };
    assert_eq!(machine.on_event(internal, 0), None);
    assert_eq!(
        machine.on_event(codex("PreToolUse", State::Working), 500),
        None
    );
    assert_eq!(machine.on_event(codex("Stop", State::Idle), 1_000), None);
    assert!(machine.snapshot().sessions.is_empty());
}

#[test]
fn a_codex_subagent_works_out_of_sight() {
    let mut machine = Machine::new(Rules::default(), 0);
    let sub = |name, state| Event {
        subagent_session: true,
        ..codex(name, state)
    };
    assert_eq!(
        machine.on_event(sub("UserPromptSubmit", State::Thinking), 0),
        None
    );
    let stop = machine.on_event(
        Event {
            final_text: true,
            ..sub("Stop", State::Idle)
        },
        1_000,
    );
    assert_ne!(stop.map(|shown| shown.state), Some(State::Attention));
}
