//! Quota buckets, Claude's limits and the account store, against the original
//! (`tools/record-quota.cjs`).

mod common;

use common::{assert_same, cases, temp};
use extras::quota::{self, Provider, Store};
use serde_json::{Value, json};

fn opt(value: Option<Value>) -> Value {
    value.unwrap_or(Value::Null)
}

#[test]
fn buckets_groups_and_anchors() {
    let cases = cases("quota");
    for case in cases["buckets"].as_array().unwrap() {
        let got = opt(quota::normalize_bucket(&case["input"]).map(|b| b.to_value()));
        assert_same(&got, &case["output"], &case["input"].to_string());
    }
    for case in cases["groups"].as_array().unwrap() {
        let fields: Vec<&str> = (case["fields"].as_array().unwrap())
            .iter()
            .map(|f| f.as_str().unwrap())
            .collect();
        let got =
            opt(quota::normalize_group(&case["input"], &fields).map(|g| quota::group_value(&g)));
        assert_same(&got, &case["output"], &case["input"].to_string());
    }
    for case in cases["anchors"].as_array().unwrap() {
        let now = case["now"].as_f64().unwrap();
        let got = opt(quota::anchor_relative_reset(&case["seconds"], now).map(Value::from));
        assert_same(&got, &case["output"], &case.to_string());
    }
    for case in cases["balances"].as_array().unwrap() {
        assert_eq!(
            quota::drawable_balance(&case["input"]),
            case["output"].as_bool().unwrap(),
            "{}",
            case["input"]
        );
    }
}

#[test]
fn claude_status_line() {
    for case in cases("quota")["statuslines"].as_array().unwrap() {
        let input = &case["input"];
        let label = input.to_string();
        let got = opt(quota::claude_rate_limits(input).map(|g| quota::group_value(&g)));
        assert_same(&got, &case["quota"], &label);
        assert_same(
            &opt(quota::claude_model_label(input).map(Value::from)),
            &case["label"],
            &label,
        );
        assert_same(
            &opt(quota::claude_model_id(input).map(Value::from)),
            &case["modelId"],
            &label,
        );
    }
}

#[test]
fn codex_session_log() {
    for case in cases("quota")["codexLimits"].as_array().unwrap() {
        let now = 1_700_000_000_000.0;
        let got = quota::codex_rate_limits(&case["limits"], case["spark"] == true, now, now);
        let got = opt(got.map(|(provider, group)| {
            serde_json::json!({ "providerKey": provider, "quota": quota::group_value(&group) })
        }));
        assert_same(&got, &case["output"], &case["limits"].to_string());
    }
}

#[test]
fn account_store_stories() {
    for story in cases("quota")["stories"].as_array().unwrap() {
        let name = story["name"].as_str().unwrap();
        let dir = temp("store");
        let path = dir.join("account-quota.json");
        match &story["file"] {
            Value::Null => {}
            Value::String(text) => std::fs::write(&path, text).unwrap(),
            file => std::fs::write(&path, file.to_string()).unwrap(),
        }
        let start = story["startAt"].as_f64().unwrap();
        let mut store = Store::open(Some(&path), start);
        for (at, step) in story["steps"].as_array().unwrap().iter().enumerate() {
            let now = step["now"].as_f64().unwrap();
            let label = format!("{name}, step {at}");
            let got = if let Some(update) = step.get("update") {
                let outcome = store.update(update[0].as_str(), &update[1], now);
                json!({ "accepted": outcome.accepted, "changed": outcome.changed })
            } else if let Some(provider) = step.get("clear") {
                Value::from(store.clear_provider(provider.as_str().unwrap()))
            } else if step.get("flush").is_some() {
                store.saved()
            } else {
                Value::Array(store.snapshot(now, step["merge"] == true))
            };
            assert_same(&got, &step["result"], &label);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn the_file_is_private_and_read_back() {
    let dir = temp("store-file");
    let path = dir.join("account-quota.json");
    let now = 1_750_000_000_000.0;
    let mut store = Store::open(Some(&path), now);
    let report = json!({ "claudeQuota": { "claudeWeekly": { "usedPercent": 12, "resetAt": now + 3_600_000.0 } } });
    assert!(store.update(None, &report, now).changed);
    store.flush().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let mut again = Store::open(Some(&path), now + 1000.0);
    assert_eq!(
        again.snapshot(now + 1000.0, false),
        store.snapshot(now + 1000.0, false)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// A provider that answers from a recorded response, as the other agents' sources will.
struct Recorded {
    answers: Vec<Result<Value, String>>,
}

impl Provider for Recorded {
    fn key(&self) -> &str {
        "kimiQuota"
    }

    fn fetch(&mut self, _now_ms: f64) -> Result<Value, String> {
        self.answers.remove(0)
    }
}

#[test]
fn providers_plug_in() {
    let now = 1_750_000_000_000.0;
    let mut store = Store::open(None, now);
    let mut provider = Recorded {
        answers: vec![
            Ok(
                json!({ "kimiWeekly": { "usedPercent": 41, "windowMinutes": 10080, "resetAt": now + 3_600_000.0 } }),
            ),
            Err("offline".into()),
        ],
    };
    assert!(quota::poll(&mut store, &mut provider, now).unwrap().changed);
    assert!(quota::poll(&mut store, &mut provider, now + 1.0).is_err());
    let snapshot = store.snapshot(now + 2.0, false);
    assert_eq!(
        snapshot[0]["kimiQuota"]["group"]["kimiWeekly"]["usedPercent"],
        41
    );
}
