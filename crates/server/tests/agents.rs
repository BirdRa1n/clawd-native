//! Events of the other agents, and of custom applications (the original's `server-agent-id.js`).

use server::{Report, Server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start() -> (MutexGuard<'static, ()>, Home, Server, Receiver<Report>) {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let home = std::env::temp_dir().join(format!("clawd-server-agents-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let (send, receive) = channel();
    let server = Server::start(&home, move |report| send.send(report).unwrap()).unwrap();
    (guard, Home(home), server, receive)
}

fn post(port: u16, agent: &str) -> String {
    let body = format!(
        r#"{{"state":"working","event":"PreToolUse","session_id":"s","agent_id":"{agent}","folder":"demo"}}"#
    );
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let length = body.len();
    let request = format!(
        "POST /state HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n{body}"
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer.split(' ').nth(1).unwrap_or_default().to_owned()
}

#[test]
fn every_registered_agent_is_followed() {
    let (_guard, _home, server, reports) = start();
    for agent in agents::registry::all() {
        assert_eq!(post(server.port(), &agent.id), "200", "{}", agent.id);
        let report = reports.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(report.event.agent, agent.id);
        assert_eq!(report.event.folder.as_deref(), Some("demo"));
    }
}

#[test]
fn unknown_agents_are_dropped() {
    let (_guard, _home, server, reports) = start();
    for agent in ["nobody", "custom-tool-0123456789ab", "CODEX", "codex "] {
        assert_eq!(post(server.port(), agent), "204", "{agent}");
    }
    assert!(reports.try_recv().is_err());
}

#[test]
fn registered_custom_applications_are_followed() {
    let (_guard, _home, server, reports) = start();
    let id = "custom-my-tool-0123456789ab";
    server.set_custom_agents(vec![id.into(), "custom-bad".into()]);
    assert_eq!(post(server.port(), id), "200");
    assert_eq!(reports.recv().unwrap().event.agent, id);
    // Not the shape of an id the app makes.
    assert_eq!(post(server.port(), "custom-bad"), "204");
    server.set_custom_agents(vec![]);
    assert_eq!(post(server.port(), id), "204");
}

#[test]
fn codex_turn_fields_reach_the_event() {
    let (_guard, _home, server, reports) = start();
    let body = r#"{"state":"idle","event":"Stop","session_id":"codex:s","agent_id":"codex","turn_id":"t1","final_text":true,"stop_hook_active":true,"subagent_session":true,"internal_thread":true}"#;
    let mut stream = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    let request = format!(
        "POST /state HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).unwrap();
    let event = reports.recv_timeout(Duration::from_secs(2)).unwrap().event;
    assert_eq!(event.turn.as_deref(), Some("t1"));
    assert!(event.final_text && event.stop_hook_active && event.subagent_session && event.internal);
}
