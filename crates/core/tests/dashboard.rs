//! The Dashboard's list against the original's (`tools/record-dashboard.cjs`), and the keys of
//! quick select as its `test/dashboard-quick-renderer.test.js` and
//! `test/dashboard-quick-mode.test.js` describe them.

use clawd_core::bubble_stack::Bounds;
use clawd_core::dashboard::{self, DigitKey, Notice, QuickSelect, Slot};
use clawd_core::hud::{Badge, title};
use clawd_core::{Event, Machine, Rules, SessionView, State, focus::Target};
use serde_json::Value;

fn session(id: &str, updated_at: u64) -> SessionView {
    SessionView {
        id: id.into(),
        agent: "claude-code".into(),
        state: State::Idle,
        headless: false,
        updated_at,
        title: None,
        folder: None,
        cwd: None,
        context: None,
        model: None,
        certain: false,
        plan: None,
        helpers: 0,
        badge: Badge::Idle,
        temporary: false,
        event: String::new(),
        event_at: updated_at,
        detached: false,
        focus: Some(Target::new(10, vec![], None, None)),
    }
}

fn state(name: &str) -> State {
    match name {
        "idle" => State::Idle,
        "sleeping" => State::Sleeping,
        "working" => State::Working,
        "thinking" => State::Thinking,
        other => panic!("{other}"),
    }
}

#[test]
fn the_list_is_as_the_original() {
    let cases: Value = serde_json::from_str(include_str!("dashboard_cases.json")).unwrap();
    for case in cases["lists"].as_array().unwrap() {
        let sessions: Vec<_> = (case["sessions"].as_array().unwrap().iter())
            .map(|s| {
                let text = |key: &str| s[key].as_str().map(str::to_owned);
                let mut view = session(s["id"].as_str().unwrap(), s["updatedAt"].as_u64().unwrap());
                view.agent = text("agentId").unwrap();
                view.state = state(s["state"].as_str().unwrap());
                view.headless = s["headless"] == true;
                view.folder = text("cwd").map(|cwd| cwd.rsplit('/').next().unwrap().into());
                // The app puts the owner's name in its place.
                view.title = match view.id.as_str() {
                    "renamed" => cases["renamed"].as_str().map(str::to_owned),
                    _ => text("sessionTitle"),
                };
                view.focus = view.focus.filter(|_| s["sourcePid"].is_u64());
                view
            })
            .collect();
        let ids = |list: Vec<&SessionView>| -> Vec<String> {
            list.into_iter().map(|session| session.id.clone()).collect()
        };
        assert_eq!(Value::from(ids(dashboard::order(&sessions))), case["order"]);
        let mut focusable = ids(sessions
            .iter()
            .filter(|s| dashboard::can_focus(s))
            .collect());
        focusable.sort();
        assert_eq!(Value::from(focusable), case["focusable"]);
        for session in &sessions {
            assert_eq!(title(session), case["titles"][&session.id]);
        }
        let quick = QuickSelect::new(&sessions);
        let mut digits: Vec<_> = (quick.slots(&sessions).into_iter())
            .filter_map(|slot| match slot {
                Slot::Live { session, digit } => Some((digit?, session.id.clone())),
                Slot::Gone { .. } => panic!("nothing ended"),
            })
            .collect();
        digits.sort();
        let digits: Vec<_> = digits.into_iter().map(|(_, id)| id).collect();
        assert_eq!(Value::from(digits), case["digits"]);
    }
}

fn key(digit: u8) -> DigitKey {
    DigitKey {
        digit,
        keypad: false,
    }
}

fn three() -> Vec<SessionView> {
    vec![session("a", 30), session("b", 20), session("c", 10)]
}

#[test]
fn a_digit_jumps_once_the_keys_are_up() {
    let mut quick = QuickSelect::new(&three());
    assert_eq!(quick.notice(), Notice::Keys);
    quick.key_down(key(2), false);
    assert_eq!(quick.next_wake(), None, "still held");
    // Another digit, and the same held down, change nothing.
    quick.key_down(key(3), false);
    quick.key_down(key(2), true);
    quick.key_up(key(2), 1_000);
    assert_eq!(quick.next_wake(), None, "3 is held");
    quick.key_up(key(3), 1_050);
    assert_eq!(quick.next_wake(), Some(1_170));
    assert_eq!(quick.jump(1_169), None);
    assert_eq!(quick.jump(1_170), Some("b".into()));
    assert_eq!(quick.notice(), Notice::Submitted);
    // Only one jump each time.
    quick.key_down(key(1), false);
    quick.key_up(key(1), 2_000);
    assert_eq!(quick.jump(2_120), None);
    assert_eq!(quick.notice(), Notice::AlreadyRequested);
}

