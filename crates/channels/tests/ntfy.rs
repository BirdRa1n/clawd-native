//! The ntfy bridge, ported from the original's `test/ntfy-bridge.test.js`, against a fake ntfy
//! server on loopback and a temporary home folder.

use channels::ntfy::{
    Bridge, Lines, Options, custom_id, message_to_state, parse_args, runtime_port, validate,
};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const AGENT: &str = "custom-nova-ai-0123456789ab";
const TOPIC: &str = "secret-topic-42";

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("clawd-ntfy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join(".clawd-native")).unwrap();
        Self(path)
    }

    fn runtime(&self, body: &str) {
        std::fs::write(self.0.join(".clawd-native/runtime.json"), body).unwrap();
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn message(id: &str, tags: &[&str]) -> Value {
    json!({"id": id, "event": "message", "tags": tags, "topic": TOPIC})
}

#[test]
fn tags_become_state_bodies() {
    assert_eq!(
        message_to_state(&message("a", &["clawd-working"]), AGENT),
        Some(
            json!({"agent_id": AGENT, "session_id": "ntfy", "session_title": "ntfy",
            "state": "working", "event": "PreToolUse"})
        )
    );
    let tagged = message(
        "a",
        &[
            "x",
            "clawd-session-build",
            "clawd-event-Stop",
            "clawd-attention",
            "clawd-idle",
        ],
    );
    let body = message_to_state(&tagged, AGENT).unwrap();
    assert_eq!(
        (
            body["session_id"].as_str(),
            body["state"].as_str(),
            body["event"].as_str()
        ),
        (Some("build"), Some("attention"), Some("Stop"))
    );
    assert_eq!(
        message_to_state(&message("a", &["clawd-dancing"]), AGENT),
        None
    );
    assert_eq!(message_to_state(&message("a", &["working"]), AGENT), None);
    assert_eq!(
        message_to_state(
            &json!({"event": "keepalive", "tags": ["clawd-idle"]}),
            AGENT
        ),
        None
    );
    assert_eq!(message_to_state(&json!({"event": "message"}), AGENT), None);
    // Unsafe values are dropped, not forwarded.
    let unsafe_tags = message("a", &["clawd-session-a/b", "clawd-event-x y", "clawd-idle"]);
    let body = message_to_state(&unsafe_tags, AGENT).unwrap();
    assert_eq!(
        (body["session_id"].as_str(), body["event"].as_str()),
        (Some("ntfy"), Some("SessionStart"))
    );
}

#[test]
fn lines_are_split_and_oversized_ones_dropped() {
    let mut lines = Lines::default();
    assert!(lines.push(b"{\"a\":").is_empty());
    assert_eq!(
        lines.push(b"1}\n\n  {\"b\":2}  \n{\"c\""),
        vec!["{\"a\":1}", "{\"b\":2}"]
    );
    assert_eq!(lines.push(b":3}\n"), vec!["{\"c\":3}"]);
    let big = vec![b'x'; 70 * 1024];
    assert!(lines.push(&big).is_empty());
    assert_eq!(lines.push(b"tail\nnext\n"), vec!["next"]);
}

#[test]
fn options_come_from_arguments_over_the_environment() {
    let env = |name: &str| match name {
        "NTFY_TOPIC" => Some("from-env".to_owned()),
        "NTFY_TOKEN" => Some("tk".to_owned()),
        _ => None,
    };
    let args: Vec<String> = ["--agent-id", AGENT, "--server", "https://ntfy.example.com/"]
        .map(String::from)
        .to_vec();
    let options = parse_args(&args, env);
    assert_eq!(options.topic, "from-env");
    assert_eq!(options.token, "tk");
    assert_eq!(options.server, "https://ntfy.example.com/");
    let server = validate(&options).unwrap();
    assert_eq!(
        (server.host.as_str(), server.port, server.path.as_str()),
        ("ntfy.example.com", 443, "")
    );
    assert_eq!(parse_args(&[], |_| None).server, "https://ntfy.sh");

    let with = |server: &str, topic: &str, agent: &str| {
        validate(&Options {
            server: server.into(),
            topic: topic.into(),
            agent: agent.into(),
            ..Options::default()
        })
    };
    assert!(with("https://ntfy.sh", "", AGENT).is_err());
    assert!(with("https://ntfy.sh", "a/b", AGENT).is_err());
    assert!(with("https://ntfy.sh", TOPIC, "claude-code").is_err());
    assert!(with("https://ntfy.sh", TOPIC, "custom-x-0123456789AB").is_err());
    for bad in [
        "ftp://x",
        "https://ntfy.sh?",
        "https://ntfy.sh/#",
        "https://u:p@ntfy.sh",
        "nope",
        "https://",
    ] {
        assert!(with(bad, TOPIC, AGENT).is_err(), "{bad}");
    }
    let server = with("http://127.0.0.1:8080/base", TOPIC, AGENT).unwrap();
    assert_eq!(
        (server.tls, server.port, server.path.as_str()),
        (false, 8080, "/base")
    );
    assert!(custom_id(AGENT));
    assert!(!custom_id("custom--0123456789ab"));
}

#[test]
fn only_a_clawd_native_runtime_with_a_canonical_port_counts() {
    let home = Home::new("runtime");
    assert_eq!(runtime_port(&home.0), None);
    for (body, port) in [
        (r#"{"app":"clawd-native","port":4321}"#, Some(4321)),
        (r#"{"app":"clawd-native","port":"4321"}"#, Some(4321)),
        (r#"{"app":"clawd-native","port":"04321"}"#, None),
        (r#"{"app":"clawd-native","port":0}"#, None),
        (r#"{"app":"clawd-native","port":70000}"#, None),
        (r#"{"app":"clawd-on-desk","port":4321}"#, None),
        ("not json", None),
    ] {
        home.runtime(body);
        assert_eq!(runtime_port(&home.0), port, "{body}");
    }
}

/// A fake ntfy: each connection gets the next script, which writes body lines with pauses.
struct Ntfy {
    port: u16,
    requests: Arc<Mutex<Vec<String>>>,
}

enum Step {
    Status(u16),
    Line(String),
    Wait(Duration),
}

impl Ntfy {
    fn start(scripts: Vec<Vec<Step>>, chunked: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests: Arc<Mutex<Vec<String>>> = Arc::default();
        let seen = requests.clone();
        std::thread::spawn(move || {
            let mut scripts = scripts.into_iter();
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    head.push(byte[0]);
                }
                seen.lock()
                    .unwrap()
                    .push(String::from_utf8_lossy(&head).into_owned());
                let Some(script) = scripts.next() else {
                    // Out of scripts: hold the connection quietly.
                    std::thread::sleep(Duration::from_secs(3));
                    continue;
                };
                let mut status = 200;
                for step in &script {
                    if let Step::Status(code) = step {
                        status = *code;
                    }
                }
                let encoding = if chunked {
                    "Transfer-Encoding: chunked\r\n"
                } else {
                    ""
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Type: application/x-ndjson\r\n{encoding}\r\n"
                );
                for step in script {
                    match step {
                        Step::Line(line) => {
                            let data = format!("{line}\n");
                            let _ = if chunked {
                                write!(stream, "{:x}\r\n{data}\r\n", data.len())
                            } else {
                                stream.write_all(data.as_bytes())
                            };
                            let _ = stream.flush();
                        }
                        Step::Wait(wait) => std::thread::sleep(wait),
                        Step::Status(_) => {}
                    }
                }
                if chunked {
                    let _ = stream.write_all(b"0\r\n\r\n");
                }
            }
        });
        Self { port, requests }
    }

    fn options(&self) -> Options {
        Options {
            server: format!("http://127.0.0.1:{}", self.port),
            topic: TOPIC.into(),
            agent: AGENT.into(),
            token: "tk_secret".into(),
            help: false,
        }
    }
}

fn line(value: Value) -> Step {
    Step::Line(value.to_string())
}

struct Run {
    logs: Arc<Mutex<Vec<String>>>,
    posts: Arc<Mutex<Vec<(u16, Value)>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Run {
    fn start(home: &Path, options: Options, idle: Duration) -> Self {
        let logs: Arc<Mutex<Vec<String>>> = Arc::default();
        let posts: Arc<Mutex<Vec<(u16, Value)>>> = Arc::default();
        let stop: Arc<AtomicBool> = Arc::default();
        let (l, p, s, h) = (
            logs.clone(),
            posts.clone(),
            stop.clone(),
            home.to_path_buf(),
        );
        let thread = std::thread::spawn(move || {
            let log = |text: &str| l.lock().unwrap().push(text.to_owned());
            let forward = |port: u16, body: &Value| {
                p.lock().unwrap().push((port, body.clone()));
                if body["state"] == "error" { 500 } else { 200 }
            };
            let bridge = Bridge {
                home: &h,
                log: &log,
                forward: &forward,
                idle,
                stop: &s,
            };
            bridge.run(&options).unwrap();
        });
        Self {
            logs,
            posts,
            stop,
            thread: Some(thread),
        }
    }

    fn wait(&self, what: impl Fn(&Self) -> bool) {
        let until = Instant::now() + Duration::from_secs(8);
        while !what(self) {
            assert!(
                Instant::now() < until,
                "timed out; logs {:?}",
                self.logs.lock().unwrap()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn states(&self) -> Vec<String> {
        (self.posts.lock().unwrap().iter())
            .map(|(_, b)| b["state"].as_str().unwrap().to_owned())
            .collect()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn streams_forwards_and_resumes_without_rewinding() {
    let home = Home::new("stream");
    home.runtime(r#"{"app":"clawd-native","port":4321}"#);
    let ntfy = Ntfy::start(
        vec![
            vec![
                line(json!({"id": "openopenopen", "event": "open"})),
                line(message("AAAAAAAAAAA1", &["clawd-working"])),
                Step::Line("not json".into()),
                line(message("AAAAAAAAAAA2", &["unrelated"])),
                line(message("AAAAAAAAAAA3", &["clawd-error"])),
            ],
            vec![
                // A replay of the same second never moves the cursor back.
                line(message("AAAAAAAAAAA3", &["clawd-error"])),
                line(message("AAAAAAAAAAA4", &["clawd-idle"])),
                line(message("AAAAAAAAAAA1", &["clawd-working"])),
            ],
            vec![line(message("AAAAAAAAAAA5", &["clawd-thinking"]))],
        ],
        true,
    );
    let run = Run::start(&home.0, ntfy.options(), Duration::from_secs(2));
    run.wait(|r| r.states().len() >= 4);
    assert_eq!(run.states(), ["working", "error", "idle", "thinking"]);
    assert_eq!(run.posts.lock().unwrap()[0].0, 4321);
    let requests = ntfy.requests.lock().unwrap().clone();
    assert!(
        requests[0].starts_with(&format!("GET /{TOPIC}/json HTTP/1.1")),
        "live only at first"
    );
    assert!(requests[0].contains("Authorization: Bearer tk_secret"));
    assert!(requests[1].starts_with(&format!("GET /{TOPIC}/json?since=AAAAAAAAAAA3 ")));
    assert!(
        requests[2].contains("since=AAAAAAAAAAA4"),
        "{}",
        requests[2]
    );
    let logs = run.logs.lock().unwrap().clone();
    assert!(
        logs.iter()
            .any(|l| l == "clawd /state returned 500 for error"),
        "{logs:?}"
    );
    assert!(
        logs.iter()
            .all(|l| !l.contains(TOPIC) && !l.contains("tk_secret")),
        "{logs:?}"
    );
}

#[test]
fn silence_reconnects_and_status_codes_are_logged_without_the_topic() {
    let home = Home::new("idle");
    home.runtime(r#"{"app":"clawd-native","port":4321}"#);
    let ntfy = Ntfy::start(
        vec![
            vec![Step::Status(403)],
            vec![
                line(message("BBBBBBBBBBB1", &["clawd-working"])),
                Step::Wait(Duration::from_millis(700)),
            ],
            vec![line(message("BBBBBBBBBBB2", &["clawd-idle"]))],
        ],
        false,
    );
    let run = Run::start(&home.0, ntfy.options(), Duration::from_millis(300));
    run.wait(|r| r.states().len() >= 2);
    let logs = run.logs.lock().unwrap().clone();
    assert!(
        logs[0].starts_with("ntfy subscription returned 403, retrying in 1000ms"),
        "{logs:?}"
    );
    assert!(
        logs.iter()
            .any(|l| l.starts_with("ntfy stream idle for 0s")),
        "{logs:?}"
    );
    assert!(logs.iter().all(|l| !l.contains(TOPIC)), "{logs:?}");
}

#[test]
fn an_offline_app_drops_the_event_once() {
    let home = Home::new("offline");
    let ntfy = Ntfy::start(
        vec![vec![
            line(message("CCCCCCCCCCC1", &["clawd-working"])),
            line(message("CCCCCCCCCCC1", &["clawd-working"])),
        ]],
        true,
    );
    let run = Run::start(&home.0, ntfy.options(), Duration::from_secs(2));
    run.wait(|r| !r.logs.lock().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(100));
    let logs = run.logs.lock().unwrap().clone();
    assert_eq!(
        logs.iter()
            .filter(|l| *l == "clawd is offline, dropping event")
            .count(),
        1,
        "{logs:?}"
    );
    assert!(run.posts.lock().unwrap().is_empty());
}
