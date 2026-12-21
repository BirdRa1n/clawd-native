//! Meeting mode against the original's stories (`tools/record-meeting.cjs`).

use clawd_core::meeting::{DURATIONS_MIN, Effects, Meeting, World};
use serde_json::Value;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/meeting_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn did(effects: Option<Effects>) -> Vec<&'static str> {
    let Some(e) = effects else { return Vec::new() };
    let mut did = Vec::new();
    // In the original's order: sleep before hiding, wake before showing.
    for (on, name) in [
        (e.sleep, "sleep"),
        (e.hide_pet, "hide-pet"),
        (e.wake, "wake"),
        (e.show_pet, "show-pet"),
    ] {
        if on {
            did.push(name);
        }
    }
    did
}

fn apply(world: &mut World, effects: Option<Effects>) {
    let Some(e) = effects else { return };
    world.asleep = (world.asleep || e.sleep) && !e.wake;
    world.pet_hidden = (world.pet_hidden || e.hide_pet) && !e.show_pet;
}

#[test]
fn durations_match_the_original() {
    assert_eq!(cases()["durations"], serde_json::json!(DURATIONS_MIN));
}

#[test]
fn stories_match_the_original() {
    let cases = cases();
    let mut played = 0;
    'story: for story in cases["stories"].as_array().unwrap() {
        let name = story["name"].as_str().unwrap();
        let mut meeting = Meeting::default();
        let mut world = World::default();
        let mut now = 0;
        for step in story["steps"].as_array().unwrap() {
            let op = step["op"].as_str().unwrap();
            let label = format!("{name}: {op} {}", step["arg"]);
            let (result, effects) = match op {
                "start" => {
                    // Only whole minutes come from the menu.
                    let Some(minutes) = step["arg"].as_u64() else {
                        assert!(
                            step["result"] == false || step["arg"].as_f64() == Some(0.5),
                            "{label}"
                        );
                        if step["result"] == true {
                            // Half a minute: the menu never offers it.
                            played += 1;
                            continue 'story;
                        }
                        continue;
                    };
                    let effects = meeting.start(minutes as u32, now, world);
                    (Some(effects.is_some()), effects)
                }
                "end" => {
                    let effects = meeting.end(world);
                    (Some(effects.is_some()), effects)
                }
                "override" => {
                    let effects = meeting.end(world);
                    (Some(effects.is_some()), effects)
                }
                "check" => {
                    let effects = meeting.check(now, world);
                    (Some(effects.is_some()), effects)
                }
                "busy" => {
                    world.busy = step["arg"] == true;
                    (None, None)
                }
                "hide" | "show" => {
                    world.pet_hidden = op == "hide";
                    (None, None)
                }
                "sleep" | "wake" => {
                    world.asleep = op == "sleep";
                    (None, None)
                }
                "at" => {
                    now = step["arg"].as_u64().unwrap();
                    let mut effects = None;
                    while step["flag"] != "no-timer"
                        && let Some(wake) = meeting.wake_at()
                        && wake <= now
                    {
                        effects = meeting.check(now, world).or(effects);
                    }
                    (None, effects)
                }
                _ => panic!("{op}"),
            };
            assert_eq!(
                did(effects),
                step["did"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|d| d.as_str().unwrap())
                    .collect::<Vec<_>>(),
                "{label}"
            );
            apply(&mut world, effects);
            if let Some(result) = result {
                assert_eq!(Value::Bool(result), step["result"], "{label}");
            }
            assert_eq!(
                meeting.ends_at().unwrap_or(0),
                step["ends_at"].as_u64().unwrap(),
                "{label}"
            );
            assert_eq!(meeting.is_on(), step["active"] == true, "{label}");
            assert_eq!(meeting.wake_at(), step["timer"].as_u64(), "{label}");
            assert_eq!(
                (world.pet_hidden, world.asleep),
                (step["hidden"] == true, step["dnd"] == true),
                "{label}"
            );
        }
        played += 1;
    }
    assert_eq!(played, 16);
}
