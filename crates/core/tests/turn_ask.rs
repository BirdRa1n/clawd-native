use clawd_core::turn_ask::{Reminders, Step, TurnAsk, WRAP_UP, step};
use clawd_core::{Event, State};

fn event(name: &str, tool: Option<&str>) -> Event {
    Event {
        tool: tool.map(str::to_owned),
        ..Event::new("claude-code", "a", name, State::Working)
    }
}

#[test]
fn only_the_end_of_turn_question_shows() {
    let wrap_up = event("PreToolUse", Some(WRAP_UP));
    assert_eq!(step(&wrap_up, true), Step::Show);
    // Only a recap: the box asks nothing any more.
    assert_eq!(step(&wrap_up, false), Step::Clear);
    assert_eq!(step(&event("PreToolUse", Some("Bash")), true), Step::Clear);
}

#[test]
fn it_goes_when_claude_moves_on() {
    for name in ["UserPromptSubmit", "SessionEnd"] {
        assert_eq!(step(&event(name, None), false), Step::Clear);
    }
    for name in ["Stop", "SubagentStart", "PostToolUse", "Notification"] {
        assert_eq!(step(&event(name, None), false), Step::Ignore, "{name}");
    }
    let handed_over = Event {
        synthetic_subagent: true,
        ..event("SubagentStart", None)
    };
    assert_eq!(step(&handed_over, false), Step::Clear);
}

#[test]
fn helpers_and_other_agents_say_nothing_about_it() {
    let helper = Event {
        subagent: Some("h".into()),
        ..event("PreToolUse", Some("Bash"))
    };
    assert_eq!(step(&helper, false), Step::Ignore);
    let other = Event::new("codex", "a", "UserPromptSubmit", State::Thinking);
    assert_eq!(step(&other, false), Step::Ignore);
}

#[test]
fn texts_are_cut_and_empty_ones_left_out() {
    let labels = ["One", " ", "Two", "Three", "Four"].map(String::from);
    let asked = TurnAsk::new(&"é".repeat(400), labels).unwrap();
    assert_eq!(asked.ask.chars().count(), 300);
    assert!(asked.ask.ends_with('…'));
    assert_eq!(asked.actions, ["One", "Two", "Three"]);
    assert_eq!(TurnAsk::new("  ", []), None);
}

#[test]
fn a_question_is_remembered_once() {
    let asked = |ask: &str| TurnAsk::new(ask, []).unwrap();
    let mut waiting = Reminders::default();
    waiting.track("a", asked("First?"), 100);
    waiting.track("a", asked("Second?"), 200);
    waiting.track("b", asked("Other?"), 150);
    assert_eq!(waiting.next_wake(), Some(150));
    waiting.resolve("b");
    assert!(waiting.due(199).is_empty());
    assert_eq!(waiting.due(200), [("a".into(), asked("Second?"))]);
    assert_eq!(waiting.next_wake(), None);
}
