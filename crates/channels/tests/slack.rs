//! Slack messages replayed from the original's `slack-message-format.js`, and the sender against
//! a fake Slack, ported from the original's `slack-notify-client` tests.

mod common;

use channels::Lang;
use channels::completion::Seen;
use channels::slack::client::{Kind, Options, Report, Slack, api_code, http_code, retryable};
use channels::slack::format::{self, Asked, Permission};
use channels::slack::settings::Credentials;
use channels::telegram::format::Completion;
use common::{Fake, Reply};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WEBHOOK: &str = "https://hooks.slack.com/services/T000/B000/abcdefghijklmnop";
const TOKEN: &str = "xoxb-1234567890-abcdefghijkl";
const WAIT: Duration = Duration::from_secs(5);

fn lang(value: &Value) -> Lang {
    if value == "pt-BR" {
        Lang::Portuguese
    } else {
        Lang::English
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

#[test]
fn messages_match_the_recording() {
    let recorded: Vec<Value> =
        serde_json::from_str(include_str!("recorded/slack-format.json")).unwrap();
    for case in &recorded {
        let lang = lang(&case["lang"]);
        let message = match case["kind"].as_str().unwrap() {
            "completion" => {
                let e = &case["entry"];
                let folder = if e.get("displayFolder").is_some() {
                    text(&e["displayFolder"])
                } else {
                    text(&e["cwd"])
                };
                format::completion(
                    &Completion {
                        session: text(&e["id"]),
                        title: e["displayTitle"].as_str().map(String::from),
                        agent: text(&e["agentId"]),
                        folder: Some(folder),
                        host: e["host"].as_str().map(String::from),
                        interrupted: e["badge"] == "interrupted",
                    },
                    lang,
                )
            }
            "permission" => {
                let p = &case["payload"];
                let questions = (p["questions"].as_array().into_iter().flatten())
                    .map(|q| Asked {
                        header: text(&q["header"]),
                        question: text(&q["question"]),
                        options: (q["options"].as_array().into_iter().flatten())
                            .map(|o| o.as_str().map_or_else(|| text(&o["label"]), String::from))
                            .collect(),
                    })
                    .collect();
                format::permission(
                    &Permission {
                        question: p["kind"] == "question",
                        remote: p["actionTarget"] == "remote",
                        title: text(&p["title"]),
                        tool: text(&p["toolName"]),
                        agent: text(&p["agentId"]),
                        folder: text(&p["folder"]),
                        summary: p["summary"]
                            .as_str()
                            .map_or_else(|| text(&p["detail"]), String::from),
                        questions,
                    },
                    lang,
                )
            }
            _ => format::test(lang),
        };
        let expected = &case["message"];
        assert_eq!(message.text, text(&expected["text"]), "{case}");
        assert_eq!(Value::Array(message.blocks), expected["blocks"], "{case}");
    }
}

#[test]
fn failures_are_classified_as_the_original() {
    assert_eq!(http_code(429), "rate-limited");
    assert_eq!(http_code(401), "unauthorized");
    assert_eq!(http_code(403), "unauthorized");
    assert_eq!(http_code(404), "not-found");
    assert_eq!(http_code(500), "http-500");
    assert_eq!(api_code("ratelimited"), "rate-limited");
    assert_eq!(api_code(" token_revoked "), "unauthorized");
    assert_eq!(api_code("channel_not_found"), "slack-channel_not_found");
    assert_eq!(api_code("Weird Error!!"), "slack-weird-error");
    assert_eq!(api_code(""), "slack-error");
    assert_eq!(
        api_code(&"x".repeat(100)),
        format!("slack-{}", "x".repeat(64))
    );
    for code in [
        "rate-limited",
        "network",
        "timeout",
        "http-503",
        "slack-internal_error",
    ] {
        assert!(retryable(code), "{code}");
    }
    for code in [
        "unauthorized",
        "not-found",
        "http-400",
        "slack-channel_not_found",
    ] {
        assert!(!retryable(code), "{code}");
    }
}

// --- the sender ------------------------------------------------------------------------------

fn options(fake: &Fake) -> Options {
    Options {
        api: fake.url(),
        hooks: fake.url(),
        timeout: Duration::from_millis(500),
        max_queue: 50,
        max_attempts: 4,
        retry_base: Duration::from_millis(20),
        max_retry: Duration::from_millis(400),
    }
}

fn config(extra: Value) -> Value {
    let mut config = json!({"enabled": true, "channelId": "", "notifyOnDone": true,
        "notifyOnError": true, "notifyOnPermission": true, "outputMode": "off"});
    for (key, value) in extra.as_object().unwrap() {
        config[key] = value.clone();
    }
    config
}

fn webhook() -> Credentials {
    Credentials {
        webhook: Some(WEBHOOK.into()),
        bot_token: None,
    }
}

fn start(options: Options, config: Value, credentials: Credentials) -> (Slack, Receiver<Report>) {
    let (send, reports) = channel();
    let send = Mutex::new(send);
    let slack = Slack::start(options, move |report| {
        let _ = send.lock().unwrap().send(report);
    });
    slack.configure(&config, credentials, Lang::English);
    (slack, reports)
}

fn seen(id: &str, interrupted: bool, at: &str) -> Seen {
    Seen {
        completion: Completion {
            session: id.into(),
            title: Some(format!("title {id}")),
            agent: "claude-code".into(),
            folder: Some("proj".into()),
            host: None,
            interrupted,
        },
        finished: true,
        headless: false,
        event: "Stop".into(),
        at: at.into(),
    }
}

fn reports(rx: &Receiver<Report>, count: usize) -> Vec<Report> {
    (0..count)
        .map(|_| rx.recv_timeout(WAIT).expect("report"))
        .collect()
}

fn ok() -> Reply {
    Reply::text(200, "ok")
}

#[test]
fn the_first_look_primes_and_each_event_is_sent_once() {
    let fake = Fake::start(|_| ok());
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.sessions(&[seen("a", false, "1")]);
    assert!(slack.wait_idle(WAIT));
    assert!(fake.seen().is_empty(), "history is not backfilled");
    slack.sessions(&[seen("a", false, "2")]);
    slack.sessions(&[seen("a", false, "2")]);
    let report = reports(&rx, 1);
    assert_eq!(report[0].result, Ok(()));
    assert_eq!(report[0].kind, Kind::Done);
    assert!(slack.wait_idle(WAIT));
    let sent = fake.seen();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].path, "/services/T000/B000/abcdefghijklmnop");
    let body = sent[0].json();
    assert_eq!(body["unfurl_links"], false);
    assert_eq!(body["unfurl_media"], false);
    assert!(body["text"].as_str().unwrap().contains("title a"));
    // Headless sessions and non-completion events are never sent.
    let mut headless = seen("b", false, "3");
    headless.headless = true;
    let mut working = seen("c", false, "3");
    working.event = "PreToolUse".into();
    slack.sessions(&[headless, working]);
    assert!(slack.wait_idle(WAIT));
    assert_eq!(fake.seen().len(), 1);
}

