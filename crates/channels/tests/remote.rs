//! What a remote channel is shown for a permission, recorded from the original's `permission.js`
//! by `tools/record-channels.cjs`, and how its answers become choices.

use channels::Lang;
use channels::remote::{Decision, Entry, Outcome, Payload, Race, Verdict, outcome, payload};
use clawd_core::permission::Choice;
use serde_json::{Value, json};

#[test]
fn payloads_match_the_recording() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("recorded/payloads.json")).unwrap();
    assert_eq!(cases.len(), 120);
    for case in cases {
        let entry = &case["entry"];
        let lang = if case["lang"] == "pt-BR" {
            Lang::Portuguese
        } else {
            Lang::English
        };
        let suggestions = entry["suggestions"].as_array().cloned().unwrap_or_default();
        let asked = Entry {
            agent: entry["agentId"].as_str().unwrap_or("claude-code"),
            tool: entry["toolName"].as_str().unwrap(),
            input: &entry["toolInput"],
            suggestions: &suggestions,
            cwd: case["cwd"].as_str().unwrap(),
            reminder: None,
            review: None,
        };
        let name = case["name"].as_str().unwrap();
        let got = payload(&asked, lang);
        let sent = &case["sent"];
        match (got, sent["kind"].as_str()) {
            (None, None) => {}
            (Some(Payload::Approval(approval)), Some("approval")) => {
                let want = &sent["payload"];
                assert_eq!(approval.title, want["title"], "{name}");
                assert_eq!(approval.detail, want["detail"], "{name}");
                let fields: Vec<Value> = (approval.fields.iter())
                    .map(|(label, value)| json!({"label": label, "value": value}))
                    .collect();
                assert_eq!(Value::from(fields), want["fields"], "{name}");
                let suggestions: Vec<Value> = (approval.suggestions.iter())
                    .map(|(index, label)| json!({"index": index, "label": label}))
                    .collect();
                let none = Value::Array(vec![]);
                let expected = want.get("suggestions").unwrap_or(&none);
                assert_eq!(&Value::from(suggestions), expected, "{name}");
            }
            (Some(Payload::Question(question)), Some("elicitation")) => {
                let want = &sent["payload"];
                assert_eq!(question.title, want["title"], "{name}");
                assert_eq!(question.detail, want["detail"], "{name}");
                assert_eq!(question.agent, want["agentId"], "{name}");
                assert_eq!(question.folder, want["folder"], "{name}");
                let recorded = want["questions"].as_array().unwrap();
                assert_eq!(question.questions.len(), recorded.len());
                for (shown, recorded) in question.questions.iter().zip(recorded) {
                    assert_eq!(shown.question, recorded["question"]);
                    assert_eq!(shown.header, recorded["header"]);
                    assert_eq!(Value::Bool(shown.multi), recorded["multiSelect"]);
                    let labels: Vec<&str> =
                        shown.options.iter().map(|o| o.label.as_str()).collect();
                    let want: Vec<&str> = (recorded["options"].as_array().unwrap().iter())
                        .map(|o| o["label"].as_str().unwrap())
                        .collect();
                    assert_eq!(labels, want);
                }
            }
            (got, kind) => panic!("{name} {}: {kind:?} but {}", case["lang"], got.is_some()),
        }
    }
}

fn request(tool: &str, input: Value, suggestions: Value) -> clawd_core::permission::Request {
    let body = json!({
        "hook_event_name": "PermissionRequest", "session_id": "s", "tool_name": tool,
        "tool_input": input, "permission_suggestions": suggestions,
    });
    clawd_core::permission::Request::parse(body.to_string().as_bytes()).unwrap()
}

