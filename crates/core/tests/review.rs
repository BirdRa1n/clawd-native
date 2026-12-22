//! The owner's own check. The limits are those of the original's `permission-review-command.js`.

use clawd_core::review::{Command, Ended, Verdict, payload};
use serde_json::{Value, json};

#[test]
fn only_a_short_list_of_texts_is_a_command() {
    let read = |command: Value| Command::from_settings(&command, &json!(5000));
    let got = read(json!(["/usr/bin/gate", "--strict"])).unwrap();
    assert_eq!(got.parts, ["/usr/bin/gate", "--strict"]);
    assert!(read(json!(vec!["x".repeat(4096); 4])).is_some());
    for bad in [
        json!(null),
        json!([]),
        json!("/usr/bin/gate"),
        json!(["/usr/bin/gate", 5]),
        json!(["/usr/bin/gate", ""]),
        json!(["a\u{0}b"]),
        json!(["x".repeat(4097)]),
        json!(vec!["x"; 33]),
        json!(vec!["x".repeat(4096); 5]),
    ] {
        assert_eq!(read(bad.clone()), None, "{bad}");
    }
}

#[test]
fn a_limit_out_of_range_is_five_seconds() {
    let limit = |ms: Value| {
        Command::from_settings(&json!(["x"]), &ms)
            .unwrap()
            .timeout_ms
    };
    assert_eq!(limit(json!(250)), 250);
    assert_eq!(limit(json!(60_000)), 60_000);
    for bad in [
        json!(249),
        json!(60_001),
        json!(300.5),
        json!("300"),
        json!(null),
    ] {
        assert_eq!(limit(bad), 5000);
    }
}

#[test]
fn only_zero_lets_it_go_on() {
    let ended = |code, output| Verdict::new(Ended::Exit(code), output);
    let fine = ended(0, "checked\n");
    assert_eq!((fine.holds, fine.warning), (false, false));
    for code in [1, 3, 127, -1] {
        assert!(ended(code, "").holds && !ended(code, "").warning, "{code}");
    }
    let warned = ended(2, "first\n \u{1b}[31mtouches prod\t!\r\n\n");
    assert!(warned.holds && warned.warning);
    assert_eq!(warned.note.as_deref(), Some("[31mtouches prod\t!"));
    let long = ended(1, &"é".repeat(500)).note.unwrap();
    assert_eq!(long.chars().count(), 160);
    let failed = Verdict::new(Ended::Failed, "allowed\n");
    assert!(failed.holds);
    assert_eq!(failed.note, None);
}

#[test]
fn it_reads_the_request() {
    let text = payload("Bash", &json!({ "command": "ls" }), "codex", "s1", "/w").unwrap();
    let want = json!({
        "tool": "Bash", "toolInput": { "command": "ls" }, "agent": "codex",
        "sessionId": "s1", "cwd": "/w",
    });
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), want);
    let large = json!({ "content": "x".repeat(1024 * 1024) });
    assert_eq!(payload("Write", &large, "codex", "s1", "/w"), None);
}
