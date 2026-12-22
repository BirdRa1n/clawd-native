//! Which drawing, for how long and where, as recorded from the original.

mod common;
use common::cases;

use clawd_core::{Shown, State};
use serde_json::{Value, json};
use theme::{Theme, parse};

const SIDE: f64 = 240.0;

fn theme(json: Value) -> Theme {
    parse("test", &json.to_string()).unwrap()
}

fn smallest() -> Value {
    json!({
        "schemaVersion": 1, "name": "T", "version": "1",
        "viewBox": {"x": 0, "y": 0, "width": 64, "height": 64},
        "layout": {"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}},
        "states": {"idle": ["i.svg"], "working": ["w.svg"], "thinking": ["t.svg"], "sleeping": ["s.svg"]},
        "sleepSequence": {"mode": "direct"},
    })
}

fn numbers(value: &Value) -> [f64; 4] {
    serde_json::from_value(value.clone()).unwrap()
}

fn assert_close(place: &str, ours: [f64; 4], theirs: [f64; 4]) {
    let close = ours.iter().zip(theirs).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(close, "{place}: {ours:?} instead of {theirs:?}");
}

/// Only the part inside the window, which is what we use.
fn inside_window([x, y, w, h]: [f64; 4]) -> [f64; 4] {
    let (left, top) = (x.max(0.0), y.max(0.0));
    let (right, bottom) = ((x + w).min(SIDE), (y + h).min(SIDE));
    if right <= left || bottom <= top {
        return [0.0, 0.0, SIDE, SIDE];
    }
    [left, top, right - left, bottom - top]
}

#[test]
fn shows_the_drawings_of_the_original_in_the_same_place() {
    let mut compared = 0;
    for (name, case) in cases() {
        let Some(entries) = case.get("shown") else {
            continue;
        };
        let theme = parse(&name, &case["theme"].to_string()).unwrap();
        let rules = theme.rules();
        for entry in entries.as_array().unwrap() {
            let state = State::from_name(entry["state"].as_str().unwrap()).unwrap();
            let count = entry["count"].as_u64().unwrap() as usize;
            let tiers = match state {
                State::Working | State::Executing => &rules.working_tiers[..],
                State::Juggling => &rules.juggling_tiers,
                _ => &[],
            };
            // As the state machine chooses it.
            let tier = tiers.iter().copied().filter(|tier| *tier <= count).max();
            let shown = Shown {
                state,
                tier: tier.unwrap_or(1),
                hint: None,
            };
            let place = format!("{name}, {state:?} {count}");
            let files = theme.files_for(shown);
            assert_eq!(json!(files), entry["files"], "{place}");
            let file = &files[0];
            let canvas = theme.canvas_rect(state, file, SIDE);
            assert_close(&place, canvas, numbers(&entry["canvas"]));
            let hit = theme.hit_rect(state, file, SIDE);
            assert_close(&place, hit, inside_window(numbers(&entry["hit"])));
            compared += 1;
        }
    }
    assert!(compared > 300, "{compared}");
}

#[test]
fn timings_become_rules() {
    let mut json = smallest();
    json["timings"] = json!({
        "minDisplay": {"working": 700, "error": 1.6, "nonsense": 3},
        "autoReturn": {"error": 900, "carrying": 0, "working": 1},
        "mouseSleepTimeout": 30_000, "yawnDuration": 10, "wakeDuration": 20,
        "collapseDuration": 30, "deepSleepTimeout": 40_000, "dndSkipYawn": true,
    });
    let rules = theme(json.clone()).rules();
    assert_eq!(rules.min_display[&State::Working], 700);
    assert_eq!(
        rules.min_display[&State::Executing],
        700,
        "like working, if it has no own time"
    );
    assert_eq!(rules.min_display[&State::Error], 2);
    assert_eq!(rules.auto_return[&State::Error], 900);
    assert!(
        !rules.auto_return.contains_key(&State::Carrying),
        "zero means it stays"
    );
    assert!(
        !rules.auto_return.contains_key(&State::Working),
        "it would wake up the app without end"
    );
    assert!(rules.direct_sleep && rules.skip_yawn);
    assert_eq!(rules.yawn_after, 30_000);
    assert_eq!(
        (rules.yawn, rules.collapse, rules.deep_sleep_after),
        (10, 30, 40_000)
    );
    assert_eq!(rules.wake, 0, "it has no drawing for waking up");

    json["states"]["waking"] = json!(["wake.svg"]);
    assert_eq!(theme(json).rules().wake, 20);
}

#[test]
fn the_full_sleep_waits_for_the_eyes_to_close() {
    let (_, case) = cases()
        .into_iter()
        .find(|(n, _)| n == "full_sleep")
        .unwrap();
    let rules = theme(case["theme"].clone()).rules();
    assert!(!rules.direct_sleep);
    assert_eq!(rules.yawn_after, 30_250);
}

#[test]
fn reactions_become_rules() {
    let (_, case) = cases().into_iter().find(|(n, _)| n == "reactions").unwrap();
    let theme = theme(case["theme"].clone());
    let rules = theme.reaction_rules();
    let names = |reaction: &Option<clawd_core::Reaction>| {
        let reaction = reaction.as_ref().unwrap();
        (reaction.files.join(" "), reaction.duration)
    };
    assert_eq!(names(&rules.double), ("jump.svg spin.svg".into(), 3_000));
    assert_eq!(names(&rules.annoyed), ("annoyed.svg".into(), 3_500));
    assert_eq!(names(&rules.click_left), ("poke-left.svg".into(), 2_000));
    assert_eq!(names(&rules.click_right), ("poke-right.svg".into(), 2_500));
    assert_eq!(rules.drag.any.as_deref(), Some("drag.svg"));
    assert_eq!(rules.drag.left.as_deref(), Some("left.svg"));
    assert_eq!((rules.idle.len(), rules.idle_after), (2, 9_250));
    assert_eq!(theme.rules().auto_return[&State::Dizzy], 4_000);
    for file in [
        "jump.svg",
        "left.svg",
        "look.svg",
        "designing.svg",
        "hearts.svg",
        "dizzy.svg",
    ] {
        assert!(theme.files().contains(&file), "{file} is converted");
    }
}

#[test]
fn dizzy_needs_a_drawing_and_a_time() {
    let mut json = smallest();
    json["timings"] = json!({"autoReturn": {"dizzy": 4_000}});
    assert!(
        !theme(json.clone())
            .rules()
            .auto_return
            .contains_key(&State::Dizzy)
    );
    json["states"]["dizzy"] = json!(["d.svg"]);
    assert!(
        theme(json.clone())
            .rules()
            .auto_return
            .contains_key(&State::Dizzy)
    );
    json["timings"] = json!({});
    assert!(!theme(json).rules().auto_return.contains_key(&State::Dizzy));
}

#[test]
fn a_theme_cannot_put_the_pet_out_of_sight() {
    for layout in [
        json!({"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}, "centerXRatio": 9}),
        json!({"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}, "visibleHeightRatio": 0}),
        json!({"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}, "visibleHeightRatio": 0.001}),
        json!({"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}, "visibleHeightRatio": 1e9}),
        json!({"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}, "baselineBottomRatio": -5}),
    ] {
        let mut json = smallest();
        json["layout"] = layout.clone();
        assert!(parse("t", &json.to_string()).is_err(), "{layout}");
    }
    for file in ["w.svg", "s.svg", "jump.svg"] {
        let mut json = smallest();
        json["reactions"] = json!({"double": {"file": "jump.svg"}});
        json["objectScale"] = json!({"fileOffsets": {file: {"x": 5000}}});
        assert!(parse("t", &json.to_string()).is_err(), "{file}");
    }
}

#[test]
fn a_click_area_never_leaves_the_window() {
    let mut json = smallest();
    json["hitBoxes"] = json!({"default": {"x": -9999, "y": -9999, "w": 99999, "h": 99999}});
    let theme = theme(json);
    assert_eq!(
        theme.hit_rect(State::Idle, "i.svg", SIDE),
        [0.0, 0.0, SIDE, SIDE]
    );
}

#[test]
fn eyes_follow_only_where_the_theme_says() {
    let mut json = smallest();
    json["eyeTracking"] = json!({"enabled": true, "states": ["working"], "eyeRatioY": 0.625});
    let theme = theme(json);
    let follows: Vec<_> = State::ALL
        .into_iter()
        .filter(|s| theme.follows_cursor(*s))
        .collect();
    assert_eq!(follows, [State::Executing, State::Working]);
    let [x, y, w, h] = theme.canvas_rect(State::Working, "w.svg", SIDE);
    let center = theme.eye_center(State::Working, "w.svg", SIDE);
    assert_eq!(center, [x + w * 0.5, y + h * 0.625]);
}

#[test]
fn a_hint_has_its_own_drawing() {
    let mut json = smallest();
    json["displayHintMap"] = json!({"design": "pencil.svg", "read": "book.svg"});
    json["completionVisualMap"] = json!({"design": "hearts.svg"});
    let drawn = |json: &Value, state: State, name: &str| {
        let theme = theme(json.clone());
        let hint = theme.rules().hints.iter().position(|hint| hint == name);
        theme.files_for(Shown {
            hint,
            ..state.into()
        })[0]
            .clone()
    };
    for state in [
        State::Thinking,
        State::Working,
        State::Executing,
        State::Juggling,
    ] {
        assert_eq!(drawn(&json, state, "design"), "pencil.svg");
        assert_eq!(drawn(&json, state, "read"), "book.svg");
    }
    assert_eq!(drawn(&json, State::Attention, "design"), "hearts.svg");
    assert_eq!(drawn(&json, State::Attention, "read"), "i.svg");
    assert_eq!(drawn(&json, State::Error, "design"), "i.svg");
    json["states"]["executing"] = json!(["run.svg"]);
    assert_eq!(drawn(&json, State::Executing, "design"), "run.svg");
}

#[test]
fn themes_without_mini_leave_it() {
    for name in ["smallest_valid", "mini_unsupported"] {
        let case = &cases().into_iter().find(|(n, _)| n == name).unwrap().1;
        assert!(
            theme(case["theme"].clone()).mini_rules().is_none(),
            "{name}"
        );
    }
}

#[test]
fn mini_drawings_and_rules() {
    use clawd_core::MiniState;
    let case = &cases()
        .into_iter()
        .find(|(n, _)| n == "mini_complete")
        .unwrap()
        .1;
    let complete = theme(case["theme"].clone());
    let rules = complete.mini_rules().expect("mini mode");
    assert_eq!(rules.offset_ratio, 0.4);
    assert_eq!(rules.peek.delay_ms, 150.0);
    assert_eq!(rules.sleep_peek.delay_ms, 600.0);
    assert_eq!(rules.sleep_peek.offset_ratio, Some(0.2));
    assert!(rules.has_working && rules.has_sleep_peek);
    // Until the drawing's own length is known.
    assert_eq!(rules.enter_ms, 3200);
    assert_eq!(complete.mini_files(MiniState::Alert), ["m-alert.svg"]);
    assert_eq!(
        complete.mini_files(MiniState::SleepPeek),
        ["m-sleep-peek.svg"]
    );
    assert!(
        complete.files().contains(&"m-walk.svg"),
        "converted with the others"
    );

    let case = &cases()
        .into_iter()
        .find(|(n, _)| n == "mini_defaults")
        .unwrap()
        .1;
    let defaults = theme(case["theme"].clone());
    let rules = defaults.mini_rules().expect("mini mode");
    assert_eq!(rules.offset_ratio, 0.486);
    assert!(!rules.has_working && !rules.has_sleep_peek);
    assert_eq!(
        (rules.peek.offset_ratio, rules.peek.duration_ms),
        (None, 200.0)
    );
    // Without their own drawings: the sleeping one peeks, and work shows the idle one.
    assert_eq!(defaults.mini_files(MiniState::SleepPeek), ["a.svg"]);
    assert_eq!(defaults.mini_files(MiniState::Working), ["a.svg"]);
}

#[test]
fn mirrored_like_the_original() {
    use clawd_core::Edge;
    use theme::Facing;
    let mut checked = 0;
    for (name, case) in common::cases() {
        let Some(entries) = case.get("mirrored").and_then(Value::as_array) else {
            continue;
        };
        let theme = theme::parse(&name, &case["theme"].to_string()).unwrap();
        for entry in entries {
            let text = |key: &str| entry[key].as_str().unwrap();
            let flag = |key: &str| entry[key].as_bool().unwrap();
            let facing = Facing {
                mini_mode: flag("miniMode"),
                mini_edge: if text("miniEdge") == "left" {
                    Edge::Left
                } else {
                    Edge::Right
                },
                roam_heading_left: flag("roamHeadingLeft"),
                file: text("file"),
                on_right_half: flag("petOnRightSide"),
            };
            let mirrored = theme.is_mirrored(text("state"), &facing);
            assert_eq!(mirrored, flag("mirrored"), "{name}: {entry}");
            assert_eq!(
                theme.mirrored_file(text("file"), mirrored),
                text("shows"),
                "{name}: {entry}"
            );
            checked += 1;
        }
    }
    assert!(checked > 100, "{checked}");
}

#[test]
fn text_stays_readable() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/themes/pebble/theme.json"
    );
    let pebble = parse("pebble", &std::fs::read_to_string(path).unwrap()).unwrap();
    // The sleeping "z" is turned back inside its own width, from 14 to 20: it stays in place.
    let flips: Vec<_> = pebble.glyph_flips().collect();
    assert_eq!(flips, [("z", 34.0)]);
    let svg = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/themes/pebble/assets/side-sleep.svg"
    );
    assert!(
        std::fs::read_to_string(svg)
            .unwrap()
            .contains(r#"<g id="z"><path d="M14 18 H20 L14 24 H20""#)
    );

    let mut json = smallest();
    json["mirroredFiles"] = json!({"sign.svg": "sign-left.svg"});
    let signs = theme(json);
    assert_eq!(signs.mirrored_file("sign.svg", false), "sign.svg");
    assert_eq!(signs.mirrored_file("sign.svg", true), "sign-left.svg");
    assert_eq!(signs.mirrored_file("other.svg", true), "other.svg");
    assert!(signs.files().contains(&"sign-left.svg"));
}

#[test]
fn roam_shows_its_own_drawing_or_idle() {
    let mut json = smallest();
    assert_eq!(theme(json.clone()).roam_files(), ["i.svg"]);
    json["states"]["error"] = json!(["e.svg"]);
    json["states"]["roam"] = json!({"fallbackTo": "error"});
    assert_eq!(theme(json.clone()).roam_files(), ["e.svg"]);
    json["states"]["roam"] = json!(["walk.svg"]);
    let walking = theme(json);
    assert_eq!(walking.roam_files(), ["walk.svg"]);
    assert!(walking.files().contains(&"walk.svg"));
}

#[test]
fn the_owner_picks_the_drawing_to_rest_in() {
    let mut raw = smallest();
    raw["states"]["idle"] = json!(["i.svg", "j.svg"]);
    raw["idleAnimations"] =
        json!([{"file": "k.svg", "duration": 900}, {"file": "l.svg", "duration": 900}]);
    raw["idleVisualOptions"] = json!([{"file": "m.svg"}, {"file": "k.svg"}, {"file": "../x.svg"}]);
    let mut theme = theme(raw);
    assert_eq!(
        theme.idle_choices(),
        ["i.svg", "j.svg", "k.svg", "l.svg", "m.svg"]
    );
    let idle = |theme: &Theme| theme.files_for(State::Idle.into()).to_vec();
    let pool = |theme: &Theme| theme.reaction_rules().idle.len();
    assert!(theme.rests_as_drawn());
    // The theme's own and one it does not offer count as no choice.
    for none in ["i.svg", "w.svg", "gone.svg"] {
        theme.rest_on(Some(none));
        assert_eq!((idle(&theme), pool(&theme)), (vec!["i.svg".into()], 2));
    }
    theme.rest_on(Some("k.svg"));
    // It is not also one of the things it does now and then.
    assert_eq!((idle(&theme), pool(&theme)), (vec!["k.svg".into()], 1));
    assert!(!theme.rests_as_drawn() && !theme.follows_cursor(State::Idle));
    theme.rest_on(Some("m.svg"));
    assert!(theme.files().contains(&"m.svg"));
    theme.rest_on(None);
    assert_eq!(idle(&theme), ["i.svg"]);
}

#[test]
fn an_activity_is_a_state_that_is_no_rest() {
    let mut json = smallest();
    json["states"]["mini-idle"] = json!(["m.svg"]);
    json["timings"] = json!({ "autoReturn": { "thinking": 4000 } });
    let rules = theme(json).reaction_rules();
    let files: Vec<_> = rules.activities.iter().flat_map(|a| &a.files).collect();
    assert!(files.contains(&&"t.svg".to_owned()) && files.contains(&&"w.svg".to_owned()));
    for file in ["i.svg", "s.svg", "m.svg"] {
        assert!(!files.contains(&&file.to_owned()), "{file}");
    }
    let thinking = rules.activities.iter().find(|a| a.files == ["t.svg"]);
    assert_eq!(thinking.unwrap().duration, 4000);
}