#[test]
fn priming_records_history_and_gates_follow_the_event() {
    let fake = Fake::start(|_| ok());
    let (slack, rx) = start(
        options(&fake),
        config(json!({"notifyOnDone": false})),
        webhook(),
    );
    slack.prime(&[seen("a", false, "1")]);
    slack.sessions(&[seen("a", false, "1"), seen("b", false, "1")]);
    slack.sessions(&[seen("a", false, "1"), seen("b", true, "2")]);
    let report = reports(&rx, 1);
    assert_eq!(report[0].kind, Kind::Error);
    assert_eq!(fake.seen().len(), 1, "the done completion was gated off");
    assert!(
        fake.seen()[0].json()["text"]
            .as_str()
            .unwrap()
            .starts_with("⚠️")
    );
}

#[test]
fn a_disabled_or_unconfigured_notifier_sends_nothing_and_does_not_backfill() {
    let fake = Fake::start(|_| ok());
    let (slack, _rx) = start(options(&fake), config(json!({"enabled": false})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1")]);
    let p = Permission::default();
    assert_eq!(slack.permission(&p, || true), Err("disabled"));
    slack.configure(&config(json!({})), Credentials::default(), Lang::English);
    slack.sessions(&[seen("a", false, "1"), seen("b", false, "1")]);
    assert_eq!(slack.permission(&p, || true), Err("not-configured"));
    slack.configure(&config(json!({})), webhook(), Lang::English);
    slack.sessions(&[seen("a", false, "1"), seen("b", false, "1")]);
    assert!(slack.wait_idle(WAIT));
    assert!(fake.seen().is_empty());
}

#[test]
fn the_bot_transport_posts_to_chat_post_message() {
    let fake = Fake::start(|seen| {
        if seen.json()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("fail")
        {
            Reply::json(200, json!({"ok": false, "error": "channel_not_found"}))
        } else {
            Reply::json(200, json!({"ok": true, "ts": "1.2"}))
        }
    });
    let bot = Credentials {
        webhook: None,
        bot_token: Some(TOKEN.into()),
    };
    let (slack, rx) = start(
        options(&fake),
        config(json!({"channelId": "C0123456789"})),
        bot,
    );
    assert_eq!(slack.send_test(), Ok("bot"));
    let sent = fake.seen();
    assert_eq!(sent[0].path, "/api/chat.postMessage");
    assert_eq!(
        sent[0].header("authorization"),
        Some(format!("Bearer {TOKEN}").as_str())
    );
    assert_eq!(sent[0].json()["channel"], "C0123456789");
    let p = Permission {
        title: "fail".into(),
        ..Permission::default()
    };
    slack.permission(&p, || true).unwrap();
    assert_eq!(
        reports(&rx, 1)[0].result,
        Err("slack-channel_not_found".into())
    );
    assert_eq!(
        fake.seen().len(),
        2,
        "a permanent Slack error is not retried"
    );
}

#[test]
fn credentials_never_leave_in_a_body() {
    let fake = Fake::start(|_| ok());
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    let p = Permission {
        title: format!("leak {WEBHOOK}"),
        tool: WEBHOOK.into(),
        agent: TOKEN.into(),
        folder: TOKEN.into(),
        summary: format!("summary {WEBHOOK}"),
        ..Permission::default()
    };
    slack.permission(&p, || true).unwrap();
    reports(&rx, 1);
    let body = fake.seen()[0].body.clone();
    assert!(
        !body.contains(WEBHOOK) && !body.contains("hooks.slack.com"),
        "{body}"
    );
    assert!(!body.contains(TOKEN), "{body}");
}

#[test]
fn completions_go_one_at_a_time() {
    let (active, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (a, m) = (active.clone(), most.clone());
    let fake = Fake::start(move |_| {
        let now = a.fetch_add(1, Ordering::SeqCst) + 1;
        m.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(30));
        a.fetch_sub(1, Ordering::SeqCst);
        ok()
    });
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.sessions(&[]);
    let all: Vec<Seen> = (0..4).map(|i| seen(&format!("s{i}"), false, "1")).collect();
    slack.sessions(&all);
    reports(&rx, 4);
    assert_eq!(most.load(Ordering::SeqCst), 1);
}

#[test]
fn transient_failures_retry_and_permanent_ones_do_not() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let fake = Fake::start(move |_| match c.fetch_add(1, Ordering::SeqCst) {
        0 => Reply::text(503, "busy"),
        1 => Reply::dropped(),
        _ => ok(),
    });
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1")]);
    assert_eq!(reports(&rx, 1)[0].result, Ok(()));
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    let fake = Fake::start(|_| Reply::text(404, "no_service"));
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1")]);
    assert_eq!(reports(&rx, 1)[0].result, Err("not-found".into()));
    assert_eq!(fake.seen().len(), 1);
    // A give-up is settled: the same event is not queued again.
    slack.sessions(&[seen("a", false, "1")]);
    assert!(slack.wait_idle(WAIT));
    assert_eq!(fake.seen().len(), 1);
}

#[test]
fn retries_are_capped() {
    let fake = Fake::start(|_| Reply::text(500, "down"));
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1")]);
    assert_eq!(reports(&rx, 1)[0].result, Err("http-500".into()));
    assert_eq!(fake.seen().len(), 4);
}

#[test]
fn retry_after_is_honoured_within_the_cap() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let fake = Fake::start(move |_| match c.fetch_add(1, Ordering::SeqCst) {
        0 => Reply::text(429, "slow down").header("Retry-After", "3600"),
        _ => ok(),
    });
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.sessions(&[]);
    let started = Instant::now();
    slack.sessions(&[seen("a", false, "1")]);
    assert_eq!(reports(&rx, 1)[0].result, Ok(()));
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(390), "{took:?}");
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[test]
fn a_stalled_completion_does_not_hold_back_a_permission() {
    let fake = Fake::start(|seen| {
        if seen.json()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("title")
        {
            Reply::text(429, "slow").header("Retry-After", "1")
        } else {
            ok()
        }
    });
    let mut opts = options(&fake);
    opts.max_retry = Duration::from_secs(2);
    let (slack, rx) = start(opts, config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1"), seen("b", false, "1")]);
    std::thread::sleep(Duration::from_millis(50));
    let p = Permission {
        title: "now".into(),
        ..Permission::default()
    };
    let started = Instant::now();
    slack.permission(&p, || true).unwrap();
    let first = rx.recv_timeout(WAIT).unwrap();
    assert_eq!(first.kind, Kind::Permission);
    assert_eq!(first.result, Ok(()));
    assert!(started.elapsed() < Duration::from_millis(800));
}

#[test]
fn lanes_are_bounded_and_drop_the_oldest_waiting_message() {
    let gate = Arc::new(AtomicBool::new(false));
    let g = gate.clone();
    let fake = Fake::start(move |_| {
        while !g.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        ok()
    });
    let mut opts = options(&fake);
    opts.max_queue = 3;
    opts.timeout = Duration::from_secs(5);
    let (slack, rx) = start(opts, config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("s0", false, "1")]);
    fake.wait_for("/services/T000/B000/abcdefghijklmnop", 1, WAIT);
    let more: Vec<Seen> = (0..5)
        .map(|i| seen(&format!("s{}", i + 1), false, "1"))
        .collect();
    let mut all = vec![seen("s0", false, "1")];
    all.extend(more);
    slack.sessions(&all);
    // s1..s3 were dropped as s4 and s5 arrived; the active one stays.
    let dropped = reports(&rx, 3);
    assert!(dropped.iter().all(|r| r.result == Err("queue-full".into())));
    let ids: Vec<&str> = dropped.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["s1", "s2", "s3"]);
    gate.store(true, Ordering::SeqCst);
    let sent = reports(&rx, 3);
    let ids: Vec<&str> = sent.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["s0", "s4", "s5"]);
    // A dropped event is settled, not re-queued by the next snapshot.
    slack.sessions(&all);
    assert!(slack.wait_idle(WAIT));
    assert_eq!(fake.seen().len(), 3);
}

