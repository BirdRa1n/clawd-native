use clawd_core::{ContextUsage, Hint, State};
use server::{Report, Server, Tmux};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A home folder that goes away with the test. One test at a time, as they share the ports.
struct Home(PathBuf);

static PORTS: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    PORTS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "clawd-server-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn runtime(&self) -> PathBuf {
        self.0.join(".clawd-native/runtime.json")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start(home: &Path) -> (Server, Receiver<Report>) {
    let (send, receive) = channel();
    let server = Server::start(home, move |report| send.send(report).unwrap()).unwrap();
    (server, receive)
}

fn send(port: u16, request: &str) -> String {
    try_send(port, request).unwrap()
}

fn try_send(port: u16, request: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.write_all(request.as_bytes())?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    Ok(answer)
}

fn post(port: u16, headers: &str, body: &str) -> String {
    let length = body.len();
    send(
        port,
        &format!("POST /state HTTP/1.1\r\n{headers}Content-Length: {length}\r\n\r\n{body}"),
    )
}

fn plain(port: u16) -> String {
    format!("Host: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n")
}

fn status(answer: &str) -> &str {
    answer.split(' ').nth(1).unwrap_or("none")
}

const EVENT: &str =
    r#"{"state":"working","event":"PreToolUse","session_id":"a","agent_id":"claude-code"}"#;

#[test]
fn health() {
    let _alone = alone();
    let home = Home::new();
    let (server, _) = start(&home.0);
    let port = server.port();
    let answer = send(
        port,
        &format!("GET /state HTTP/1.1\r\nHost: localhost:{port}\r\n\r\n"),
    );
    assert_eq!(status(&answer), "200");
    assert!(
        answer
            .to_lowercase()
            .contains("x-clawd-native-server: clawd-native")
    );
    let body = format!(r#"{{"ok":true,"app":"clawd-native","port":{port}}}"#);
    assert!(answer.ends_with(&body), "{answer}");

    let runtime: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.runtime()).unwrap()).unwrap();
    assert_eq!(runtime["app"], "clawd-native");
    assert_eq!(runtime["port"], port);
    assert_eq!(runtime["ownerPid"], std::process::id());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.runtime())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    drop(server);
    assert!(!home.runtime().exists());
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}

#[test]
fn posts_an_event() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let body = r#"{"state":"attention","event":"Stop","session_id":"a","agent_id":"claude-code",
        "prompt_id":"p","tool_name":"Bash","tool_use_id":"t","subagent_id":"s","hook_pid":42,
        "subagent_lifecycle_source":"synthetic-tool","session_start_source":"clear",
        "tool_use_ids":["t"],"final_text":true,"background_tasks_count":2,
        "background_subagents_count":0,"session_crons_count":1,"stop_hook_active":true,
        "claude_entrypoint":"claude-desktop","from_the_future":{"a":[1]}}"#;
    let answer = post(server.port(), &plain(server.port()), body);
    assert_eq!(status(&answer), "200");
    let Report {
        event,
        hook_pid,
        tmux,
        quota,
        metadata_only,
        tests_passed,
        turn_ask,
        asks_for,
        computer,
    } = reports.try_recv().expect("reported before the answer");
    assert_eq!(computer, None);
    assert_eq!((tests_passed, turn_ask, asks_for), (None, None, None));
    assert_eq!(tmux, None);
    assert_eq!((quota, metadata_only), (None, false));
    assert_eq!(hook_pid, Some(42));
    assert_eq!(
        (event.state, event.name.as_str()),
        (State::Attention, "Stop")
    );
    assert_eq!(
        (event.agent.as_str(), event.session.as_str()),
        ("claude-code", "a")
    );
    assert_eq!(event.prompt.as_deref(), Some("p"));
    assert_eq!(event.tool.as_deref(), Some("Bash"));
    assert_eq!(event.tool_use.as_deref(), Some("t"));
    assert_eq!(event.subagent.as_deref(), Some("s"));
    assert_eq!(event.start_source.as_deref(), Some("clear"));
    assert_eq!(event.batch, ["t"]);
    assert!(
        event.synthetic_subagent && event.final_text && event.stop_hook_active && event.desktop
    );
    assert_eq!((event.background_tasks, event.session_crons), (2, 1));
    assert_eq!(event.background_subagents, Some(0));
}

