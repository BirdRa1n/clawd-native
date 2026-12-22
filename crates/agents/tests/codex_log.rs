//! The Codex log reader against the original's (`tools/record-codex-log.cjs`), in a temporary
//! folder: never the real `~/.codex`.

use agents::codex_log::{self, Details, HookFence, Log, LogEvent, Phase, Reader};
use serde_json::{Value, json};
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

fn details_json(details: &Details) -> Value {
    json!({ "title": details.title, "context": details.context, "plan": details.plan })
}

/// As the recorder writes them.
fn to_json(log: &Log) -> Value {
    match log {
        Log::Event(event) => json!({
            "kind": "state", "session": event.session, "state": event.state,
            "event": event.record, "folder": event.folder, "headless": event.helper,
            "details": details_json(&event.details),
        }),
        Log::Details { session, details } => {
            json!({ "kind": "details", "session": session, "details": details_json(details) })
        }
        Log::Limits { .. } => json!({ "kind": "limits" }),
        Log::Question {
            session,
            call,
            questions,
            ..
        } => json!({
            "kind": "question", "session": session, "call": call,
            "questions": (questions.iter()).map(|q| json!({
                "header": q.header, "question": q.question, "isOther": q.other,
                "options": (q.options.iter()).map(|(label, description)|
                    json!({ "label": label, "description": description })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }),
        Log::Answered { session, call } => {
            json!({ "kind": "answered", "session": session, "call": call })
        }
        Log::Child {
            parent,
            child,
            turn,
            phase,
        } => json!({
            "kind": "child", "parent": parent, "child": child, "turn": turn,
            "phase": match phase {
                Phase::Start => "start",
                Phase::Activity => "activity",
                Phase::Stop => "stop",
            },
        }),
    }
}

/// The original tells details and limits at once.
fn wanted(emitted: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for mut one in emitted.as_array().unwrap().iter().cloned() {
        let fields = one.as_object_mut().unwrap();
        fields.remove("at_ms_after_now");
        let limits = fields.remove("quota") == Some(true.into());
        for question in (fields.get_mut("questions").and_then(Value::as_array_mut))
            .into_iter()
            .flatten()
        {
            let question = question.as_object_mut().unwrap();
            question.remove("id");
            question.remove("isSecret");
        }
        if !limits || !one["details"]["context"].is_null() {
            out.push(one);
        }
        if limits {
            out.push(json!({ "kind": "limits" }));
        }
    }
    out
}

/// Runs a recorded story, and gives what came out of each step.
fn run(case: &Value, mut check: impl FnMut(usize, &Value, Vec<Log>)) {
    let folder = Folder::new();
    let sessions = folder.0.join("sessions");
    let day = sessions.join("2026/12/21");
    fs::create_dir_all(&day).unwrap();
    // An older day is not looked at.
    fs::create_dir_all(sessions.join("2026/12/19")).unwrap();
    let main = case["file"].as_str().unwrap();
    fs::write(day.join(main), "").unwrap();
    let now = case["now_ms"].as_u64().unwrap();
    let at = |ms| UNIX_EPOCH + Duration::from_millis(ms);
    let mut reader = Reader::new(sessions, at(now - 500));
    let steps = case["steps"].as_array().unwrap();
    if steps[0]["initial"] != true {
        assert!(reader.poll(at(now)).is_empty());
    }
    for (index, step) in steps.iter().enumerate() {
        let file = if step["index"] == true {
            folder.0.join("session_index.jsonl")
        } else {
            day.join(step["file"].as_str().unwrap_or(main))
        };
        append(&file, step["append"].as_str().unwrap());
        // The recorder's clock: past every line of the story.
        check(index, step, reader.poll(at(now + 60_000)));
        assert!(reader.poll(at(now + 60_000)).is_empty(), "told twice");
    }
}

#[test]
fn reports_what_the_original_reports() {
    let cases = cases();
    for (name, case) in cases["cases"].as_object().unwrap() {
        run(case, |index, step, got| {
            let got: Vec<Value> = got.iter().map(to_json).collect();
            assert_eq!(got, wanted(&step["emitted"]), "{name}, step {index}");
        });
    }
}

#[test]
fn says_no_words_from_the_log() {
    let cases = cases();
    for case in cases["cases"].as_object().unwrap().values() {
        run(case, |_, _, got| {
            assert!(!format!("{got:?}").contains("secret"));
        });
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
    let now = SystemTime::now();
    assert_eq!(reader.read(&file, now).len(), 2);
    fs::write(&file, line).unwrap();
    assert_eq!(reader.read(&file, now).len(), 1);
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
        cwd: None,
        helper: false,
        details: Details::default(),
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

#[test]
fn a_look_tells_only_the_newest_counts() {
    let details = |session: &str, used| Log::Details {
        session: session.into(),
        details: Details {
            context: Some((used, None)),
            ..Details::default()
        },
    };
    let limits = |id: &str, at_ms| Log::Limits {
        limits: json!({ "limit_id": id }),
        at_ms,
        spark: false,
    };
    let answered = || Log::Answered {
        session: "a".into(),
        call: "c".into(),
    };
    let logs = vec![
        details("a", 1),
        limits("codex", 1),
        details("b", 1),
        answered(),
        limits("other", 2),
        limits("codex", 3),
        details("a", 2),
    ];
    let kept = vec![
        details("b", 1),
        answered(),
        limits("other", 2),
        limits("codex", 3),
        details("a", 2),
    ];
    assert_eq!(codex_log::newest(logs), kept);
}

#[test]
fn only_the_owners_conversation_in_the_terminal_is_certain() {
    let cli = |originator: &str, more: Value| {
        let folder = Folder::new();
        let id = "0199a213-81c0-7800-8aa1-bbab2a035a53";
        let path = (folder.0).join(format!("rollout-2026-12-22T10-00-00-{id}.jsonl"));
        let mut payload =
            json!({ "id": id, "cwd": "/w", "originator": originator, "source": "cli" });
        for (key, value) in more.as_object().unwrap() {
            payload[key] = value.clone();
        }
        let at = "2026-12-22T10:00:00.000Z";
        let start = json!({ "type": "task_started", "turn_id": "t1" });
        let lines = [
            json!({ "timestamp": at, "type": "session_meta", "payload": payload }),
            json!({ "timestamp": at, "type": "event_msg", "payload": start }),
        ];
        append(&path, &lines.map(|line| format!("{line}\n")).concat());
        let mut reader = Reader::new(folder.0.clone(), UNIX_EPOCH);
        let seen = reader.read(&path, SystemTime::now());
        seen.iter().rev().find_map(|log| match log {
            Log::Event(event) => Some(event.details.cli),
            _ => None,
        })
    };
    assert_eq!(cli("codex-tui", json!({})), Some(true));
    assert_eq!(cli("Codex Desktop", json!({})), Some(false));
    assert_eq!(cli("codex-tui", json!({ "source": "exec" })), Some(false));
    let child =
        json!({ "source": { "subagent": { "thread_spawn": { "parent_thread_id": "p" } } } });
    assert_ne!(cli("codex-tui", child), Some(true));
}

/// Lines of another computer say what the same lines of a file here would.
#[test]
fn lines_from_elsewhere_are_read_as_a_file() {
    let thread = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    let file = format!("rollout-2026-12-22T10-00-00-{thread}.jsonl");
    let at = |text: &str| {
        let ms = agents::codex_log::parse_time(text).unwrap() as u64;
        SystemTime::UNIX_EPOCH + Duration::from_millis(ms)
    };
    let start = at("2026-12-22T10:00:00Z");
    let mut reader = Reader::new(PathBuf::new(), start);
    let meta = format!(
        r#"{{"type":"session_meta","timestamp":"2026-12-22T09:00:00Z","payload":{{"id":"{thread}","cwd":"/w/demo"}}}}"#
    );
    let old = r#"{"type":"event_msg","timestamp":"2026-12-22T09:00:01Z","payload":{"type":"task_started"}}"#;
    // In two parts: history is not replayed, a question still open is told at the end.
    let asked = r#"{"type":"response_item","timestamp":"2026-12-22T09:59:00Z","payload":{"type":"function_call","name":"request_user_input","call_id":"c1","arguments":"{\"questions\":[{\"id\":\"q\",\"header\":\"H\",\"question\":\"Which?\",\"options\":[{\"label\":\"A\",\"description\":\"\"},{\"label\":\"B\",\"description\":\"\"}]}]}"}}"#;
    assert!(
        reader
            .feed(&file, &[&meta, old], (true, false), start)
            .is_empty()
    );
    let logs = reader.feed(&file, &[asked], (false, true), start);
    assert!(
        matches!(&logs[..], [Log::Question { call, folder, .. }] if call == "c1" && folder.as_deref() == Some("demo")),
        "{logs:?}"
    );
    let now = r#"{"type":"event_msg","timestamp":"2026-12-22T10:00:05Z","payload":{"type":"task_started"}}"#;
    let logs = reader.feed(&file, &[now], (false, true), at("2026-12-22T10:00:05Z"));
    assert!(matches!(&logs[..], [Log::Event(event)] if event.session == format!("codex:{thread}")));
    let names = [(thread.to_owned(), "Fix it".to_owned())].into();
    assert!(
        matches!(&reader.feed_names(names)[..], [Log::Details { details, .. }] if details.title.as_deref() == Some("Fix it"))
    );
    assert!(
        reader
            .feed("other.txt", &[now], (true, true), start)
            .is_empty()
    );
}
