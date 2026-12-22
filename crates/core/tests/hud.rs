//! What the session HUD and the attention badge say, and when and where they show.
//! The cases come from `tools/record-hud.cjs`.

use clawd_core::bubble_stack::{Bounds, Edges};
use clawd_core::hud::{
    self, Attention, Badge, LabelStyle, Options, Reminders, Reveal, Tone, Unread,
};
use clawd_core::{ContextUsage, Event, Machine, Rules, SessionView, State};
use serde_json::Value;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/hud_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn list(value: &Value) -> &Vec<Value> {
    value.as_array().unwrap()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn bounds(value: &Value) -> Bounds {
    Bounds {
        x: number(&value["x"]),
        y: number(&value["y"]),
        width: number(&value["width"]),
        height: number(&value["height"]),
    }
}

fn badge(name: &Value) -> Badge {
    match name.as_str().unwrap() {
        "running" => Badge::Running,
        "done" => Badge::Done,
        "interrupted" => Badge::Interrupted,
        _ => Badge::Idle,
    }
}

fn session(id: &str) -> SessionView {
    SessionView {
        id: id.into(),
        agent: "claude-code".into(),
        state: State::Idle,
        headless: false,
        updated_at: 0,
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
        event_at: 0,
        detached: false,
        focus: None,
    }
}

const OPTIONS: Options = Options {
    labels: true,
    style: LabelStyle::Classic,
    elapsed: false,
    context: true,
    portuguese: false,
};

#[test]
fn places_match_the_original() {
    for case in list(&cases()["places"]) {
        let name = &case["name"];
        let pet = Edges {
            left: number(&case["rect"]["left"]),
            top: number(&case["rect"]["top"]),
            right: number(&case["rect"]["right"]),
            bottom: number(&case["rect"]["bottom"]),
        };
        let work = bounds(&case["work"]);
        for hud in list(&case["huds"]) {
            let height = hud::height(hud["rows"].as_u64().unwrap() as usize);
            assert_eq!(height, number(&hud["height"]));
            let scale = number(&hud["scale"]);
            let placed = hud::place(pet, work, hud::scaled([356.0, height], scale), scale);
            assert_eq!(placed.content, bounds(&hud["content"]), "{name}");
            assert_eq!(placed.outer, bounds(&hud["bounds"]), "{name}");
        }
        let placed = hud::place_badge(pet, work);
        assert_eq!(placed.content, bounds(&case["badge"]["content"]), "{name}");
        assert_eq!(placed.outer, bounds(&case["badge"]["bounds"]), "{name}");
    }
}

#[test]
fn widths_match_the_original() {
    for case in list(&cases()["widths"]) {
        let options = Options {
            labels: case["labels"] == true,
            elapsed: case["elapsed"] == true,
            context: case["context"] == true,
            ..OPTIONS
        };
        assert_eq!(hud::width(&options), number(&case["width"]), "{case}");
    }
}

#[test]
fn opens_and_closes_as_the_original() {
    for case in list(&cases()["reveals"]) {
        let is = |name: &str| case[name] == true;
        let mut reveal = Reveal {
            clicked: is("clicked"),
            until: case["hold"].as_u64().unwrap(),
        };
        let shows = reveal.look(is("sessions"), is("pinned"), is("inside"), 1000);
        assert_eq!(shows, is("show"), "{case}");
        if shows && !is("pinned") {
            assert_eq!(reveal.until, case["next"].as_u64().unwrap(), "{case}");
        }
    }
    let areas =
        [[100.0, 100.0, 100.0, 100.0], [50.0, 210.0, 300.0, 30.0]].map(|[x, y, w, h]| Bounds {
            x,
            y,
            width: w,
            height: h,
        });
    for case in list(&cases()["points"]) {
        let at = [number(&case["at"][0]), number(&case["at"][1])];
        assert_eq!(
            hud::in_hot_zone(at, &areas),
            case["inside"] == true,
            "{case}"
        );
    }
}

#[test]
fn stays_open_near_the_cursor() {
    let mut reveal = Reveal::default();
    assert!(!reveal.look(true, false, true, 0), "only after a click");
    reveal.open(1_000);
    assert!(reveal.look(true, false, false, 1_400));
    assert!(reveal.look(true, false, true, 1_450));
    assert!(reveal.look(true, false, false, 1_900));
    assert!(!reveal.look(true, false, false, 1_950));
    assert!(
        !reveal.look(true, false, true, 2_000),
        "it needs another click"
    );
    reveal.open(3_000);
    assert!(!reveal.look(false, false, true, 3_100), "nothing to show");
    assert!(
        !reveal.look(true, false, true, 3_200),
        "a new session does not open it"
    );
}

#[test]
fn titles_match_the_original() {
    for case in list(&cases()["titles"]) {
        assert_eq!(
            hud::short_title(case["title"].as_str().unwrap()),
            case["short"],
            "{case}"
        );
    }
    for case in list(&cases()["names"]) {
        let text = |name: &str| case[name].as_str().map(str::to_owned);
        let session = SessionView {
            title: text("title"),
            // The hook sends the name only.
            folder: text("folder").map(|_| "project".into()),
            ..session(case["id"].as_str().unwrap())
        };
        assert_eq!(hud::title(&session), case["shown"], "{case}");
    }
}

#[test]
fn labels_match_the_original() {
    let tone = |class: &Value| match class.as_str().unwrap() {
        "chip-thinking" => Tone::Thinking,
        "chip-working" => Tone::Working,
        "chip-juggling" => Tone::Juggling,
        "chip-sweeping" => Tone::Sweeping,
        "chip-notification" => Tone::Waiting,
        "chip-worktree" => Tone::Worktree,
        "chip-interrupted" => Tone::Interrupted,
        "chip-done" => Tone::Done,
        "chip-idle" => Tone::Idle,
        "usage-neutral" => Tone::Neutral,
        "usage-warm" => Tone::Warm,
        "usage-hot" => Tone::Hot,
        other => panic!("{other}"),
    };
    for (language, portuguese) in [("en", false), ("pt-BR", true)] {
        let cases = &cases()["languages"][language];
        for case in list(&cases["elapsed"]) {
            let text = hud::elapsed(case["ms"].as_u64().unwrap(), portuguese);
            assert_eq!(text, case["text"], "{case}");
        }
        for case in list(&cases["chips"]) {
            let session = SessionView {
                badge: badge(&case["badge"]),
                state: State::from_name(case["state"].as_str().unwrap()).unwrap(),
                event: case["event"].as_str().unwrap().into(),
                ..session("a")
            };
            let options = Options {
                labels: case["labels"] == true,
                style: LabelStyle::from_setting(case["style"].as_str().unwrap()),
                portuguese,
                ..OPTIONS
            };
            let label = hud::state_label(&session, &options);
            let expected = case["chip"].as_object();
            let expected =
                expected.map(|chip| (chip["label"].as_str().unwrap(), tone(&chip["cls"])));
            assert_eq!(
                label.as_ref().map(|l| (l.text.as_str(), l.tone)),
                expected,
                "{case}"
            );
        }
        for case in list(&cases["usage"]) {
            let session = SessionView {
                context: Some(ContextUsage {
                    used: case["used"].as_u64(),
                    limit: case["limit"].as_u64(),
                    percent: case["percent"].as_u64().map(|p| p as u8),
                }),
                ..session("a")
            };
            let options = Options {
                portuguese,
                ..OPTIONS
            };
            let label = hud::context_label(&session, &options).expect("a label");
            let chip = &case["chip"];
            assert_eq!(
                (label.text.into(), label.tone),
                (chip["label"].clone(), tone(&chip["cls"])),
                "{case}"
            );
            assert_eq!(label.tooltip, chip["title"], "{case}");
        }
        let six: Vec<SessionView> = "abcdefg".chars().map(|c| session(&c.to_string())).collect();
        let rows = hud::rows(
            &hud::visible(&six),
            &Unread::default(),
            &Options {
                portuguese,
                ..OPTIONS
            },
            0,
        );
        let others = cases["words"]["sessionHudOtherActive"].as_str().unwrap();
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[5].title, others.replace("{n}", "2"));
        assert_eq!(rows[5].session, None);
    }
}

