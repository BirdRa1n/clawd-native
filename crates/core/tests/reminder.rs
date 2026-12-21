//! The destructive-action reminder against the original's verdicts (`tools/record-reminder.cjs`).
//! This port leaves out the original's exceptions and its heredoc-message reading, so it may hold
//! where the original lets a command through, never the other way round.

use clawd_core::reminder::{SCAN_ERROR, evaluate};
use serde_json::{Value, json};

#[test]
fn holds_whatever_the_original_holds() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/reminder_cases.json");
    let cases: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut stricter = 0;
    let mut renamed = 0;
    for case in &cases {
        let tool = case["tool"].as_str().unwrap();
        let input = match case.get("input") {
            Some(input) => input.clone(),
            None => json!({ "command": case["command"] }),
        };
        let got = evaluate(tool, &input);
        let label = format!("{tool} {input}");
        if case["hold"] == true {
            let got = got.unwrap_or_else(|| panic!("should hold: {label}"));
            let want = case["tag"].as_str().unwrap();
            // The original names the first command it does not excuse; this names the first.
            if got.tag != SCAN_ERROR && want != SCAN_ERROR && got.tag != want {
                eprintln!("other tag: {label}: {} for {want}", got.tag);
                renamed += 1;
            }
        } else if case["excused"] == true {
            assert!(
                got.is_some(),
                "an exception the port does not make: {label}"
            );
            stricter += 1;
        } else if let Some(got) = got {
            // Only the heredoc commit message, which the port cannot read.
            assert_eq!(got.tag, SCAN_ERROR, "{label}");
            assert!(input.to_string().contains("<<"), "should not hold: {label}");
            stricter += 1;
        }
    }
    assert!(stricter < 30, "{stricter} stricter verdicts");
    assert!(renamed < 10, "{renamed} other tags");
}

#[test]
fn quoted_and_echoed_text_is_not_a_command() {
    for command in [
        "echo rm -rf x",
        "git commit -m \"rm -rf x; npm publish\"",
        "echo 'DROP TABLE t'",
    ] {
        assert_eq!(
            evaluate("Bash", &json!({ "command": command })),
            None,
            "{command}"
        );
    }
}