#[test]
fn names_and_context_for_the_hud() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let read = |fields: &str| {
        let body = format!(
            r#"{{"state":"working","event":"PreToolUse","session_id":"a","agent_id":"claude-code",{fields}}}"#
        );
        let answer = post(server.port(), &plain(server.port()), &body);
        assert_eq!(status(&answer), "200", "{fields}");
        let event = reports.try_recv().unwrap().event;
        (event.title, event.folder, event.context)
    };
    let cwd = |fields: &str| {
        let body = format!(
            r#"{{"state":"working","event":"PreToolUse","session_id":"a","agent_id":"claude-code",{fields}}}"#
        );
        post(server.port(), &plain(server.port()), &body);
        reports.try_recv().unwrap().event.cwd
    };
    assert_eq!(
        cwd(r#""cwd":"/work/project""#),
        Some("/work/project".into())
    );
    let body = r#"{"state":"idle","event":"StatusLine","session_id":"a","agent_id":"claude-code",
        "metadata_only":true,"claude_quota":{"claudeWeekly":{"usedPercent":40}}}"#;
    post(server.port(), &plain(server.port()), body);
    let report = reports.try_recv().unwrap();
    assert!(report.metadata_only);
    assert_eq!(report.quota.unwrap()["claudeWeekly"]["usedPercent"], 40);
    for fields in [r#""cwd":"relative""#, r#""cwd":"/a\nb""#, r#""cwd":7"#] {
        assert_eq!(cwd(fields), None, "{fields}");
    }
    let usage = ContextUsage {
        used: Some(50_000),
        limit: Some(200_000),
        percent: Some(25),
    };
    assert_eq!(
        read(
            r#""session_title":" Fix it ","folder":"project","context_usage":{"used":50000,"limit":200000,"percent":25}"#
        ),
        (Some("Fix it".into()), Some("project".into()), Some(usage))
    );
    // A strange value is as good as none: the event still counts.
    for fields in [
        r#""session_title":7,"folder":["x"],"context_usage":"full""#,
        r#""session_title":" ","folder":"","context_usage":{"used":-1,"limit":5}"#,
        r#""session_title":null,"folder":null,"context_usage":null"#,
    ] {
        assert_eq!(read(fields), (None, None, None), "{fields}");
    }
}

