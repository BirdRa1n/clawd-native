//! The quota ring's coins, labels and placement against the original (`tools/record-quota.cjs`).

mod common;

use common::{assert_same, cases};
use extras::ring;
use serde_json::{Value, json};

#[test]
fn coins_and_provider_list() {
    let cases = cases("quota");
    let sources = vec![
        json!({ "sourceKey": "", "host": null, "claudeQuota": { "group": { "claudeFiveHour": { "usedPercent": 40 } } }, "kimiQuota": { "group": { "kimiWeekly": { "usedPercent": 5 } } } }),
        json!({ "sourceKey": "remote:a", "host": "a", "claudeQuota": { "group": { "claudeWeekly": { "usedPercent": 4 } } }, "deepseekQuota": { "group": { "deepseekBalance": { "usedPercent": 0, "amount": 1, "baseline": 2, "currency": "USD" } } } }),
        json!({ "sourceKey": "remote:b", "host": "b", "codexQuota": { "group": {} }, "deepseekQuota": { "group": { "deepseekBalance": { "usedPercent": 0 } } } }),
    ];
    for case in cases["coins"].as_array().unwrap() {
        let (hidden, shown) = (Some(&case["hidden"]), Some(&case["shown"]));
        let got: Vec<Value> = ring::coins(&sources, hidden, shown)
            .into_iter()
            .map(|(source, provider)| json!([source["sourceKey"], provider.key]))
            .collect();
        let label = case.to_string();
        assert_same(&Value::Array(got.clone()), &case["coins"], &label);
        assert_same(&json!(got.len()), &case["count"], &label);
        assert_same(
            &Value::Array(ring::providers(&sources, hidden, shown)),
            &case["list"],
            &label,
        );
    }
}

#[test]
fn labels_and_severity() {
    let cases = cases("quota");
    for case in cases["labels"].as_array().unwrap() {
        let got = ring::window_label(&case["minutes"], case["fallback"].as_str().unwrap());
        assert_eq!(got, case["output"].as_str().unwrap(), "{case}");
    }
    for case in cases["severities"].as_array().unwrap() {
        assert_eq!(
            ring::severity(&case["input"]).name(),
            case["output"].as_str().unwrap(),
            "{case}"
        );
    }
}

#[test]
fn placement() {
    for case in cases("quota")["bounds"].as_array().unwrap() {
        assert_same(
            &ring::bounds(&case["input"]),
            &case["output"],
            &case["input"].to_string(),
        );
    }
}

#[test]
fn an_unmeasured_window_shows_a_dash() {
    assert_eq!(ring::readout(None, false), "—");
    assert_eq!(
        ring::readout(Some(&json!({ "usedPercent": 30 })), true),
        "70%"
    );
    assert_eq!(ring::readout(Some(&json!({})), false), "—");
}
