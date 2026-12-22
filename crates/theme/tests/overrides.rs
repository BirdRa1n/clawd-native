//! The owner's changes to a theme. The cases come from `tools/record-theme-overrides.cjs`.

use serde_json::{Value, json};
use theme::{Change, Slot, apply_overrides, overrides, parse_look, parse_variant, slots};

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/override_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn list<'a>(cases: &'a Value, name: &str) -> &'a Vec<Value> {
    cases[name].as_array().unwrap()
}

#[test]
fn patches_match_the_original() {
    let cases = cases();
    for case in list(&cases, "patches") {
        let patched = apply_overrides(case["raw"].as_object().unwrap(), &case["overrides"]);
        assert_eq!(Value::Object(patched), case["patched"], "{}", case["name"]);
    }
}

/// `null` as `Some(None)`.
fn asked<T>(payload: &Value, key: &str, read: impl Fn(&Value) -> T) -> Option<Option<T>> {
    let value = payload.get(key)?;
    Some((!value.is_null()).then(|| read(value)))
}

fn run(command: &str, before: &Value, payload: &Value) -> Result<Value, String> {
    let text = |key: &str| payload[key].as_str().unwrap_or_default().to_owned();
    let theme = text("themeId");
    match command {
        "setThemeOverrideDisabled" => {
            let off = payload["disabled"] == true;
            overrides::switch_off(before, &theme, &text("stateKey"), off)
        }
        "setWideHitboxOverride" => Ok(overrides::set_wide(
            before,
            &theme,
            &text("file"),
            payload["enabled"].as_bool(),
        )),
        "setSoundOverride" => {
            let original = payload["originalName"].as_str();
            let file = payload["file"].as_str().map(|file| (file, original));
            Ok(overrides::set_sound(
                before,
                &theme,
                &text("soundName"),
                file,
            ))
        }
        "resetThemeOverrides" => Ok(overrides::reset(before, &theme)),
        "setAnimationOverride" => {
            let slot = match payload["slotType"].as_str().unwrap() {
                "state" => Slot::State(text("stateKey")),
                "tier" => Slot::Tier(text("tierGroup"), text("originalFile")),
                "idleAnimation" => Slot::Idle(text("originalFile")),
                _ => Slot::Reaction(text("reactionKey")),
            };
            let fade = |v: &Value| [&v["in"], &v["out"]].map(|n| n.as_f64().unwrap_or(-1.0));
            let default = payload.get("transitionThemeDefault").map(fade);
            let time = |v: &Value| v.as_u64().unwrap();
            let changes = [
                asked(payload, "file", |v| v.as_str().unwrap().to_owned()).map(Change::File),
                asked(payload, "transition", fade).map(|to| Change::Fade { to, default }),
                asked(payload, "autoReturnMs", time).map(Change::AutoReturn),
                asked(payload, "durationMs", time).map(Change::Duration),
            ];
            (changes.into_iter().flatten()).try_fold(before.clone(), |all, change| {
                overrides::edit(&all, &theme, &slot, change)
            })
        }
        other => panic!("{other}"),
    }
}

#[test]
fn commands_save_what_the_original_saves() {
    let cases = cases();
    let mut count = 0;
    for case in list(&cases, "edits") {
        let command = case["command"].as_str().unwrap();
        // The app does this one, with what the settings keep.
        if command == "importAnimationOverrides" {
            continue;
        }
        let after = run(command, &case["before"], &case["payload"]);
        let expected = Some(&case["after"]).filter(|after| !after.is_null());
        assert_eq!(
            after.as_ref().ok(),
            expected,
            "{command} {}",
            case["payload"]
        );
        count += 1;
    }
    assert!(count > 80, "{count}");
}

#[test]
fn offers_the_animations_the_original_offers() {
    let cases = cases();
    for case in list(&cases, "slots") {
        let json = case["raw"].to_string();
        let base = parse_variant("blob", &json, None).unwrap();
        let shown = parse_look("blob", &json, None, Some(&case["overrides"])).unwrap();
        let ours: Vec<Value> = (slots(&base, &shown).iter())
            .map(|card| {
                json!({
                    "section": card.section.id(),
                    "id": match &card.slot {
                        Slot::State(state) => format!("state:{state}"),
                        Slot::Tier(group, file) => format!("{group}:{file}"),
                        Slot::Idle(file) => format!("idleAnimation:{file}"),
                        Slot::Reaction(key) => format!("reaction:{key}"),
                    },
                    "file": card.file,
                    "fade": card.fade.map(|side| side as i64),
                    "autoReturn": card.auto_return.map(|time| time as i64),
                    "duration": card.duration.map(|time| time as i64),
                    "wide": card.wide,
                    "borrows": card.borrows,
                    "sessions": card.sessions.map(|(from, to)| json!([from, to])),
                })
            })
            .collect();
        let theirs: Vec<Value> = (case["cards"].as_array().unwrap().iter())
            .map(|card| {
                let mut card = card.clone();
                // The time an idle drawing gets when the theme gives none.
                if card["times"] == true && card["duration"].is_null() {
                    card["duration"] = json!(3500);
                }
                let fields = card.as_object_mut().unwrap();
                fields.remove("times");
                fields.remove("trigger");
                card
            })
            .collect();
        for (ours, theirs) in ours.iter().zip(&theirs) {
            assert_eq!(ours, theirs, "{}", case["name"]);
        }
        assert_eq!(ours.len(), theirs.len(), "{}", case["name"]);
    }
}

#[test]
fn says_which_states_are_off() {
    let all = json!({"blob": {"states": {
        "error": {"disabled": true}, "attention": {"file": "a.svg"},
        "working": {"disabled": true}, "carrying": {"disabled": true},
    }}});
    let off = overrides::switched_off(&all["blob"]);
    assert_eq!(off, [clawd_core::State::Error, clawd_core::State::Carrying]);
    assert!(overrides::switched_off(&all["other"]).is_empty());
}