#[test]
fn tmux_for_terminal_focus() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let read = |fields: &str| {
        let body = format!(
            r#"{{"state":"working","event":"PreToolUse","session_id":"a","agent_id":"claude-code",{fields}}}"#
        );
        let answer = post(server.port(), &plain(server.port()), &body);
        assert_eq!(status(&answer), "200", "{fields}");
        reports.try_recv().unwrap().tmux
    };
    assert_eq!(
        read(r#""tmux":"/private/tmp/tmux-501/default,1234,0","tmux_pane":"%7""#),
        Some(Tmux {
            socket: Some("/private/tmp/tmux-501/default".into()),
            server: Some(1234),
            pane: Some("%7".into()),
        })
    );
    assert_eq!(
        read(r#""tmux":"default,x""#),
        Some(Tmux {
            socket: None,
            server: None,
            pane: None,
        })
    );
    // Never a reason to drop the event.
    for fields in [r#""tmux":5"#, r#""tmux":"/a,1,0","tmux_pane":"7; rm""#] {
        let tmux = read(fields);
        assert!(tmux.is_none_or(|tmux| tmux.pane.is_none()), "{fields}");
    }
}

#[test]
fn the_pane_a_terminal_names() {
    use clawd_core::focus::Pane;
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let read = |pane: &str| {
        let body = format!(
            r#"{{"state":"working","event":"PreToolUse","session_id":"a","agent_id":"codex","pane":{pane}}}"#
        );
        let answer = post(server.port(), &plain(server.port()), &body);
        assert_eq!(status(&answer), "200", "{pane}");
        reports.try_recv().unwrap().event.pane
    };
    assert_eq!(
        read(r#"{"kind":"herdr","id":"w5:p4","socket":"/tmp/h"}"#),
        Pane::herdr("w5:p4", Some("/tmp/h"))
    );
    assert_eq!(read(r#"{"kind":"orca","id":"t:l"}"#), Pane::orca("t:l"));
    // Never a reason to drop the event.
    for pane in [
        "5",
        "{}",
        r#"{"kind":"orca","id":"--x"}"#,
        r#"{"kind":"x","id":"t:l"}"#,
    ] {
        assert_eq!(read(pane), None, "{pane}");
    }
}

#[test]
fn a_null_hint_is_not_a_missing_one() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    for (field, hint) in [
        ("", Hint::Keep),
        (r#","display_hint":null"#, Hint::Clear),
        (r#","display_hint":"design""#, Hint::Set("design".into())),
    ] {
        let body = format!(
            r#"{{"state":"thinking","event":"UserPromptSubmit","session_id":"a","agent_id":"claude-code"{field}}}"#
        );
        post(server.port(), &plain(server.port()), &body);
        assert_eq!(reports.try_recv().unwrap().event.hint, hint, "{field}");
    }
}

#[test]
fn rejects_what_is_not_an_event() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let port = server.port();
    let bad = |body| status(&post(port, &plain(port), body)).to_owned();
    assert_eq!(bad("{"), "400");
    assert_eq!(bad("[]"), "400");
    assert_eq!(
        bad(r#"{"state":"flying","event":"Stop","session_id":"a","agent_id":"claude-code"}"#),
        "400"
    );
    assert_eq!(
        bad(r#"{"state":"idle","event":"Stop","agent_id":"claude-code"}"#),
        "400",
        "no session"
    );
    let long = format!(
        r#"{{"state":"idle","event":"Stop","session_id":"{}","agent_id":"claude-code"}}"#,
        "a".repeat(2_000)
    );
    assert_eq!(bad(&long), "400");
    assert_eq!(
        bad(&EVENT.replace("claude-code", "someone")),
        "204",
        "an agent we do not follow"
    );
    assert!(reports.try_recv().is_err());
}

#[test]
fn rejects_browsers_and_strange_requests() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let port = server.port();
    let json = "Content-Type: application/json\r\n";
    let host = format!("Host: 127.0.0.1:{port}\r\n");
    let cases = [
        (
            "origin",
            format!("{host}{json}Origin: https://example.com\r\n"),
            "403",
        ),
        (
            "null origin",
            format!("{host}{json}origin: null\r\n"),
            "403",
        ),
        (
            "foreign host",
            format!("Host: example.com\r\n{json}"),
            "403",
        ),
        (
            "rebinding host",
            format!("Host: 127.0.0.1.example.com:{port}\r\n{json}"),
            "403",
        ),
        ("no host", json.to_owned(), "403"),
        (
            "bad port",
            format!("Host: localhost:99999\r\n{json}"),
            "403",
        ),
        ("two hosts", format!("{host}{host}{json}"), "400"),
        ("two types", format!("{host}{json}{json}"), "400"),
        (
            "two lengths",
            format!("{host}{json}Content-Length: 1\r\n"),
            "400",
        ),
        ("form", format!("{host}Content-Type: text/plain\r\n"), "415"),
        (
            "chunked",
            format!("{host}{json}Transfer-Encoding: chunked\r\n"),
            "400",
        ),
        (
            "folded header",
            format!("{host}{json}X: a\r\n b\r\n"),
            "400",
        ),
    ];
    for (name, headers, expected) in cases {
        assert_eq!(status(&post(port, &headers, EVENT)), expected, "{name}");
    }
    assert_eq!(
        status(&send(port, &format!("GET /other HTTP/1.1\r\n{host}\r\n"))),
        "404"
    );
    assert_eq!(
        status(&send(port, &format!("PUT /state HTTP/1.1\r\n{host}\r\n"))),
        "405"
    );
    assert_eq!(status(&send(port, "nonsense\r\n\r\n")), "400");
    assert!(reports.try_recv().is_err());
}

#[test]
fn too_large_is_413() {
    let _alone = alone();
    let home = Home::new();
    let (server, reports) = start(&home.0);
    let port = server.port();
    let body = format!("{EVENT}{}", " ".repeat(16 * 1024));
    assert_eq!(status(&post(port, &plain(port), &body)), "413");
    let fits = format!("{EVENT}{}", " ".repeat(16 * 1024 - EVENT.len()));
    assert_eq!(status(&post(port, &plain(port), &fits)), "200");
    assert!(reports.try_recv().is_ok());
    let header = format!("X: {}\r\n", "a".repeat(20_000));
    assert_eq!(status(&post(port, &header, EVENT)), "431");
}

#[test]
fn busy_port_uses_the_next() {
    let _alone = alone();
    let (one, two) = (Home::new(), Home::new());
    let (first, _) = start(&one.0);
    let (second, _) = start(&two.0);
    assert_ne!(first.port(), second.port());
    // With every usual port taken, the system gives one.
    let _busy: Vec<_> = (23433..=23437)
        .filter_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
        .collect();
    let three = Home::new();
    let (third, reports) = start(&three.0);
    assert_eq!(
        status(&post(third.port(), &plain(third.port()), EVENT)),
        "200"
    );
    assert!(reports.try_recv().is_ok());
}

#[test]
fn keeps_another_owners_runtime_file() {
    let _alone = alone();
    let home = Home::new();
    let (server, _) = start(&home.0);
    let other = r#"{"app":"clawd-native","port":1,"ownerPid":1}"#;
    std::fs::write(home.runtime(), other).unwrap();
    drop(server);
    assert_eq!(std::fs::read_to_string(home.runtime()).unwrap(), other);
}

#[test]
fn slow_client_does_not_block_others() {
    let _alone = alone();
    let home = Home::new();
    let (server, _) = start(&home.0);
    let port = server.port();
    let mut slow: Vec<_> = (0..100)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    slow[0].write_all(b"POST /state HT").unwrap();
    let start = Instant::now();
    let health = format!("GET /state HTTP/1.1\r\n{}\r\n", plain(port));
    // Beyond the limit, connections are closed without an answer.
    while !try_send(port, &health).is_ok_and(|answer| status(&answer) == "200") {
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "slow clients are let go"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let start = Instant::now();
    drop(server);
    assert!(start.elapsed() < Duration::from_secs(1), "stops at once");
}

/// In the app, the last owner of `on_report` waits for the main thread when it goes away, so the
/// server's own thread must never be that owner.
#[test]
fn the_callback_goes_away_on_the_thread_that_stops_the_server() {
    struct Tell(std::sync::mpsc::Sender<std::thread::ThreadId>);
    impl Drop for Tell {
        fn drop(&mut self) {
            let _ = self.0.send(std::thread::current().id());
        }
    }
    let _alone = alone();
    let home = Home::new();
    let (send, receive) = channel();
    let tell = Tell(send);
    let server = Server::start(&home.0, move |_| {
        let _ = &tell;
    });
    drop(server.unwrap());
    let dropped_on = receive.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(dropped_on, std::thread::current().id());
}
