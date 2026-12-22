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

fn claude(five: Value, week: Value) -> Vec<Value> {
    vec![json!({ "sourceKey": "", "host": null, "claudeQuota": {
        "group": { "claudeFiveHour": five, "claudeWeekly": week }, "lastSeenAt": 1_000_000,
    } })]
}

#[test]
fn the_number_is_the_short_window_until_the_other_is_close_to_its_end() {
    let read = |five: f64, week: f64| {
        let sources = claude(
            json!({ "usedPercent": five, "windowMinutes": 300 }),
            json!({ "usedPercent": week, "windowMinutes": 10_080 }),
        );
        let coin = ring::read(&sources, None, None, 1_000_000.0).remove(0);
        (
            coin.number(false),
            coin.windows[coin.headline].label.clone(),
        )
    };
    assert_eq!(read(30.0, 40.0), ("30%".into(), "5h".into()));
    assert_eq!(read(30.0, 90.0), ("90%".into(), "7d".into()));
    assert_eq!(read(95.0, 90.0), ("95%".into(), "5h".into()));
}

#[test]
fn an_ended_window_is_empty_and_an_old_report_is_grey() {
    let sources = claude(
        json!({ "usedPercent": 90, "resetAt": 1_000_500 }),
        json!({ "usedPercent": 70 }),
    );
    let coin = ring::read(&sources, None, None, 1_001_000.0).remove(0);
    let [five, week] = &coin.windows[..] else {
        panic!("two rings");
    };
    assert!(five.reset && five.used == 0.0 && !week.reset);
    assert_eq!(coin.arc(five, false).fill, None);
    assert_eq!(coin.arc(five, true).fill.unwrap().0, 1.0);
    let (share, (colour, _)) = coin.arc(week, false).fill.unwrap();
    assert_eq!((share, colour), (0.7, [0xfb, 0xbf, 0x24]));
    assert!((coin.arc(week, true).fill.unwrap().0 - 0.3).abs() < 1e-9);

    let old = ring::read(&sources, None, None, 1_000_000.0 + 301_000.0).remove(0);
    assert!(old.is_stale());
    // An old alert is not an alert.
    let (_, (colour, _)) = old.arc(&old.windows[1], false).fill.unwrap();
    assert_eq!(colour, [0xae, 0xb6, 0xc4]);
}

#[test]
fn money_and_machines() {
    let mut sources = claude(json!({ "usedPercent": 1 }), Value::Null);
    let balance = json!({ "usedPercent": 25, "amount": 7.5, "baseline": 10, "currency": "USD" });
    sources.push(
        json!({ "sourceKey": "remote:a", "host": "a", "deepseekQuota": {
        "group": { "deepseekBalance": balance }, "lastSeenAt": 1_000_000,
    } }),
    );
    let coins = ring::read(&sources, None, None, 1_000_000.0);
    assert!(coins.iter().all(|coin| coin.names_host));
    assert_eq!(coins[1].number(true), "$7.50");
    assert_eq!(coins[1].host.as_deref(), Some("a"));
    assert_eq!(
        coins[1].arc(&coins[1].windows[0], false).fill.unwrap().0,
        0.75
    );
    let alone = ring::read(&sources[..1], None, None, 1_000_000.0);
    assert!(!alone[0].names_host && alone[0].windows.len() == 1);
}
