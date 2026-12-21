//! Feishu/Lark cards and taps replayed from the original's `feishu-approval-client.js`.

use channels::Lang;
use channels::feishu::cards::{
    self, Answers, Context, Ended, Pick, Questions, Source, Step, approval_tap, question_tap,
};
use channels::remote::{Approval, Elicitation};
use clawd_core::permission::{Question, QuestionOption};
use serde_json::Value;

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn context(case: &Value) -> Context {
    Context {
        lang: if case["lang"] == "pt-BR" {
            Lang::Portuguese
        } else {
            Lang::English
        },
        lark: case["platform"] == "lark",
    }
}

fn approval(payload: &Value) -> Approval {
    Approval {
        title: text(&payload["title"]),
        detail: text(&payload["detail"]),
        fields: Vec::new(),
        suggestions: (payload["suggestions"].as_array().into_iter().flatten())
            .map(|s| (s["index"].as_u64().unwrap() as usize, text(&s["label"])))
            .collect(),
        agent: text(&payload["agentId"]),
        tool: String::new(),
        folder: String::new(),
        summary: String::new(),
    }
}

fn elicitation(payload: &Value) -> Elicitation {
    Elicitation {
        title: text(&payload["title"]),
        detail: text(&payload["detail"]),
        agent: text(&payload["agentId"]),
        folder: text(&payload["folder"]),
        questions: (payload["questions"].as_array().into_iter().flatten())
            .map(|q| Question {
                header: text(&q["header"]),
                question: text(&q["question"]),
                multi: q["multiSelect"] == true,
                options: (q["options"].as_array().into_iter().flatten())
                    .map(|o| QuestionOption {
                        label: text(&o["label"]),
                        description: text(&o["description"]),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn outcome(value: &Value) -> (Ended, Option<Source>, Option<String>) {
    let (decision, source, label) = match value {
        Value::String(d) => (d.as_str(), "", None),
        _ => (
            value["decision"].as_str().unwrap(),
            value["source"].as_str().unwrap_or_default(),
            value["actionLabel"].as_str().map(String::from),
        ),
    };
    let ended = match decision {
        "deny" => Ended::Deny,
        "terminal" => Ended::Terminal,
        "no-decision" => Ended::Cancelled,
        "elicitation-submit" => Ended::Submitted,
        d if d.starts_with("suggestion:") => Ended::Suggestion,
        _ => Ended::Allow,
    };
    let source = match source {
        "desktop" => Some(Source::Desktop),
        "feishu" => Some(Source::Feishu),
        "remote" => Some(Source::Remote),
        _ => None,
    };
    (ended, source, label)
}

fn answers(value: &Value) -> Answers {
    (value.as_object().unwrap().iter())
        .map(|(k, v)| (k.parse().unwrap(), text(v)))
        .collect()
}

#[test]
fn cards_match_the_recording() {
    let file: Value = serde_json::from_str(include_str!("recorded/feishu-cards.json")).unwrap();
    for case in file["cards"].as_array().unwrap() {
        let cx = context(case);
        let payload = &case["payload"];
        let got = match case["kind"].as_str().unwrap() {
            "approval" => cards::approval(&approval(payload), "fs_1", cx).unwrap(),
            "status" => {
                let (ended, source, label) = outcome(&case["outcome"]);
                cards::approval_status(&approval(payload), &ended, source, label.as_deref(), cx)
            }
            "question" => {
                let questions = Questions::new(&elicitation(payload)).unwrap();
                let position = case["questionIndex"].as_u64().unwrap() as usize;
                cards::questions(
                    &questions,
                    "fsq_1",
                    position,
                    &answers(&case["answers"]),
                    cx,
                )
            }
            _ => {
                let questions = Questions::new(&elicitation(payload)).unwrap();
                let (ended, source, _) = outcome(&case["outcome"]);
                cards::questions_status(&questions, &ended, source, cx)
            }
        };
        assert_eq!(got, case["card"], "{case}");
    }
}

#[test]
fn taps_match_the_recording() {
    let file: Value = serde_json::from_str(include_str!("recorded/feishu-cards.json")).unwrap();
    let questions = Questions::new(&elicitation(&file["questions"])).unwrap();
    for case in file["events"].as_array().unwrap() {
        let event = &case["event"];
        for (id_type, expected) in [
            ("open_id", &case["approval"]),
            ("user_id", &case["approvalUser"]),
        ] {
            let got = approval_tap(event, id_type);
            match expected {
                Value::Null => assert_eq!(got, None, "{case}"),
                e => {
                    let got = got.unwrap();
                    assert_eq!(got.operator, text(&e["operatorId"]), "{case}");
                    assert_eq!(got.request, text(&e["requestId"]), "{case}");
                    let decision = text(&e["decision"]);
                    let want = match decision.as_str() {
                        "allow" => Pick::Allow,
                        "deny" => Pick::Deny,
                        "terminal" => Pick::Terminal,
                        d => Pick::Suggestion(d["suggestion:".len()..].parse().unwrap()),
                    };
                    assert_eq!(got.what, want, "{case}");
                }
            }
        }
        let got = question_tap(event, &questions.asked, "open_id");
        match &case["question"] {
            Value::Null => assert_eq!(got, None, "{case}"),
            e => {
                let got = got.unwrap();
                assert_eq!(got.operator, text(&e["operatorId"]), "{case}");
                let d = &e["decision"];
                let want = if d == "terminal" {
                    Step::Terminal
                } else if d["type"] == "elicitation-back" {
                    Step::Back(d["questionIndex"].as_i64().unwrap())
                } else {
                    Step::Answer {
                        position: d["questionIndex"].as_i64().unwrap(),
                        last: d["final"] == true,
                        answers: answers(&d["answers"]),
                    }
                };
                assert_eq!(got.what, want, "{case}");
            }
        }
    }
}
