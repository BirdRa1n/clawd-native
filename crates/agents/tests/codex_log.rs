//! The Codex log reader against the original's (`tools/record-codex-log.cjs`), in a temporary
//! folder: never the real `~/.codex`.

use agents::codex_log::{self, HookFence, LogEvent, Reader};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "clawd-codex-log-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cases() -> Value {
    serde_json::from_str(include_str!("codex_log_cases.json")).unwrap()
}

fn append(path: &PathBuf, text: &str) {
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

#[test]
fn reports_what_the_original_reports() {
    let cases = cases();
    for (name, case) in cases["cases"].as_object().unwrap() {
        let folder = Folder::new();
        let sessions = folder.0.join("sessions");
        let day = sessions.join("2026/12/21");
        fs::create_dir_all(&day).unwrap();
        // An older day is not looked at.
        fs::create_dir_all(sessions.join("2026/12/19")).unwrap();
        let file = day.join(case["file"].as_str().unwrap());
        fs::write(&file, "").unwrap();
        let now = case["now_ms"].as_u64().unwrap();
        let started = UNIX_EPOCH + Duration::from_millis(now - 500);
        let mut reader = Reader::new(sessions, started);
        assert!(reader.poll(SystemTime::now()).is_empty());
        for (index, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            append(&file, step["append"].as_str().unwrap());
            let got: Vec<(String, String, String, Option<String>)> = reader
                .poll(SystemTime::now())
                .into_iter()
                .map(|event| (event.session, event.state, event.record, event.folder))
                .collect();
            let wanted: Vec<(String, String, String, Option<String>)> = step["emitted"]
                .as_array()
                .unwrap()
                .iter()
                .map(|event| {
                    (
                        event["session"].as_str().unwrap().to_owned(),
                        event["state"].as_str().unwrap().to_owned(),
                        event["event"].as_str().unwrap().to_owned(),
                        event["folder"].as_str().map(str::to_owned),
                    )
                })
                .collect();
            assert_eq!(got, wanted, "{name}, step {index}");
        }
    }
}

#[test]
fn says_no_words_from_the_log() {
    let cases = cases();
    for case in cases["cases"].as_object().unwrap().values() {
        let folder = Folder::new();
        let file = folder.0.join(case["file"].as_str().unwrap());
        let now = case["now_ms"].as_u64().unwrap();
        let mut reader = Reader::new(
            folder.0.clone(),
            UNIX_EPOCH + Duration::from_millis(now - 500),
        );
        for step in case["steps"].as_array().unwrap() {
            append(&file, step["append"].as_str().unwrap());
            for event in reader.read(&file) {
                assert!(!format!("{event:?}").contains("secret"));
            }
        }
    }
}

#[test]
fn names_sessions_as_the_original() {
    let thread = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    let turn = "0199a1b2-c3d4-7e5f-8a9b-ffffffffffff";
    let wanted = Some(format!("codex:{thread}"));
    assert_eq!(
        codex_log::session_id(&format!("rollout-2026-12-21T10-00-00-{thread}.jsonl")),
        wanted
    );
    assert_eq!(
        codex_log::session_id(&format!(
            "rollout-2026-12-21T10-00-00-{thread}_{turn}.jsonl"
        )),
        wanted
    );
    assert_eq!(codex_log::session_id("rollout-short.jsonl"), None);
}

#[test]
fn reads_codex_times() {
    assert_eq!(codex_log::parse_time("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(
        codex_log::parse_time("2026-12-21T10:00:00.123Z"),
        Some(1_797_847_200_123)
    );
    assert_eq!(
        codex_log::parse_time("2000-02-29T00:00:01.5Z"),
        Some(951_782_401_500)
    );
    assert_eq!(codex_log::parse_time("2026-12-21 10:00"), None);
}

#[test]
fn a_rewritten_file_is_read_from_the_start() {
    let folder = Folder::new();
    let file = folder
        .0
        .join("rollout-2026-12-21T10-00-00-0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b.jsonl");
    let mut reader = Reader::new(folder.0.clone(), UNIX_EPOCH);
    let line =
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_started\",\"turn_id\":\"t1\"}}\n";
    append(&file, line);
    append(&file, line);
    assert_eq!(reader.read(&file).len(), 2);
    fs::write(&file, line).unwrap();
    assert_eq!(reader.read(&file).len(), 1);
}

#[test]
fn the_hooks_speak_for_their_sessions_for_a_while() {
    let event = |record: &str, web_search| LogEvent {
        session: "codex:a".into(),
        state: "working".into(),
        record: record.into(),
        folder: None,
        turn: None,
        web_search,
    };
    let now = SystemTime::now();
    let mut fence = HookFence::default();
    assert!(!fence.covers(&event("response_item:function_call", false), now));
    fence.heard("codex:a", now);
    assert!(fence.covers(&event("response_item:function_call", false), now));
    assert!(fence.covers(&event("event_msg:task_complete", false), now));
    // What the hooks never tell.
    assert!(!fence.covers(&event("response_item:function_call", true), now));
    assert!(!fence.covers(&event("response_item:web_search_call", true), now));
    assert!(!fence.covers(&event("event_msg:context_compacted", false), now));
    assert!(!fence.covers(&event("event_msg:turn_aborted", false), now));
    let later = now + codex_log::HOOKS_COVER;
    assert!(!fence.covers(&event("response_item:function_call", false), later));
}
