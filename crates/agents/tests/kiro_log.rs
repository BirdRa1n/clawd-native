use agents::kiro_log::{Asked, Key, Pending, Reader, Record, parse};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Folder {
    let path = std::env::temp_dir().join(format!("clawd-kiro-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(path.join("bucket/one")).unwrap();
    Folder(path)
}

fn ms(at: SystemTime) -> u128 {
    at.duration_since(UNIX_EPOCH).unwrap().as_millis()
}

fn asked(at: SystemTime, call: &str, kind: &str) -> String {
    format!(
        r#"{{"timestamp":{},"payload":{{"type":"pending_interaction","executionId":"run","toolCallId":"{call}","consentRound":1,"interactionType":"{kind}","question":"Run it?"}}}}"#,
        ms(at)
    )
}

fn key(call: &str) -> Key {
    Key {
        run: "run".into(),
        call: call.into(),
        round: 1,
    }
}

#[test]
fn reads_only_what_waits_and_what_ends_it() {
    let now = SystemTime::now();
    let since = ms(now) as f64 - 5_000.0;
    let Some(Record::Asked(it)) = parse(&asked(now, "a", "user_input"), since) else {
        panic!("a question");
    };
    assert!(it.wants_text && it.question == "Run it?" && it.key == key("a"));
    assert_eq!(parse(&asked(now, "a", "other"), since), None);
    let old = now - Duration::from_secs(60);
    assert_eq!(parse(&asked(old, "a", "tool_approval"), since), None);
    assert_eq!(parse("not json", since), None);
}

#[test]
fn follows_new_lines_and_new_conversations_only() {
    let home = folder("read");
    let now = SystemTime::now();
    let path = home.0.join("bucket/one/messages.jsonl");
    fs::write(&path, asked(now, "old", "tool_approval") + "\n").unwrap();
    let mut reader = Reader::new(home.0.clone(), now);
    assert!(reader.poll(now).is_empty(), "it was there before");

    let mut file = File::options().append(true).open(&path).unwrap();
    let line = asked(now, "a", "tool_approval");
    write!(file, "{}", &line[..40]).unwrap();
    assert!(reader.poll(now).is_empty(), "half a line");
    writeln!(file, "{}", &line[40..]).unwrap();
    let found = reader.poll(now);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "one");

    fs::create_dir_all(home.0.join("bucket/two")).unwrap();
    let new = home.0.join("bucket/two/messages.jsonl");
    fs::write(new, asked(now, "b", "tool_approval") + "\n").unwrap();
    assert!(reader.poll(now).is_empty(), "not looked for yet");
    let later = now + Duration::from_secs(6);
    assert_eq!(reader.poll(later)[0].0, "two");

    fs::write(&path, "{}\n").unwrap();
    assert_eq!(reader.poll(later), [("one".into(), Record::Lost)]);
}

#[test]
fn the_newest_question_shows_until_it_is_answered() {
    let now = SystemTime::now();
    let mut pending = Pending::default();
    let ask = |call: &str| {
        Record::Asked(Asked {
            key: key(call),
            question: String::new(),
            wants_text: false,
        })
    };
    assert!(pending.apply("s", ask("a"), now));
    assert!(!pending.apply("s", ask("a"), now), "told twice");
    assert!(pending.apply("s", ask("b"), now));
    assert_eq!(pending.latest("s", now).unwrap().key, key("b"));
    assert!(pending.apply("s", Record::Answered(key("b")), now));
    assert_eq!(pending.latest("s", now).unwrap().key, key("a"));
    let tomorrow = now + Duration::from_secs(25 * 60 * 60);
    assert_eq!(pending.latest("s", tomorrow), None);
    assert!(pending.apply("s", Record::Ended { run: "run".into() }, now));
    assert!(pending.sessions().is_empty());
    assert!(!pending.apply("s", Record::Lost, now));
}