#[test]
fn a_changed_destination_or_switch_cancels_a_queued_message() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let fake = Fake::start(move |_| match c.fetch_add(1, Ordering::SeqCst) {
        0 => Reply::text(429, "slow").header("Retry-After", "1"),
        _ => ok(),
    });
    let mut opts = options(&fake);
    opts.max_retry = Duration::from_millis(300);
    let (slack, rx) = start(opts, config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1")]);
    fake.wait_for("/services/T000/B000/abcdefghijklmnop", 1, WAIT);
    let other = Credentials {
        webhook: Some("https://hooks.slack.com/services/T111/B111/zzzzzzzzzzzzzzzz".into()),
        bot_token: None,
    };
    slack.configure(&config(json!({})), other, Lang::English);
    assert_eq!(reports(&rx, 1)[0].result, Err("stale-config".into()));
    assert_eq!(fake.seen().len(), 1);

    // An unrelated change keeps it; turning its class off cancels it.
    calls.store(0, Ordering::SeqCst);
    slack.configure(&config(json!({})), webhook(), Lang::English);
    slack.sessions(&[seen("b", true, "1")]);
    std::thread::sleep(Duration::from_millis(50));
    slack.configure(
        &config(json!({"notifyOnError": false})),
        webhook(),
        Lang::English,
    );
    assert_eq!(reports(&rx, 1)[0].result, Err("disabled".into()));
}