#[test]
fn reminders_match_the_original() {
    for story in list(&cases()["stories"]) {
        let mut reminders = Reminders::default();
        let mut now = 100;
        for (step, shown) in list(&story["steps"]).iter().zip(list(&story["shown"])) {
            if let Some(later) = step["now"].as_u64() {
                now = later;
            } else if let Some(seen) = step["seen"].as_array() {
                (seen.iter()).for_each(|id| reminders.seen(id.as_str().unwrap()));
            } else {
                let view = |s: &Value| SessionView {
                    badge: badge(&s["badge"]),
                    event: s["event"].as_str().unwrap().into(),
                    event_at: s["at"].as_u64().unwrap(),
                    ..session(s["id"].as_str().unwrap())
                };
                let sessions: Vec<SessionView> = list(step).iter().map(view).collect();
                let waiting = |id: &str| {
                    let row = list(step).iter().find(|s| s["id"] == id)?;
                    row["waiting"].as_u64()
                };
                reminders.update(&sessions.iter().collect::<Vec<_>>(), waiting, now);
            }
            let name = reminders.current().map(|kind| match kind {
                Attention::Waiting => "attention",
                Attention::Done => "done",
            });
            assert_eq!(name, shown.as_str(), "{} at {step}", story["name"]);
        }
    }
}

#[test]
fn bell_until_read() {
    let with = |badge, updated_at| SessionView {
        badge,
        updated_at,
        ..session("a")
    };
    let mut unread = Unread::default();
    unread.update(&[&with(Badge::Running, 0)], 0);
    assert!(!unread.contains("a"));
    unread.update(&[&with(Badge::Done, 1)], 1);
    assert!(unread.contains("a"));
    unread.read("a");
    unread.update(&[&with(Badge::Done, 1)], 2);
    assert!(!unread.contains("a"), "read stays read");
    unread.update(&[], 3);
    unread.update(&[&with(Badge::Done, 1)], 90_000);
    assert!(!unread.contains("a"), "old news");
    unread.update(&[], 90_001);
    unread.update(&[&with(Badge::Done, 90_000)], 90_002);
    assert!(unread.contains("a"), "it just ended");
}

#[test]
fn sessions_keep_what_they_said() {
    let mut machine = Machine::new(Rules::default(), 0);
    let usage = ContextUsage {
        used: Some(10),
        ..ContextUsage::default()
    };
    let start = Event {
        title: Some("Title".into()),
        folder: Some("project".into()),
        context: Some(usage),
        model: None,
        ..Event::new("claude-code", "a", "UserPromptSubmit", State::Thinking)
    };
    machine.on_event(start, 0);
    let sub = Event {
        subagent: Some("s".into()),
        context: Some(ContextUsage {
            used: Some(99),
            ..ContextUsage::default()
        }),
        ..Event::new("claude-code", "a", "PreToolUse", State::Working)
    };
    machine.on_event(sub, 1_000);
    let view = machine.snapshot().sessions.remove(0);
    assert_eq!(view.title.as_deref(), Some("Title"));
    assert_eq!(view.folder.as_deref(), Some("project"));
    assert_eq!(view.context, Some(usage), "a subagent has its own context");
}
