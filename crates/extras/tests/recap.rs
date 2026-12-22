//! Recap against the original (`tools/record-recap.cjs`).

mod common;

use common::{assert_same, cases, temp};
use extras::recap::{self, Day, Identity, Input, Recap};
use extras::recap_time::{self as time, Fixed, Zone};
use serde_json::{Value, json};

/// Central European time with summer time, from the last Sunday of March to that of October,
/// at 01:00 UTC.
struct Berlin;

fn last_sunday(year: i64, month: u32) -> i64 {
    let last = time::days_from_civil(year, month, 31);
    last - (last + 4).rem_euclid(7)
}

impl Zone for Berlin {
    fn id(&self) -> &str {
        "Europe/Berlin"
    }

    fn offset_minutes(&self, epoch_ms: i64) -> i32 {
        let (year, ..) = time::civil_from_days(epoch_ms.div_euclid(86_400_000));
        let start = last_sunday(year, 3) * 86_400_000 + 3_600_000;
        let end = last_sunday(year, 10) * 86_400_000 + 3_600_000;
        if (start..end).contains(&epoch_ms) {
            120
        } else {
            60
        }
    }
}

fn zone(id: &str) -> Box<dyn Zone> {
    match id {
        "UTC" => Box::new(Fixed {
            id: "UTC".into(),
            minutes: 0,
        }),
        "America/Sao_Paulo" => Box::new(Fixed {
            id: id.into(),
            minutes: -180,
        }),
        _ => Box::new(Berlin),
    }
}

#[test]
fn metrics_follow_each_agents_policy() {
    let cases = cases("recap");
    for case in cases["metrics"].as_array().unwrap() {
        let i = &case["input"];
        let input = Input {
            agent: i["agentId"].as_str().unwrap(),
            event: i["event"].as_str().unwrap(),
            session_start_source: i["sessionStartSource"].as_str(),
            completion_accepted: i["completionAccepted"] == true,
            subagent: i.get("subagentId").is_some(),
            boundary: i["recapBoundary"].as_str(),
            raw_session_id: i["rawSessionId"].as_str(),
        };
        let got = recap::map_metrics(&input).map_or(Value::Null, |m| json!(m));
        assert_eq!(got, case["output"], "{i}");
    }
    for case in cases["support"].as_array().unwrap() {
        assert_eq!(
            recap::support(case["agentId"].as_str().unwrap()),
            case["output"],
            "{case}"
        );
    }
}

#[test]
fn only_the_allowlist_is_kept() {
    for case in cases("recap")["events"].as_array().unwrap() {
        let got = recap::canonical(&case["input"]);
        match case["output"].get("ok") {
            Some(want) => assert_eq!(got.as_ref(), Some(want), "{}", case["input"]),
            None => assert_eq!(got, None, "{}", case["input"]),
        }
    }
}

#[test]
fn local_time() {
    let cases = cases("recap");
    for case in cases["frozen"].as_array().unwrap() {
        let zone = zone(case["zone"].as_str().unwrap());
        let local = time::local(case["at"].as_i64().unwrap(), zone.as_ref());
        let want = &case["output"];
        assert_eq!(local.date, want["localDate"], "{case}");
        assert_eq!(
            local.hour,
            want["localHour"].as_u64().unwrap() as u32,
            "{case}"
        );
        assert_eq!(
            i64::from(local.offset),
            want["utcOffsetMinutes"].as_i64().unwrap(),
            "{case}"
        );
    }
    for case in cases["days"].as_array().unwrap() {
        let zone = zone(case["zone"].as_str().unwrap());
        let got = time::day_capacities(case["date"].as_str().unwrap(), zone.as_ref()).unwrap();
        let want: Vec<u64> = (case["output"].as_array().unwrap())
            .iter()
            .map(|c| c["minutes"].as_u64().unwrap())
            .collect();
        assert_eq!(got.map(u64::from).to_vec(), want, "{case}");
    }
    for case in cases["addDays"].as_array().unwrap() {
        let got = time::add_days(
            case["date"].as_str().unwrap(),
            case["amount"].as_i64().unwrap(),
        );
        assert_eq!(got.as_deref(), case["output"].as_str(), "{case}");
    }
    for case in cases["badDates"].as_array().unwrap() {
        assert_eq!(
            time::parse_date(case["date"].as_str().unwrap()),
            None,
            "{case}"
        );
    }
    for case in cases["ranges"].as_array().unwrap() {
        let (start, end) = time::range(
            case["period"].as_str().unwrap(),
            case["anchor"].as_str().unwrap(),
        )
        .unwrap();
        assert_eq!(
            json!({ "startDate": start, "endDate": end }),
            case["output"],
            "{case}"
        );
    }
}