#[test]
fn both_keys_of_a_digit_are_told_apart() {
    let mut quick = QuickSelect::new(&three());
    let pad = DigitKey {
        digit: 1,
        keypad: true,
    };
    quick.key_down(key(1), false);
    quick.key_down(pad, false);
    quick.key_up(key(1), 0);
    assert_eq!(quick.next_wake(), None);
    quick.key_up(pad, 10);
    assert_eq!(quick.jump(130), Some("a".into()));
}

#[test]
fn typing_or_leaving_drops_the_jump() {
    let mut quick = QuickSelect::new(&three());
    quick.key_down(key(1), false);
    quick.key_up(key(1), 0);
    quick.interrupt();
    assert_eq!((quick.next_wake(), quick.jump(500)), (None, None));
    // It still works after.
    quick.key_down(key(1), false);
    quick.key_up(key(1), 600);
    assert_eq!(quick.jump(720), Some("a".into()));
}

#[test]
fn a_session_that_ends_keeps_its_place_and_digit() {
    let mut quick = QuickSelect::new(&three());
    let now = [session("new", 99), session("c", 90), session("a", 30)];
    quick.update(&now);
    let seen: Vec<_> = (quick.slots(&now).into_iter())
        .map(|slot| match slot {
            Slot::Live { session, digit } => (session.id.clone(), digit, true),
            Slot::Gone { digit, id, .. } => (id, Some(digit), false),
        })
        .collect();
    let expected = [
        ("a", Some(1), true),
        ("b", Some(2), false),
        ("c", Some(3), true),
        ("new", None, true),
    ];
    assert_eq!(seen, expected.map(|(id, digit, on)| (id.into(), digit, on)));
    quick.key_down(key(2), false);
    quick.key_up(key(2), 0);
    assert_eq!(quick.notice(), Notice::Unavailable);
    assert_eq!(quick.jump(500), None);
    // It ends between the key and the jump.
    quick.key_down(key(1), false);
    quick.key_up(key(1), 1_000);
    quick.update(&[]);
    assert_eq!(quick.jump(1_120), None);
    assert_eq!(quick.notice(), Notice::Unavailable);
}

#[test]
fn with_nothing_to_jump_to_the_digits_do_nothing() {
    let mut asleep = session("a", 1);
    asleep.focus = None;
    let mut quick = QuickSelect::new(&[asleep]);
    assert_eq!(quick.notice(), Notice::Empty);
    assert!(!quick.takes_digits());
    quick.key_down(key(1), false);
    quick.key_up(key(1), 0);
    assert_eq!(quick.next_wake(), None);
}

#[test]
fn the_window_opens_whole_on_the_display() {
    let bounds = |x, y, width, height| Bounds {
        x,
        y,
        width,
        height,
    };
    let work = bounds(0.0, 25.0, 1440.0, 875.0);
    let place = |saved, scale| dashboard::place(saved, work, scale);
    assert_eq!(place(None, 1.0), bounds(480.0, 163.0, 480.0, 600.0));
    let saved = Some(bounds(1300.0, 10.0, 500.0, 2000.0));
    assert_eq!(place(saved, 1.0), bounds(940.0, 25.0, 500.0, 875.0));
    let small = Some(bounds(10.0, 50.0, 100.0, 100.0));
    assert_eq!(place(small, 1.25), bounds(10.0, 50.0, 400.0, 500.0));
}

#[test]
fn a_hidden_session_leaves_and_the_folder_is_kept() {
    let mut machine = Machine::new(Rules::default(), 0);
    let mut event = Event::new("claude-code", "a", "UserPromptSubmit", State::Thinking);
    event.cwd = Some("/work/project".into());
    machine.on_event(event, 10);
    let version = machine.version();
    let cwd = machine.snapshot().sessions[0].cwd.clone();
    assert_eq!(cwd.as_deref(), Some("/work/project"));
    assert_eq!(
        machine.forget_session("a", 20_000),
        Some(State::Idle.into()),
        "the pet rests"
    );
    assert!(machine.snapshot().sessions.is_empty());
    assert_ne!(machine.version(), version);
    assert_eq!(machine.forget_session("a", 20_001), None);
}
