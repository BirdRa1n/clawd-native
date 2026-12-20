//! The cases come from `tools/record-themes.cjs`: the original must agree with us.

use serde_json::{Value, json};
use std::path::Path;
use theme::{MAX_JSON_BYTES, parse};

fn cases() -> Vec<(String, Value)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let files = std::fs::read_dir(folder).unwrap();
    files
        .map(|file| {
            let path = file.unwrap().path();
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            (
                name,
                serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(),
            )
        })
        .collect()
}

/// Numbers may differ by rounding, and JavaScript writes 1 where we write 1.0.
fn assert_same(place: &str, ours: &Value, theirs: &Value) {
    match (ours, theirs) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            assert!((a - b).abs() < 1e-9, "{place}: {a} instead of {b}");
        }
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{place}");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                assert_same(&format!("{place}[{i}]"), a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let keys = |o: &serde_json::Map<String, Value>| o.keys().cloned().collect::<Vec<_>>();
            assert_eq!(keys(a), keys(b), "{place}");
            for (key, value) in a {
                assert_same(&format!("{place}.{key}"), value, &b[key]);
            }
        }
        _ => assert_eq!(ours, theirs, "{place}"),
    }
}

#[test]
fn agrees_with_the_original() {
    let cases = cases();
    assert!(cases.len() > 25);
    for (name, case) in cases {
        match parse(&name, &case["theme"].to_string()) {
            Ok(theme) => {
                let filled = case
                    .get("filled")
                    .unwrap_or_else(|| panic!("{name}: accepted, but has {}", case["errors"]));
                assert_same(&name, &serde_json::to_value(theme).unwrap(), filled);
            }
            Err(mut ours) => {
                let theirs = case["errors"].as_array().unwrap().iter();
                let mut theirs: Vec<_> = theirs.map(|e| e.as_str().unwrap()).collect();
                // The order of the states differs.
                ours.sort();
                theirs.sort_unstable();
                assert_eq!(ours, theirs, "{name}");
            }
        }
    }
}

#[test]
fn wrong_types_are_errors_not_panics() {
    let folder = cases();
    let (_, full) = folder.iter().find(|(n, _)| n == "layout_complete").unwrap();
    let theme = full["theme"].as_object().unwrap();
    let odd = [
        json!(null),
        json!(0),
        json!(-1e300),
        json!("x"),
        json!([]),
        json!([null, 1, [], {}]),
        json!({}),
        json!({"x": "y", "contentBox": 3, "enabled": true, "states": [1], "mode": []}),
        json!(true),
    ];
    let mut fields: Vec<String> = theme.keys().cloned().collect();
    fields.extend(
        [
            "workingTiers",
            "jugglingTiers",
            "timings",
            "eyeTracking",
            "miniMode",
            "rendering",
            "fileHitBoxes",
            "reactions",
        ]
        .map(String::from),
    );
    for field in fields {
        for value in &odd {
            let mut changed = theme.clone();
            changed.insert(field.clone(), value.clone());
            let _ = parse("odd", &Value::Object(changed.clone()).to_string());
            // And one level down.
            if let Some(Value::Object(inner)) = theme.get(&field) {
                for key in inner.keys() {
                    let mut inner = inner.clone();
                    inner.insert(key.clone(), value.clone());
                    changed.insert(field.clone(), Value::Object(inner));
                    let _ = parse("odd", &Value::Object(changed.clone()).to_string());
                }
            }
        }
    }
    for json in ["", "[]", "null", "{", "3", "\u{feff}{}"] {
        assert!(parse("odd", json).is_err(), "{json}");
    }
}

#[test]
fn refuses_more_than_512_kb() {
    let big = format!("{{\"name\":\"{}\"}}", "a".repeat(MAX_JSON_BYTES));
    assert_eq!(
        parse("big", &big).unwrap_err(),
        ["theme.json exceeds 524288 bytes"]
    );
}

#[test]
fn lists_every_drawing_once() {
    let cases = cases();
    let (_, tiers) = (cases.iter())
        .find(|(n, _)| n == "tiers_out_of_order")
        .unwrap();
    let theme = parse("t", &tiers["theme"].to_string()).unwrap();
    assert_eq!(
        theme.files(),
        [
            "five.svg",
            "four.svg",
            "idle.svg",
            "j.svg",
            "many.svg",
            "one.svg",
            "sleeping.svg",
            "thinking.svg",
            "two.svg",
            "working.svg"
        ]
    );
}
