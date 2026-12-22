//! Quota alerts against the original's stories (`tools/record-quota.cjs`).

mod common;

use common::{assert_same, cases, temp};
use extras::alerts::{Alerts, Config, normalize_thresholds};
use serde_json::{Value, json};

#[test]
fn thresholds() {
    for case in cases("quota")["thresholds"].as_array().unwrap() {
        let got = json!(normalize_thresholds(&case["input"]));
        assert_same(&got, &case["output"], &case["input"].to_string());
    }
}

#[test]
fn stories() {
    for story in cases("quota")["alerts"].as_array().unwrap() {
        let name = story["name"].as_str().unwrap();
        let dir = temp("alerts");
        let path = dir.join("quota-alert-history.json");
        if let Some(history) = story["history"].as_str() {
            std::fs::write(&path, history).unwrap();
        }
        let start = 1_750_000_000_000.0;
        let mut alerts = Alerts::open(Some(&path), start);
        let mut answer = true;
        let mut now = start;
        for (at, step) in story["steps"].as_array().unwrap().iter().enumerate() {
            now = step["now"].as_f64().unwrap();
            if let Some(a) = step["answer"].as_bool() {
                answer = a;
            }
            let base = &story["config"];
            let over = &step["config"];
            let pick = |key: &str| {
                if over.get(key).is_some() {
                    over[key].clone()
                } else {
                    base[key].clone()
                }
            };
            let config = Config {
                enabled: pick("enabled") == true,
                thresholds: pick("thresholds"),
                recovery: pick("recoveryEnabled") == true,
                suppressed: pick("suppressed") == true,
            };
            let mut asked = Vec::new();
            let delivered = alerts.observe(
                step["snapshot"].as_array().unwrap(),
                &config,
                now,
                &mut |event: &Value| {
                    asked.push(event.clone());
                    answer
                },
            );
            let label = format!("{name}, step {at}");
            assert_same(&Value::Array(delivered), &step["delivered"], &label);
            assert_same(&Value::Array(asked), &step["asked"], &label);
        }
        alerts.flush(now).unwrap();
        if !story["saved"].is_null() {
            let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_same(&saved, &story["saved"], name);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn a_foreign_or_huge_history_is_ignored() {
    let dir = temp("alerts-file");
    let path = dir.join("history.json");
    let now = 1_750_000_000_000.0;
    std::fs::write(&path, json!({ "version": 1, "records": [
        { "key": "not-hex", "resetAt": now + 1.0, "observedAt": now - 1.0, "remainingPercent": 5 },
        { "key": "a".repeat(64), "resetAt": now + 1.0, "observedAt": now + 5.0, "remainingPercent": 5 },
        { "key": "b".repeat(64), "resetAt": now + 1.0, "observedAt": now - 1.0, "remainingPercent": 500 },
    ] }).to_string()).unwrap();
    let alerts = Alerts::open(Some(&path), now);
    assert_eq!(alerts.saved()["records"], json!([]));
    std::fs::write(&path, " ".repeat(300 * 1024)).unwrap();
    let alerts = Alerts::open(Some(&path), now);
    assert_eq!(alerts.saved()["records"], json!([]));
    std::fs::remove_dir_all(dir).unwrap();
}
