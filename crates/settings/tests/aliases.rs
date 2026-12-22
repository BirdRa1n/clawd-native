//! Session names against the original's (`tools/record-dashboard.cjs`).

use serde_json::Value;
use settings::aliases;

#[test]
fn names_are_kept_as_the_original() {
    let cases: Value = serde_json::from_str(include_str!("alias_cases.json")).unwrap();
    let now = cases["now"].as_u64().unwrap();
    let list = |key: &str| cases[key].as_array().unwrap().clone();
    for case in list("sanitized") {
        assert_eq!(aliases::clean(case[0].as_str().unwrap()), case[1], "{case}");
    }
    for case in list("keys") {
        let text = |key: &str| case[key].as_str();
        let key = aliases::key(
            text("agent").unwrap(),
            text("id").unwrap(),
            case["cwd"].as_str(),
        );
        assert_eq!(key.as_deref(), text("key"), "{case}");
    }
    for case in list("normalized") {
        assert_eq!(aliases::normalize(&case[0], now), case[1], "{case}");
    }
    let open = (list("live").iter())
        .map(|key| key.as_str().unwrap().to_owned())
        .collect();
    for case in list("edits") {
        let key = aliases::key("claude-code", case["id"].as_str().unwrap(), None).unwrap();
        let name = case["title"].as_str().unwrap();
        let after = aliases::rename(&case["before"], &key, name, &open, now);
        assert_eq!(after.unwrap_or_default(), case["after"], "{case}");
    }
}
