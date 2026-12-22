//! Redaction against the original's `redactSecrets`, recorded by `tools/record-channels.cjs`.

use channels::text::{compact, redact, strip_invisible};
use serde_json::Value;

#[test]
fn redaction_matches_the_recording() {
    let cases: Vec<(Value, String)> =
        serde_json::from_str(include_str!("recorded/redact.json")).unwrap();
    assert!(cases.len() > 50);
    for (input, expected) in cases {
        let input = input.as_str().unwrap_or_default();
        assert_eq!(redact(input), expected, "{input:?}");
    }
}

#[test]
fn the_originals_assertions() {
    let leaks = regex::Regex::new(
        "supersecretvalue1234|hunter2secretpass|shh-value1234|dXNlcjpwYXNzd29yZA|abcdef1234567890token|RESPSECRET1234|TAILSECRET1234",
    )
    .unwrap();
    for case in [
        "ANTHROPIC_API_KEY=supersecretvalue1234",
        "password: hunter2secretpass",
        "Authorization: Bearer abcdef1234567890token",
        "{\"api_key\":\"abc\\\"TAILSECRET1234\"}",
    ] {
        let out = redact(case);
        assert!(!leaks.is_match(&out), "{case} -> {out}");
        assert!(out.to_lowercase().contains("redacted"));
    }
    assert_eq!(
        redact("Use basic authentication for the API"),
        "Use basic authentication for the API"
    );
    assert!(redact("open hooks.slack.com and create a webhook").contains("hooks.slack.com"));
}

#[test]
fn compact_text_as_the_original() {
    // compactRemoteApprovalText: control characters and runs of space collapse, then redaction,
    // then a cut with an ellipsis.
    assert_eq!(compact("  a\u{0}\tb\n\nc  ", 200), "a b c");
    assert_eq!(compact("abcdef", 4), "abc…");
    assert_eq!(compact("chat 1234567890", 200), "chat <redacted:id>");
    assert_eq!(compact("", 10), "");
}

#[test]
fn invisible_characters_go() {
    assert_eq!(
        strip_invisible("a\nb\u{2028}c\u{200b}d\u{202e}e\u{feff}"),
        "a b cde"
    );
}