#[test]
fn decisions_become_choices_as_the_original() {
    let suggestion = json!({"type": "addRules", "destination": "localSettings", "behavior": "allow",
        "rules": [{"toolName": "Bash", "ruleContent": "npm test"}]});
    let bash = request("Bash", json!({"description": "x"}), json!([suggestion]));
    assert_eq!(
        outcome(&bash, "claude-code", &Decision::Allow),
        Some(Outcome::Choose(Choice::Allow))
    );
    assert_eq!(
        outcome(&bash, "claude-code", &Decision::Deny),
        Some(Outcome::Choose(Choice::Deny))
    );
    let Some(Outcome::Choose(Choice::Suggestion(kept))) =
        outcome(&bash, "claude-code", &Decision::Suggestion(0))
    else {
        panic!()
    };
    assert_eq!(kept["type"], "addRules");
    // An index that does not exist, or an agent without rich approval: no decision.
    assert_eq!(
        outcome(&bash, "claude-code", &Decision::Suggestion(9)),
        None
    );
    assert_eq!(outcome(&bash, "codex", &Decision::Suggestion(0)), None);
    assert_eq!(
        outcome(&bash, "claude-code", &Decision::Answers(vec!["A".into()])),
        None
    );
    // Go to terminal on a tool: nobody said yes or no.
    assert_eq!(
        outcome(&bash, "claude-code", &Decision::Terminal),
        Some(Outcome::Terminal)
    );

    let ask = request(
        "AskUserQuestion",
        json!({"questions": [{"question": "Which?", "options": [{"label": "A"}, {"label": "B"}]}]}),
        json!([]),
    );
    assert_eq!(
        outcome(&ask, "claude-code", &Decision::Answers(vec!["B".into()])),
        Some(Outcome::Choose(Choice::Answers(vec!["B".into()])))
    );
    assert_eq!(
        outcome(&ask, "claude-code", &Decision::Answers(vec![])),
        None
    );
    assert_eq!(outcome(&ask, "claude-code", &Decision::Allow), None);
    // Claude Code's question sent to the terminal keeps the original's deny.
    assert_eq!(
        outcome(&ask, "claude-code", &Decision::Terminal),
        Some(Outcome::Choose(Choice::Deny))
    );
}

#[test]
fn decision_shapes_from_a_channel() {
    assert_eq!(Decision::parse(&json!("allow")), Some(Decision::Allow));
    assert_eq!(Decision::parse(&json!("deny")), Some(Decision::Deny));
    assert_eq!(
        Decision::parse(&json!("terminal")),
        Some(Decision::Terminal)
    );
    assert_eq!(
        Decision::parse(&json!("suggestion:2")),
        Some(Decision::Suggestion(2))
    );
    assert_eq!(
        Decision::parse(&json!({"action": "suggestion", "index": 1})),
        Some(Decision::Suggestion(1))
    );
    for nothing in [
        json!(null),
        json!("yes"),
        json!("suggestion:x"),
        json!({"action": "suggestion", "index": -1}),
        json!(1),
    ] {
        assert_eq!(Decision::parse(&nothing), None, "{nothing}");
    }
}

#[test]
fn the_first_explicit_decision_wins() {
    let mut race = Race::default();
    race.start(7, 2, false);
    // A channel that fails, times out or answers nonsense decides nothing.
    assert_eq!(race.settle(7, None), Verdict::Wait);
    assert_eq!(
        race.settle(7, Some(Outcome::Choose(Choice::Allow))),
        Verdict::Apply(Outcome::Choose(Choice::Allow))
    );
    // Later taps, and taps on finished requests, do nothing.
    assert_eq!(
        race.settle(7, Some(Outcome::Choose(Choice::Deny))),
        Verdict::Wait
    );
    assert_eq!(
        race.settle(8, Some(Outcome::Choose(Choice::Deny))),
        Verdict::Wait
    );
}

#[test]
fn a_desktop_answer_ends_the_race() {
    let mut race = Race::default();
    race.start(1, 1, false);
    assert!(race.finish(1));
    assert!(!race.finish(1));
    assert_eq!(
        race.settle(1, Some(Outcome::Choose(Choice::Allow))),
        Verdict::Wait
    );
}

#[test]
fn with_a_bubble_failed_channels_leave_it_pending() {
    let mut race = Race::default();
    race.start(1, 2, false);
    assert_eq!(race.settle(1, None), Verdict::Wait);
    assert_eq!(race.settle(1, None), Verdict::Wait);
}

#[test]
fn without_a_bubble_failed_channels_hand_it_back_unanswered() {
    let mut race = Race::default();
    race.start(1, 2, true);
    assert_eq!(race.settle(1, None), Verdict::Wait);
    assert_eq!(race.settle(1, None), Verdict::Leave);
    assert_eq!(race.settle(1, None), Verdict::Wait);
}
