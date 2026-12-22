//! The HTTP client against a fake server: timeouts, drops, errors and redirects are failures
//! that never carry the address or the body.

mod common;

use channels::http::{Failure, Http};
use common::{Fake, Reply};
use serde_json::json;
use std::time::Duration;

#[test]
fn posts_json_and_reads_json() {
    let fake = Fake::start(|seen| Reply::json(200, json!({"ok": true, "echo": seen.json()})));
    let http = Http::new();
    let reply = http
        .post_json(
            &format!("{}/a", fake.url()),
            &[("Authorization", "Bearer s")],
            &json!({"x": 1}),
            Duration::from_secs(5),
        )
        .unwrap();
    assert_eq!(reply.status, 200);
    assert_eq!(reply.json["echo"]["x"], 1);
    let seen = &fake.seen()[0];
    assert_eq!(seen.method, "POST");
    assert_eq!(seen.header("authorization"), Some("Bearer s"));
    assert!(
        seen.header("content-type")
            .unwrap()
            .starts_with("application/json")
    );
}

#[test]
fn a_late_answer_is_a_timeout() {
    let fake = Fake::start(|_| Reply::json(200, json!({})).late(Duration::from_millis(800)));
    let failed = Http::new()
        .get(
            &format!("{}/slow", fake.url()),
            &[],
            Duration::from_millis(200),
        )
        .unwrap_err();
    assert_eq!(failed, Failure::Timeout);
}

#[test]
fn a_dropped_connection_is_a_network_failure() {
    let fake = Fake::start(|_| Reply::dropped());
    let failed = Http::new()
        .get(&format!("{}/x", fake.url()), &[], Duration::from_secs(2))
        .unwrap_err();
    assert_eq!(failed, Failure::Network);
    assert_eq!(
        Http::new()
            // Windows tries a closed port again for two seconds.
            .get("http://127.0.0.1:1/x", &[], Duration::from_secs(10))
            .unwrap_err(),
        Failure::Network
    );
}

#[test]
fn errors_keep_their_status_and_body() {
    let fake = Fake::start(|_| Reply::json(429, json!({"ok": false})).header("Retry-After", "7"));
    let reply = Http::new()
        .get(&format!("{}/x", fake.url()), &[], Duration::from_secs(2))
        .unwrap();
    assert_eq!(reply.status, 429);
    assert_eq!(reply.retry_after, Some(Duration::from_secs(7)));
    assert_eq!(reply.json["ok"], false);
}

#[test]
fn redirects_are_never_followed() {
    let target = Fake::start(|_| Reply::json(200, json!({})));
    let location = format!("{}/stolen", target.url());
    let fake = Fake::start(move |_| Reply::text(302, "").header("Location", &location));
    let result = Http::new().post_json(
        &format!("{}/x", fake.url()),
        &[("Authorization", "Bearer s")],
        &json!({}),
        Duration::from_secs(2),
    );
    assert!(matches!(result, Ok(ref reply) if reply.status == 302) || result.is_err());
    assert!(target.seen().is_empty(), "the redirect was followed");
}

#[test]
fn a_failure_shows_no_address() {
    let text = format!("{:?} {}", Failure::Network, Failure::Timeout);
    assert!(!text.contains("127.0.0.1"));
}
