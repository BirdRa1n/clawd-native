//! Permission requests from Claude Code: what the bubble shows and what goes back.
//! The cases come from `tools/record-permission.cjs`.

use clawd_core::permission::{
    Choice, Request, Route, claude_answer, detail, mcp_label, normalize_suggestions, route,
    suggestion_label, summary,
};
use serde_json::{Value, json};

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/permission_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn texts_match_the_original() {
    for case in cases()["details"].as_array().unwrap() {
        let (tool, input) = (case["tool"].as_str().unwrap(), &case["input"]);
        assert_eq!(summary(tool, input), case["summary"], "{tool} {input}");
        assert_eq!(detail(tool, input), case["detail"], "{tool} {input}");
        let label = case["mcp"].get("display").and_then(Value::as_str);
        assert_eq!(mcp_label(tool).as_deref(), label, "{tool}");
    }
}

#[test]
fn suggestions_match_the_original() {
    for case in cases()["suggestions"].as_array().unwrap() {
        assert_eq!(
            Value::Array(normalize_suggestions(&case["raw"])),
            case["normalized"]
        );
    }
}

#[test]
fn answers_match_the_original() {
    for case in cases()["answers"].as_array().unwrap() {
        let choice = match case["choice"].as_str().unwrap() {
            "allow" => Choice::Allow,
            "deny" => Choice::Deny,
            _ => Choice::Suggestion(case["suggestion"].clone()),
        };
        let body: Value = serde_json::from_str(&claude_answer(&choice).unwrap()).unwrap();
        let expected: Value = serde_json::from_str(case["body"].as_str().unwrap()).unwrap();
        assert_eq!(body, expected, "{choice:?}");
    }
    // A suggestion of a kind Claude Code does not know is no answer.
    assert_eq!(
        claude_answer(&Choice::Suggestion(json!({"type": "other"}))),
        None
    );
}

#[test]
fn suggestion_labels() {
    let rule = |content: &str| json!({"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": content}]});
    let cases = [
        (
            json!({"type": "setMode", "mode": "acceptEdits"}),
            "Auto-accept edits",
            "Aceitar edições automaticamente",
        ),
        (
            json!({"type": "setMode", "mode": "plan"}),
            "Switch to plan mode",
            "Mudar para o modo plano",
        ),
        (
            json!({"type": "setMode", "mode": "custom"}),
            "custom",
            "custom",
        ),
        (
            rule("npm test:*"),
            "Always allow `npm test:*`",
            "Sempre permitir `npm test:*`",
        ),
        (
            rule(&"a".repeat(40)),
            &format!("Always allow `{}…`", "a".repeat(29)),
            &format!("Sempre permitir `{}…`", "a".repeat(29)),
        ),
        (
            json!({"type": "addRules", "toolName": "Read", "ruleContent": "/Users/me/src/**"}),
            "Allow Read in src/",
            "Permitir Read em src/",
        ),
        (
            json!({"type": "addRules"}),
            "Always allow",
            "Sempre permitir",
        ),
    ];
    for (suggestion, english, portuguese) in cases {
        assert_eq!(suggestion_label(&suggestion, false), english);
        assert_eq!(suggestion_label(&suggestion, true), portuguese);
    }
}

fn request(tool: &str) -> Request {
    let body = json!({
        "hook_event_name": "PermissionRequest",
        "session_id": "s1",
        "tool_name": tool,
        "tool_input": {"command": "ls"},
        "permission_suggestions": [{"type": "addRules", "toolName": "Bash", "ruleContent": "ls:*"}],
    });
    Request::parse(body.to_string().as_bytes()).unwrap()
}

#[test]
fn reads_claude_code_requests() {
    let asked = request("Bash");
    assert_eq!(
        (asked.session.as_str(), asked.tool.as_str()),
        ("s1", "Bash")
    );
    assert_eq!(asked.input, json!({"command": "ls"}));
    assert_eq!(asked.suggestions.len(), 1);
    // A missing input is an empty one; a missing tool is "Unknown", as upstream.
    let bare = Request::parse(br#"{"session_id": "s"}"#).unwrap();
    assert_eq!(
        (bare.tool.as_str(), bare.input.clone()),
        ("Unknown", json!({}))
    );
    assert_eq!(bare.session, "s");
    let no_session = Request::parse(br#"{"tool_name": "Bash"}"#).unwrap();
    assert_eq!(no_session.session, "default");
}

#[test]
fn failures_never_answer() {
    // Unreadable bodies are refused before anything is decided.
    for body in [&b"{"[..], b"[]", b"\"text\"", b"null"] {
        assert!(
            Request::parse(body).is_none(),
            "{:?}",
            String::from_utf8_lossy(body)
        );
    }
    let asked = request("Bash");
    // Do Not Disturb and bubbles turned off leave it to the terminal.
    assert_eq!(route(&asked, true, true), Route::Leave);
    assert_eq!(route(&asked, false, false), Route::Leave);
    assert_eq!(route(&asked, false, true), Route::Ask);
    // Another event than a permission request is not ours to answer.
    let other =
        Request::parse(br#"{"hook_event_name": "PreToolUse", "tool_name": "Bash"}"#).unwrap();
    assert_eq!(route(&other, false, true), Route::Leave);
    // Questions and plans wait for task 2.
    for tool in ["AskUserQuestion", "ExitPlanMode"] {
        assert_eq!(route(&request(tool), false, true), Route::Leave, "{tool}");
    }
}

#[test]
fn task_tools_pass_through() {
    for tool in cases()["passthrough"].as_array().unwrap() {
        let tool = tool.as_str().unwrap();
        assert_eq!(route(&request(tool), false, true), Route::Allow, "{tool}");
    }
    // Still only when the owner can be asked at all, as upstream checks Do Not Disturb first.
    assert_eq!(route(&request("TaskCreate"), true, true), Route::Leave);
}