#[test]
fn a_permission_no_longer_waiting_is_not_sent() {
    let fake = Fake::start(|_| Reply::text(503, "busy"));
    let (slack, rx) = start(options(&fake), config(json!({})), webhook());
    slack.permission(&Permission::default(), || false).unwrap();
    assert_eq!(reports(&rx, 1)[0].result, Err("cancelled".into()));
    assert!(fake.seen().is_empty());
    // Checked again before each retry.
    let waiting = Arc::new(AtomicBool::new(true));
    let w = waiting.clone();
    slack
        .permission(&Permission::default(), move || w.load(Ordering::SeqCst))
        .unwrap();
    fake.wait_for("/services/T000/B000/abcdefghijklmnop", 1, WAIT);
    waiting.store(false, Ordering::SeqCst);
    assert_eq!(reports(&rx, 1)[0].result, Err("cancelled".into()));
    assert!(fake.seen().len() < 4);
}

#[test]
fn send_test_works_while_off_and_reports_a_stable_code() {
    let fake = Fake::start(|_| Reply::text(403, "invalid_token"));
    let (slack, _rx) = start(options(&fake), config(json!({"enabled": false})), webhook());
    assert_eq!(slack.send_test(), Err("unauthorized".into()));
    assert_eq!(fake.seen().len(), 1, "a diagnostic is sent once");
    let body = fake.seen()[0].json();
    assert_eq!(
        body["blocks"][0]["text"]["text"],
        "🦀 Slack notifications connected"
    );
    slack.configure(&config(json!({})), Credentials::default(), Lang::English);
    assert_eq!(slack.send_test(), Err("missing-secret".into()));
}

#[test]
fn timeouts_are_retried_then_reported() {
    let fake = Fake::start(|_| ok().late(Duration::from_millis(400)));
    let mut opts = options(&fake);
    opts.timeout = Duration::from_millis(100);
    opts.max_attempts = 2;
    let (slack, rx) = start(opts, config(json!({})), webhook());
    slack.sessions(&[]);
    slack.sessions(&[seen("a", false, "1")]);
    assert_eq!(reports(&rx, 1)[0].result, Err("timeout".into()));
}
