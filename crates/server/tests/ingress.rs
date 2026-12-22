//! The way in for another computer: only with its secret, and never as this computer's own.

use server::{Ingress, Origin, Permission, Report, Server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

const SECRET: &str = "0123456789abcdef0123456789abcdef";

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type Started = (
    Ingress,
    Server,
    Receiver<Report>,
    Receiver<Permission>,
    Home,
);

fn start(name: &str) -> Started {
    let path = std::env::temp_dir().join(format!("clawd-ingress-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    let home = Home(path);
    let (reports, on_report) = channel();
    let (asks, on_ask) = channel();
    let server = Server::start_with_permissions(
        &home.0,
        move |report| {
            let _ = reports.send(report);
        },
        move |asked| {
            let _ = asks.send(asked);
        },
    )
    .unwrap();
    let origin = Origin {
        profile: "box1".into(),
        label: "Work".into(),
        secret: SECRET.into(),
    };
    let ingress = server.open_ingress(origin).unwrap();
    (ingress, server, on_report, on_ask, home)
}

fn post(port: u16, path: &str, body: &str) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:23433\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all((head + body).as_bytes()).unwrap();
    stream
}

fn answer(mut stream: TcpStream) -> String {
    let limit = Some(Duration::from_secs(5));
    stream.set_read_timeout(limit).unwrap();
    let mut text = String::new();
    let _ = stream.read_to_string(&mut text);
    text
}

const EVENT: &str = r#"{"event":"PreToolUse","state":"working","session_id":"s1","agent_id":"claude-code","folder":"api","cwd":"/work/api","hook_pid":1,"claude_quota":{"claudeWeekly":{}}}"#;

#[test]
fn nothing_gets_in_without_the_secret() {
    let (ingress, server, reports, asks, _home) = start("secret");
    let wrong = [
        "/state".to_string(),
        "/state/".into(),
        "/permission".into(),
        format!("/state/{}", SECRET.replace('0', "1")),
        format!("/state/{}", &SECRET[1..]),
        format!("/state/{SECRET}0"),
        format!("/state/{SECRET}/"),
        format!("/other/{SECRET}"),
    ];
    for path in &wrong {
        let text = answer(post(ingress.port(), path, EVENT));
        assert!(text.starts_with("HTTP/1.1 404 "), "{path}: {text}");
    }
    assert!(reports.try_recv().is_err());
    assert!(asks.try_recv().is_err());
    // And the secret is not an address of the app's own port.
    let text = answer(post(server.port(), &format!("/state/{SECRET}"), EVENT));
    assert!(text.starts_with("HTTP/1.1 404 "), "{text}");
}

#[test]
fn an_event_comes_without_what_acts_here() {
    let (ingress, _server, reports, _asks, _home) = start("event");
    let text = answer(post(ingress.port(), &format!("/state/{SECRET}"), EVENT));
    assert!(text.starts_with("HTTP/1.1 200 "), "{text}");
    let report = reports.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(report.event.session, "ssh:box1:s1");
    assert_eq!(report.event.folder.as_deref(), Some("api · Work"));
    assert!(report.hook_pid.is_none() && report.tmux.is_none() && report.quota.is_none());
    assert!(report.event.cwd.is_none() && report.event.pane.is_none());

    let quota = EVENT.replacen('{', r#"{"metadata_only":true,"#, 1);
    answer(post(ingress.port(), &format!("/state/{SECRET}"), &quota));
    // The limits come alone, under that computer's name.
    let report = reports.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(report.metadata_only && report.quota.is_some());
    assert_eq!(report.computer.as_deref(), Some("Work"));
    assert_eq!(report.event.session, "ssh:box1:s1");
}

#[test]
fn a_permission_is_answered_there() {
    let (ingress, _server, _reports, asks, _home) = start("ask");
    let body = r#"{"hook_event_name":"PermissionRequest","session_id":"s1","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
    let path = format!("/permission/{SECRET}");
    let stream = post(ingress.port(), &path, body);
    let Permission::Asked(asked) = asks.recv_timeout(Duration::from_secs(5)).unwrap() else {
        panic!("not a request");
    };
    assert_eq!(asked.request.session, "ssh:box1:s1");
    asked.reply.answer("{\"x\":1}".into());
    assert!(answer(stream).ends_with("{\"x\":1}"));

    // The tunnel fell: nobody waits any more.
    let stream = post(ingress.port(), &path, body);
    let Permission::Asked(asked) = asks.recv_timeout(Duration::from_secs(5)).unwrap() else {
        panic!("not a request");
    };
    drop(stream);
    let gone = asks.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(gone, Permission::Withdrawn(id) if id == asked.id));
}

#[test]
fn it_closes_when_dropped() {
    let (ingress, _server, ..) = start("close");
    let port = ingress.port();
    drop(ingress);
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}
