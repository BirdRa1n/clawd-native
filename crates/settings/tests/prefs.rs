//! The schema and its rules against the original's `prefs.js` (`tools/record-prefs.cjs`).

use serde_json::{Value, json};
use settings::{FIELDS, defaults, validate};

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/prefs_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn defaults_match_the_original() {
    let cases = cases();
    let schema = cases["schema"].as_array().unwrap();
    assert_eq!(FIELDS.len(), schema.len());
    let defaults = defaults();
    for field in schema {
        let key = field["key"].as_str().unwrap();
        assert_eq!(defaults.get(key), Some(&field["default"]), "{key}");
    }
    assert_eq!(settings::VERSION, cases["version"].as_u64().unwrap());
}

#[test]
fn plain_keys_accept_what_the_original_accepts() {
    let cases = cases();
    let probes = cases["probes"].as_array().unwrap();
    for (key, accepted) in cases["accepts"].as_object().unwrap() {
        let accepted = accepted.as_array().unwrap();
        for probe in probes {
            let kept = validate(&json!({ key: probe }))[key] == *probe;
            let default = defaults()[key] == *probe;
            let want = accepted.contains(probe);
            // A probe equal to the default reads as kept either way.
            if !default {
                assert_eq!(kept, want, "{key} = {probe}");
            }
        }
    }
}

#[test]
fn normalized_keys_as_the_original() {
    for case in cases()["normalized"].as_array().unwrap() {
        let key = case["key"].as_str().unwrap();
        let out = &validate(&json!({ key: case["input"] }))[key];
        assert_eq!(out, &case["output"], "{key} from {}", case["input"]);
    }
}

#[test]
fn rules_between_keys_as_the_original() {
    let defaults = defaults();
    for case in cases()["rules"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let out = validate(&case["input"]);
        let changed: serde_json::Map<String, Value> = (out.iter())
            .filter(|(key, value)| defaults.get(*key) != Some(value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        assert_eq!(Value::Object(changed), case["changed"], "{name}");
    }
}

#[test]
fn keys_of_later_stages_are_kept_as_they_are() {
    let telegram = json!({"enabled": true, "allowedTgUserId": "7", "future": [1]});
    let out = validate(&json!({ "tgApproval": telegram, "remoteSsh": [] }));
    assert_eq!(out["tgApproval"], telegram);
    // Not even the right kind: the default.
    assert_eq!(out["remoteSsh"], defaults()["remoteSsh"]);
}

#[test]
fn accessories_the_app_does_not_have_are_dropped() {
    use settings::validate_value;
    let kept = |key, value| validate_value(key, &value);
    assert_eq!(
        kept(
            "petAccessory",
            json!({"a": "top-hat", "b": "none", "c": "cigarette", "../d": "halo"})
        ),
        Some(json!({"a": "top-hat"}))
    );
    assert_eq!(
        kept("petMouthAccessory", json!({"a": "cigarette", "b": "halo"})),
        Some(json!({"a": "cigarette"}))
    );
    assert_eq!(
        kept(
            "holidayAccessoryEnabled",
            json!({"a": true, "b": false, "c": 1})
        ),
        Some(json!({"a": true}))
    );
}
