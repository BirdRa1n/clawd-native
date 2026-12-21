//! Shortcuts against the original's rules (`tools/record-shortcuts.cjs`).

use clawd_core::permission::Kind;
use clawd_core::shortcuts::{Accelerator, Action, Shortcuts, hotkey_target};
use serde_json::Value;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/shortcuts_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn shown(shortcuts: &Shortcuts) -> Value {
    let mut out = serde_json::Map::new();
    for action in Action::ALL {
        let value = shortcuts.get(action).map(|a| a.to_string());
        out.insert(action.id().into(), value.map_or(Value::Null, Value::from));
    }
    Value::Object(out)
}

fn sorted(value: &Value) -> Vec<(String, Value)> {
    let mut pairs: Vec<_> = (value.as_object().unwrap().iter())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    pairs
}

#[test]
fn defaults_match_the_original() {
    let cases = cases();
    assert_eq!(
        sorted(&shown(&Shortcuts::default())),
        sorted(&cases["defaults"])
    );
    let persistent: Vec<&str> = (Action::ALL.into_iter())
        .filter(|a| a.persistent())
        .map(Action::id)
        .collect();
    let want: Vec<&str> = (cases["persistent"].as_array().unwrap().iter())
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(persistent, want);
}

#[test]
fn written_combinations_read_as_the_original() {
    for case in cases()["parsed"].as_array().unwrap() {
        let written = case["written"].as_str().unwrap();
        let parsed = Accelerator::parse(written);
        let shown = parsed.as_ref().map(ToString::to_string);
        assert_eq!(shown.as_deref(), case["accelerator"].as_str(), "{written}");
        let dangerous = parsed.is_some_and(|a| a.is_dangerous());
        assert_eq!(dangerous, case["dangerous"].as_bool().unwrap(), "{written}");
    }
}

#[test]
fn saved_shortcuts_are_cleaned_as_the_original() {
    for case in cases()["normalized"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let shortcuts = Shortcuts::from_saved(&case["saved"]);
        assert_eq!(
            sorted(&shown(&shortcuts)),
            sorted(&case["shortcuts"]),
            "{name}"
        );
    }
}

#[test]
fn hotkeys_answer_the_newest_tool_bubble_on_screen() {
    // As the original: only bubbles that allow or deny, never a question or a plan, and only
    // one the owner can see.
    assert_eq!(hotkey_target([]), None);
    let waiting = [
        (1, Kind::Tool, true),
        (2, Kind::Tool, true),
        (3, Kind::Question, true),
        (4, Kind::Plan, true),
    ];
    assert_eq!(hotkey_target(waiting), Some(2));
    let waiting = [(1, Kind::Tool, true), (2, Kind::Tool, false)];
    assert_eq!(hotkey_target(waiting), Some(1));
    assert_eq!(hotkey_target([(1, Kind::Question, true)]), None);
}
