//! What permission automation does with a Claude Code request, as the original decides.
//! The cases come from `tools/record-automation.cjs`.

use clawd_core::automation::{Action, Intent, Mode, classify, evaluate};
use clawd_core::permission::Kind;
use serde_json::Value;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/automation_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn policy_matches_the_original() {
    for case in cases()["tools"].as_array().unwrap() {
        let tool = case["tool"].as_str().unwrap();
        let interaction = classify(tool);
        let intent = match interaction.intent {
            Intent::Tool => "tool-approval",
            Intent::Question => "human-question",
            Intent::Plan => "plan-review",
            Intent::Unknown => "unknown",
        };
        assert_eq!(intent, case["intent"], "{tool:?}");
        assert_eq!(interaction.auto_tools, case["auto_tools"], "{tool:?}");
        assert_eq!(interaction.unattended, case["unattended"], "{tool:?}");
        for (key, want) in case["actions"].as_object().unwrap() {
            let (mode, hold) = match key.strip_suffix("+hold") {
                Some(mode) => (mode, true),
                None => (key.as_str(), false),
            };
            let got = match evaluate(Mode::from_setting(mode), &interaction, hold) {
                Action::Defer => "defer",
                Action::Allow => "auto-allow",
                Action::Answer => "auto-answer",
            };
            // An unknown mode is off.
            assert_eq!(got, want, "{tool:?} {key}");
        }
    }
}

#[test]
fn decision_tools_are_recognised_by_their_other_names() {
    for tool in [
        "AskUserQuestionTool",
        "askuserquestion",
        "ask_user_question",
    ] {
        assert_eq!(Kind::of(tool), Kind::Question, "{tool}");
    }
    for tool in ["ExitPlanModeTool", "exitplanmode"] {
        assert_eq!(Kind::of(tool), Kind::Plan, "{tool}");
    }
    assert_eq!(Kind::of("Clarify"), Kind::Tool);
}

#[test]
fn unattended_is_never_kept() {
    // Only for this run: a saved "unattended" comes back as tools only.
    assert_eq!(Mode::from_setting("unattended"), Mode::Unattended);
    assert_eq!(Mode::from_saved("unattended"), Mode::AutoTools);
    assert_eq!(Mode::from_saved("auto-tools"), Mode::AutoTools);
    assert_eq!(Mode::from_saved("whatever"), Mode::Off);
    assert_eq!(Mode::Unattended.saved(), "auto-tools");
    assert_eq!(clawd_core::automation::AUTO_ANSWER, cases()["auto_answer"]);
}

#[test]
fn a_session_may_have_a_rule_of_its_own() {
    use clawd_core::automation::SessionModes;
    let mut modes = SessionModes::default();
    assert_eq!(modes.effective("a", true, Mode::AutoTools), Mode::AutoTools);
    assert!(modes.set("a", Some(Mode::Off)));
    assert_eq!(modes.effective("a", true, Mode::Unattended), Mode::Off);
    // Never everything.
    assert!(modes.set("b", Some(Mode::Unattended)));
    assert_eq!(modes.effective("b", true, Mode::Off), Mode::AutoTools);
    // A request that only says it is of that session gets no trust from it.
    assert_eq!(modes.effective("b", false, Mode::Off), Mode::Off);
    assert_eq!(
        modes.effective("b", false, Mode::Unattended),
        Mode::AutoTools
    );
    assert_eq!(modes.effective("a", false, Mode::AutoTools), Mode::Off);
    // Trust ends when the session is gone from sight; caution does not.
    modes.keep(|_| false);
    assert_eq!((modes.get("a"), modes.get("b")), (Some(Mode::Off), None));
    assert!(modes.set("a", None));
    assert_eq!(modes.get("a"), None);
}

#[test]
fn only_so_many_sessions_have_a_rule() {
    use clawd_core::automation::SessionModes;
    let mut modes = SessionModes::default();
    for at in 0..64 {
        assert!(modes.set(&at.to_string(), Some(Mode::Off)));
    }
    assert!(!modes.set("one more", Some(Mode::AutoTools)));
    assert_eq!(modes.get("one more"), None);
    // Those of sessions not seen any more make room.
    modes.keep(|id| id != "3");
    assert!(modes.set("one more", Some(Mode::AutoTools)));
}