#[test]
fn records_hashes_and_daily_sums() {
    let cases = cases("recap");
    let root = temp("recap");
    recap::plant_salt(&root, cases["salt"].as_str().unwrap(), 1_749_990_000_000).unwrap();
    let saopaulo = zone("America/Sao_Paulo");
    let mut recap = Recap::open(&root, 1_750_000_000_000, saopaulo.as_ref()).unwrap();
    for case in cases["hmacs"].as_array().unwrap() {
        let values: Vec<String> = (case["values"].as_array().unwrap()[1..])
            .iter()
            .map(|v| match v {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                Value::Number(n) if n.as_f64() == Some(0.0) => String::new(),
                v => v.to_string(),
            })
            .collect();
        let refs: Vec<&str> = values.iter().map(String::as_str).collect();
        assert_eq!(
            recap.hmac(case["values"][0].as_str().unwrap(), &refs),
            case["output"],
            "{case}"
        );
    }
    let mut days: std::collections::BTreeMap<String, Day> = Default::default();
    for case in cases["built"].as_array().unwrap() {
        let id = &case["identity"];
        let identity = Identity {
            scope_id: id["scopeId"].as_str().map(str::to_owned),
            session_id: id["sessionId"].as_str().map(str::to_owned),
            dedupe_id: id["dedupeId"].as_str().map(str::to_owned),
            session_start_partial: id["sessionStartPartial"] == true,
        };
        let zone = zone(case["zone"].as_str().unwrap_or("America/Sao_Paulo"));
        let record = recap
            .build(&case["event"], &identity, zone.as_ref())
            .unwrap();
        assert_same(&record, &case["record"], &case["event"].to_string());
        let date = record["localDate"].as_str().unwrap().to_owned();
        let shape = time::day_capacities(&date, zone.as_ref()).unwrap();
        days.entry(date).or_default().apply(&record, shape);
    }
    for case in cases["summaries"].as_array().unwrap() {
        let day = &days[case["date"].as_str().unwrap()];
        assert_same(
            &day.to_value(),
            &case["day"],
            case["date"].as_str().unwrap(),
        );
    }
    // Recording and reading back, with the files kept private.
    let now = 1_750_000_200_000;
    let event = json!({ "occurredAt": now - 1000, "agentId": "claude-code", "scope": "local", "metrics": ["activity", "tool-call"], "prompt": "never kept" });
    let identity = Identity {
        session_id: Some("s".into()),
        dedupe_id: Some("d".into()),
        ..Default::default()
    };
    assert!(
        recap
            .record(&event, &identity, now, saopaulo.as_ref())
            .unwrap()
    );
    assert!(
        !recap
            .record(&event, &identity, now, saopaulo.as_ref())
            .unwrap(),
        "duplicate"
    );
    let late = json!({ "occurredAt": now + 10 * 60_000, "agentId": "claude-code", "scope": "local", "metrics": ["activity"] });
    assert!(
        !recap
            .record(&late, &Identity::default(), now, saopaulo.as_ref())
            .unwrap()
    );
    recap.prune_and_flush(now, saopaulo.as_ref()).unwrap();
    let lines = recap.read_day("2025-06-15");
    assert_eq!(lines.len(), 1);
    let text = std::fs::read_to_string(root.join("events/2025-06-15.jsonl")).unwrap();
    assert!(
        !text.contains("never kept") && !text.contains("\"s\""),
        "{text}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&root.join("events/2025-06-15.jsonl")), 0o600);
        assert_eq!(mode(&root.join("events")), 0o700);
        assert_eq!(mode(&root.join("daily-2025-06.json")), 0o600);
    }
    let again = Recap::open(&root, now, saopaulo.as_ref()).unwrap();
    let summary = again.summary("today", now, saopaulo.as_ref()).unwrap();
    let total = summary.total.unwrap();
    assert_eq!((total.activity, total.tool_calls), (1, Some(1)));
    assert_eq!(recap::shown(None), "—");

    use recap::CellState;
    let grid = |period| again.grid(period, now, saopaulo.as_ref()).unwrap();
    let count =
        |grid: &recap::Grid, state| (grid.cells.iter().filter(|cell| cell.state == state)).count();
    // 2025-06-15 was a Sunday.
    for (period, columns, cells, blank) in [
        ("today", 24, 24, 0),
        ("week", 24, 7 * 24, 0),
        ("month", 7, 6 + 30, 6),
        ("year", 31, 12 * 31, 12 * 31 - 365),
    ] {
        let grid = grid(period);
        assert_eq!(
            (grid.columns, grid.cells.len()),
            (columns, cells),
            "{period}"
        );
        assert_eq!(count(&grid, CellState::Blank), blank, "{period}");
        assert_eq!(count(&grid, CellState::Activity), 1, "{period}");
        let busy = (grid.cells.iter()).find(|cell| cell.state == CellState::Activity);
        let busy = busy.unwrap();
        assert_eq!((busy.date.as_str(), busy.count(None)), ("2025-06-15", 1));
        assert_eq!(busy.count(Some("nobody")), 0);
        assert!(count(&grid, CellState::NotStarted) > 0, "{period}");
    }
    assert!(count(&grid("year"), CellState::Future) == 365 - 166);
    assert_eq!([0, 1, 8, 9, 25, 26].map(recap::depth), [0, 1, 1, 2, 2, 3]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_line_with_extra_or_clear_ids_is_cleaned_or_refused() {
    let good = json!({
        "schemaVersion": 1, "occurredAt": 1_750_000_000_000i64, "timeZoneId": "UTC", "utcOffsetMinutes": 0,
        "localDate": "2025-06-15", "localHour": 15, "agentId": "claude-code", "scope": "local",
        "scopeKeyHash": format!("hmac:{}", "a".repeat(43)), "metrics": ["activity"],
        "support": { "sessionsStarted": true, "turnsCompleted": true, "toolCalls": true },
    });
    assert!(recap::normalize_record(&good).is_some());
    let mut extra = good.clone();
    extra["prompt"] = "secret".into();
    assert!(
        !recap::normalize_record(&extra)
            .unwrap()
            .to_string()
            .contains("secret")
    );
    let mut clear = good.clone();
    clear["sessionKeyHash"] = "session-123".into();
    assert!(recap::normalize_record(&clear).is_none());
    let mut wrong_hour = good;
    wrong_hour["localHour"] = 3.into();
    assert!(recap::normalize_record(&wrong_hour).is_none());
}

#[test]
fn old_data_without_its_salt_is_never_mixed() {
    let root = temp("recap-salt");
    let utc = zone("UTC");
    std::fs::create_dir_all(root.join("events")).unwrap();
    std::fs::write(root.join("events/2025-06-15.jsonl"), "{}\n").unwrap();
    assert!(Recap::open(&root, 1_750_000_000_000, utc.as_ref()).is_err());
    Recap::clear(&root).unwrap();
    assert!(Recap::open(&root, 1_750_000_000_000, utc.as_ref()).is_ok());
    std::fs::remove_dir_all(root).unwrap();
}

/// Not a check: what one hook event costs Footprints and the session history. Run with
/// `cargo test --release -p extras --test recap -- --ignored --nocapture`.
#[test]
#[ignore]
fn cost_per_event() {
    use extras::history;
    let root = common::temp("recap-cost");
    let zone = zone("UTC");
    let now = 1_766_300_000_000i64;
    let mut recap = Recap::open(&root.join("recap"), now, zone.as_ref()).unwrap();
    let rounds = 2_000;
    let started = std::time::Instant::now();
    let mut parts = [std::time::Duration::ZERO; 3];
    for i in 0..rounds {
        let event = serde_json::json!({
            "occurredAt": now + i, "agentId": "claude-code", "scope": "local",
            "metrics": ["activity", "tool-call"],
        });
        let identity = extras::recap::Identity {
            session_id: Some(format!("s{}", i % 5)),
            dedupe_id: Some(format!("tool-call:t{i}")),
            ..Default::default()
        };
        let t = std::time::Instant::now();
        recap
            .record(&event, &identity, now + i, zone.as_ref())
            .unwrap();
        parts[0] += t.elapsed();
        let t = std::time::Instant::now();
        recap.flush().unwrap();
        parts[1] += t.elapsed();
        let t = std::time::Instant::now();
        let body = history::Body {
            agent: "claude-code",
            session: "s1",
            event: "PreToolUse",
            state: "working",
            cwd: Some("/work/project"),
            ..history::Body::default()
        };
        history::record(
            &root.join("history"),
            &body,
            &history::Profile::Default,
            (now + i) as f64,
            None,
        );
        parts[2] += t.elapsed();
    }
    let each = started.elapsed() / rounds as u32;
    let journal: u64 = (std::fs::read_dir(root.join("recap/events"))
        .unwrap()
        .flatten())
    .map(|f| f.metadata().unwrap().len())
    .sum();
    let parts = parts.map(|part| part / rounds as u32);
    println!("record, flush, history: {parts:?}");
    println!("per event: {each:?}; journal after {rounds} events: {journal} bytes");
    std::fs::remove_dir_all(root).unwrap();
}
