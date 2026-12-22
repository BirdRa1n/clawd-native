//! Permission requests from Claude Code: what the bubble shows and what goes back.
//! The cases come from `tools/record-permission.cjs`.

use clawd_core::permission::{
    Choice, Kind, Request, Route, claude_answer, detail, mcp_label, normalize_suggestions,
    questions, route, suggestion_label, summary,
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
        let asked = request("Bash");
        let body: Value = serde_json::from_str(&claude_answer(&asked, &choice).unwrap()).unwrap();
        let expected: Value = serde_json::from_str(case["body"].as_str().unwrap()).unwrap();
        assert_eq!(body, expected, "{choice:?}");
    }
    // A suggestion of a kind Claude Code does not know is no answer.
    assert_eq!(
        claude_answer(
            &request("Bash"),
            &Choice::Suggestion(json!({"type": "other"}))
        ),
        None
    );
    // Answers and feedback belong to questions and plans only.
    let asked = request("Bash");
    assert_eq!(
        claude_answer(&asked, &Choice::Answers(vec!["A".into()])),
        None
    );
    assert_eq!(
        claude_answer(&asked, &Choice::Feedback("Change it".into())),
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

fn asking(tool: &str, input: &Value) -> Request {
    let body =
        json!({"hook_event_name": "PermissionRequest", "tool_name": tool, "tool_input": input});
    Request::parse(body.to_string().as_bytes()).unwrap()
}

fn parsed(body: Option<String>) -> Option<Value> {
    body.map(|body| serde_json::from_str(&body).unwrap())
}

fn expected(case: &Value) -> Option<Value> {
    case.as_str()
        .map(|body| serde_json::from_str(body).unwrap())
}

#[test]
fn question_shapes_match_the_original() {
    for case in cases()["questions"].as_array().unwrap() {
        let input = &case["input"];
        match questions(input) {
            Ok(shown) => {
                assert_eq!(case["ok"], true, "{input}");
                let want = case["shown"].as_array().unwrap();
                assert_eq!(shown.len(), want.len());
                for (got, want) in shown.iter().zip(want) {
                    assert_eq!(got.header, want["header"], "{input}");
                    assert_eq!(got.question, want["question"], "{input}");
                    assert_eq!(got.multi, want["multiSelect"], "{input}");
                    let options = want["options"].as_array().unwrap();
                    assert_eq!(got.options.len(), options.len());
                    for (option, want) in got.options.iter().zip(options) {
                        assert_eq!(option.label, want["label"]);
                        assert_eq!(option.description, want["description"]);
                    }
                }
            }
            Err(reason) => assert_eq!(case["reason"], reason, "{input}"),
        }
    }
}

#[test]
fn unsupported_question_goes_back() {
    for case in cases()["questions"].as_array().unwrap() {
        let asked = asking("AskUserQuestion", &case["input"]);
        let want = if case["ok"] == true {
            Route::Ask
        } else {
            Route::Leave
        };
        assert_eq!(route(&asked, false, true), want, "{}", case["input"]);
        // Bubbles turned off do not silence a question: Claude Code would wait on it.
        assert_eq!(route(&asked, false, false), want);
        assert_eq!(route(&asked, true, true), Route::Leave);
    }
    assert_eq!(Kind::of("AskUserQuestion"), Kind::Question);
    assert_eq!(Kind::of("ExitPlanMode"), Kind::Plan);
    assert_eq!(Kind::of("Bash"), Kind::Tool);
}

#[test]
fn question_answers_match() {
    for case in cases()["question_answers"].as_array().unwrap() {
        let asked = asking("AskUserQuestion", &case["input"]);
        let count = asked.input["questions"].as_array().unwrap().len();
        // The bubble gives one answer per question, in order; a missing one is empty.
        let given = &case["answers"];
        let answers: Option<Vec<String>> = if given.as_object().unwrap().len() != count {
            None
        } else {
            (0..count)
                .map(|i| given[i.to_string()].as_str().map(str::to_owned))
                .collect()
        };
        let body = answers.and_then(|answers| claude_answer(&asked, &Choice::Answers(answers)));
        assert_eq!(parsed(body), expected(&case["body"]), "{given}");
    }
    // Allow alone never answers a question: it would run with no answers.
    let asked = asking("AskUserQuestion", &cases()["question_answers"][0]["input"]);
    assert_eq!(claude_answer(&asked, &Choice::Allow), None);
}

#[test]
fn plan_answers_match() {
    let plans = &cases()["plans"];
    let asked = asking("ExitPlanMode", &plans["input"]);
    assert_eq!(route(&asked, false, true), Route::Ask);
    assert_eq!(
        route(&asked, false, false),
        Route::Ask,
        "a plan is not a permission"
    );
    assert_eq!(
        parsed(claude_answer(&asked, &Choice::Allow)),
        expected(&plans["approve"])
    );
    for case in plans["feedback"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap().to_string();
        assert_eq!(
            parsed(claude_answer(&asked, &Choice::Feedback(text))),
            expected(&case["body"])
        );
    }
    // Without the exact plan Claude Code sent, Approve is no answer at all.
    let bare = Request::parse(br#"{"tool_name": "ExitPlanMode", "tool_input": "plan"}"#).unwrap();
    assert_eq!(claude_answer(&bare, &Choice::Allow), None);
    assert_eq!(
        parsed(claude_answer(&bare, &Choice::Deny)),
        Some(
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "deny"}}})
        )
    );
}

#[test]
fn a_hotkey_denies_with_the_originals_words() {
    let asked =
        Request::parse(br#"{"tool_name": "Bash", "tool_input": {"command": "ls"}}"#).unwrap();
    let because = Choice::DenyBecause("Denied via hotkey".into());
    assert_eq!(
        parsed(claude_answer(&asked, &because)),
        Some(
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest",
            "decision": {"behavior": "deny", "message": "Denied via hotkey"}}})
        )
    );
}

#[test]
fn a_request_says_which_agent_asks() {
    assert_eq!(request("Bash").agent, None);
    let body = json!({"session_id": "codex:s", "tool_name": "shell", "agent_id": "codex"});
    let codex = Request::parse(body.to_string().as_bytes()).unwrap();
    assert_eq!(codex.agent.as_deref(), Some("codex"));
    assert_eq!(codex.session, "codex:s");
}
