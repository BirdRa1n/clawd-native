use extras::quota_lines::sections;
use serde_json::json;

const NOW: f64 = 1_750_000_000_000.0;

#[test]
fn each_provider_has_its_lines() {
    let sources = [
        json!({
            "host": null,
            "antigravityQuota": { "lastSeenAt": NOW, "group": {
                "geminiFiveHour": { "usedPercent": 25, "resetAt": NOW + 60_000.0 },
                "thirdPartyWeekly": { "usedPercent": 10 },
            }},
            "claudeQuota": { "lastSeenAt": NOW - 600_000.0, "group": {
                "claudeFiveHour": { "usedPercent": 80, "resetAt": NOW - 1.0 },
                "claudeWeekly": { "usedPercent": 40, "resetAt": NOW + 9e8, "windowMinutes": 10080 },
            }},
            "deepseekQuota": { "lastSeenAt": NOW, "group": {
                "deepseekBalance": { "usedPercent": 50, "amount": 5, "baseline": 10, "currency": "USD" },
            }},
        }),
        json!({ "host": "devbox", "claudeQuota": { "group": {} } }),
    ];
    let found = sections(&sources, NOW);
    let names: Vec<_> = found.iter().map(|section| section.provider).collect();
    assert_eq!(names, ["antigravityQuota", "claudeQuota", "deepseekQuota"]);
    let groups: Vec<_> = found[0].lines.iter().map(|line| line.group).collect();
    assert_eq!(groups, [Some(0), Some(1)]);
    assert!(found[0].lines[0].named);
    let claude = &found[1].lines[0];
    assert_eq!(claude.old_ms, Some(600_000.0));
    // Its window began again.
    assert_eq!(
        (claude.windows[0].used, claude.windows[0].reset_at),
        (0.0, None)
    );
    assert_eq!(claude.windows[1].label.as_deref(), Some("7d"));
    assert!(claude.windows[1].by_date && !claude.windows[0].by_date);
    let money = found[2].lines[0].windows[0].balance.clone().unwrap();
    assert_eq!(money, ["$5.00", "$10.00"]);
    assert!(sections(&[], NOW).is_empty());
}
