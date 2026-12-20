//! `POST /permission` holds Claude Code's request until the app answers or lets it go.

use server::{Asked, Permission, Server};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

static PORTS: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    PORTS.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("clawd-perm-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start(home: &Home) -> (Server, Receiver<Permission>) {
    let (send, receive) = channel();
    let server =
        Server::start_with_permissions(&home.0, |_| {}, move |event| send.send(event).unwrap())
            .unwrap();
    (server, receive)
}

const BODY: &str = r#"{"hook_event_name":"PermissionRequest","session_id":"s1","tool_name":"Bash","tool_input":{"command":"ls"}}"#;

fn ask(port: u16, body: &str) -> TcpStream {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let head = format!(
        "POST /permission HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all((head + body).as_bytes()).unwrap();
    stream
}

fn answer_of(mut stream: TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer
}

fn asked(events: &Receiver<Permission>) -> Asked {
    match events.recv_timeout(Duration::from_secs(5)).unwrap() {
        Permission::Asked(asked) => *asked,
        other => panic!("{other:?}"),
    }
}

#[test]
fn holds_until_answered() {
    let _alone = alone();
    let home = Home::new("hold");
    let (server, events) = start(&home);
    let mut stream = ask(server.port(), BODY);
    let asked = asked(&events);
    assert_eq!(
        (asked.request.tool.as_str(), asked.request.session.as_str()),
        ("Bash", "s1")
    );
    // Nothing is written while the owner thinks.
    stream
        .set_read_timeout(Some(Duration::from_millis(600)))
        .unwrap();
    let mut byte = [0];
    assert!(
        stream.read(&mut byte).is_err(),
        "an answer came before the owner's"
    );
    asked.reply.answer(r#"{"ok":1}"#.into());
    let answer = answer_of(stream);
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.ends_with("\r\n\r\n{\"ok\":1}"), "{answer}");
}

#[test]
fn letting_go_closes_without_an_answer() {
    let _alone = alone();
    let home = Home::new("leave");
    let (server, events) = start(&home);
    let stream = ask(server.port(), BODY);
    asked(&events).reply.leave();
    assert_eq!(
        answer_of(stream),
        "",
        "Claude Code must see no answer at all"
    );
    // Dropping the reply is the same.
    let stream = ask(server.port(), BODY);
    drop(asked(&events));
    assert_eq!(answer_of(stream), "");
}

#[test]
fn closed_connection_withdraws() {
    let _alone = alone();
    let home = Home::new("withdraw");
    let (server, events) = start(&home);
    let stream = ask(server.port(), BODY);
    let asked = asked(&events);
    // The owner answered in the terminal: Claude Code hangs up.
    stream.shutdown(Shutdown::Both).unwrap();
    drop(stream);
    match events.recv_timeout(Duration::from_secs(5)).unwrap() {
        Permission::Withdrawn(id) => assert_eq!(id, asked.id),
        other => panic!("{other:?}"),
    }
    // A late answer goes nowhere and does not panic.
    asked.reply.answer("{}".into());
}

#[test]
fn unreadable_requests_get_no_answer() {
    let _alone = alone();
    let home = Home::new("bad");
    let (server, events) = start(&home);
    for body in ["{", "[]", "null"] {
        let answer = answer_of(ask(server.port(), body));
        assert!(answer.starts_with("HTTP/1.1 400"), "{body}: {answer}");
    }
    assert!(events.try_recv().is_err(), "nothing reached the app");
    // A large request still fits; a larger one is refused.
    let large = format!(
        r#"{{"tool_name":"Bash","tool_input":{{"command":"{}"}}}}"#,
        "x".repeat(400 * 1024)
    );
    let stream = ask(server.port(), &large);
    asked(&events).reply.leave();
    assert_eq!(answer_of(stream), "");
    // Refused from its length alone, before the body is read.
    let port = server.port();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let head = format!(
        "POST /permission HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        600 * 1024
    );
    stream.write_all(head.as_bytes()).unwrap();
    assert!(answer_of(stream).starts_with("HTTP/1.1 413"));
}

#[test]
fn ids_differ() {
    let _alone = alone();
    let home = Home::new("ids");
    let (server, events) = start(&home);
    let (one, two) = (ask(server.port(), BODY), ask(server.port(), BODY));
    let (a, b) = (asked(&events), asked(&events));
    assert_ne!(a.id, b.id);
    a.reply.leave();
    b.reply.leave();
    drop((one, two));
}
