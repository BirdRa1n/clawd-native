//! The whole way with the system's own `ssh` and `sshd`: a server on `127.0.0.1` with keys made
//! for the test, whose commands run in a temporary home. The owner's `~/.ssh` is not used.
#![cfg(target_os = "macos")]

use remote::deploy::Remote;
use remote::profile::Profile;
use remote::relay::Told;
use remote::ssh::Reason;
use remote::tunnel::{Setup, State, Tunnel};
use serde_json::json;
use server::{Origin, Permission, Server};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

const SECRET: &str = "0123456789abcdef0123456789abcdef";

struct Sshd {
    child: Child,
    folder: PathBuf,
}

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn free_port(ports: impl IntoIterator<Item = u16>) -> u16 {
    let taken = |port| TcpListener::bind(("127.0.0.1", port)).ok();
    let found = ports.into_iter().find_map(taken).expect("a free port");
    found.local_addr().unwrap().port()
}

fn script(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn run_sshd(folder: &Path, port: u16, forwards: bool) -> Child {
    let at = folder.display();
    let config = format!(
        "ListenAddress 127.0.0.1\nPort {port}\nHostKey {at}/host\nAuthorizedKeysFile {at}/key.pub\n\
         PidFile none\nStrictModes no\nUsePAM no\nPasswordAuthentication no\n\
         KbdInteractiveAuthentication no\nForceCommand {at}/command\n"
    );
    let forwarding = if forwards { "yes" } else { "no" };
    let config = format!("{config}AllowTcpForwarding {forwarding}\n");
    fs::write(folder.join("sshd_config"), config).unwrap();
    let child = Command::new("/usr/sbin/sshd")
        .args(["-D", "-e", "-f"])
        .arg(folder.join("sshd_config"))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(started.elapsed() < Duration::from_secs(5), "sshd is not up");
        std::thread::sleep(Duration::from_millis(50));
    }
    child
}

#[test]
fn hooks_and_permissions_come_through_a_real_connection() {
    the_whole_way(false);
}

/// The server allows no forwarding: our program there carries the connections.
#[test]
fn they_come_where_forwarding_is_forbidden() {
    the_whole_way(true);
}

fn the_whole_way(stdio: bool) {
    // One at a time: they share the few ports of the tunnel.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|poison| poison.into_inner());
    let folder =
        std::env::temp_dir().join(format!("clawd-real-ssh-{}-{stdio}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    let home = folder.join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::write(home.join(".claude/settings.json"), "{}").unwrap();
    for key in ["host", "key"] {
        let made = Command::new("/usr/bin/ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(folder.join(key))
            .status();
        assert!(made.unwrap().success());
    }
    let node = Command::new("sh").args(["-c", "command -v node"]).output();
    let node = String::from_utf8(node.unwrap().stdout).unwrap();
    let node_folder = Path::new(node.trim())
        .parent()
        .unwrap()
        .display()
        .to_string();
    script(
        &folder.join("command"),
        &format!(
            "#!/bin/sh\nexport HOME='{}' PATH='{node_folder}:/usr/bin:/bin'\nunset CODEX_HOME\ncd \"$HOME\"\nexec sh -c \"$SSH_ORIGINAL_COMMAND\"\n",
            home.display()
        ),
    );
    // Its own configuration and known hosts, in place of the owner's.
    let known = folder.join("known");
    script(
        &folder.join("ssh"),
        &format!(
            "#!/bin/sh\nexec /usr/bin/ssh -F /dev/null -o IdentitiesOnly=yes -o IdentityAgent=none -o GlobalKnownHostsFile=/dev/null -o UserKnownHostsFile='{}' \"$@\"\n",
            known.display()
        ),
    );
    let port = free_port([0]);
    let mut sshd = Sshd {
        child: run_sshd(&folder, port, !stdio),
        folder: folder.clone(),
    };
    let user = String::from_utf8(Command::new("id").arg("-un").output().unwrap().stdout).unwrap();
    let remote_port = free_port((23433..=23437).rev());
    let profile = Profile::parse(&json!({
        "id": "a", "label": "Work", "host": format!("{}@127.0.0.1", user.trim()), "port": port,
        "identityFile": folder.join("key"), "remoteForwardPort": remote_port,
        "tunnelMode": if stdio { "stdio" } else { "reverse" },
    }))
    .unwrap();
    let program = folder.join("ssh");
    let remote = Remote {
        program: &program,
        profile: &profile,
        line: true,
    };

    // A computer never seen before is not trusted by the app.
    assert_eq!(
        remote.install(SECRET),
        Err(remote::deploy::Problem::Ssh(Reason::HostKey))
    );
    let host_key = fs::read_to_string(folder.join("host.pub")).unwrap();
    fs::write(&known, format!("[127.0.0.1]:{port} {host_key}")).unwrap();
    let done = remote.install(SECRET).unwrap();
    assert_eq!(done.agents, ["claude-code"]);

    let own = folder.join("app");
    fs::create_dir_all(&own).unwrap();
    let (reports, on_report) = channel();
    let (asks, on_ask) = channel();
    let app = Server::start_with_permissions(
        &own,
        move |report| {
            let _ = reports.send(report);
        },
        move |asked| {
            let _ = asks.send(asked);
        },
    )
    .unwrap();
    let ingress = app
        .open_ingress(Origin {
            profile: "a".into(),
            label: "Work".into(),
            secret: SECRET.into(),
        })
        .unwrap();
    let (send, states) = channel();
    let (told, on_told) = channel();
    let setup = Setup {
        program: program.clone(),
        profile: profile.clone(),
        local_port: ingress.port(),
        wait: |_| Duration::from_millis(300),
        on_told: std::sync::Arc::new(move |it| {
            let _ = told.send(it);
        }),
    };
    let tunnel = Tunnel::start(setup, move |state| {
        let _ = send.send(state);
    })
    .unwrap();
    let until = |wanted: State| {
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(20) {
            match states.recv_timeout(Duration::from_secs(20)).unwrap() {
                state if state == wanted => return,
                State::Failed(reason) => panic!("{reason:?}"),
                _ => {}
            }
        }
        panic!("never {wanted:?}");
    };
    until(State::Connected);

    // The hook installed there, as Claude Code runs it.
    let settings = fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    let settings: serde_json::Value = serde_json::from_str(&settings).unwrap();
    let command = settings["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"].clone();
    let say = |session: &str| {
        let mut hook = Command::new("sh")
            .args(["-c", command.as_str().unwrap()])
            .env("HOME", &home)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let text = json!({ "session_id": session, "cwd": "/w/api" }).to_string();
        let mut input = hook.stdin.take().unwrap();
        input.write_all(text.as_bytes()).unwrap();
        drop(input);
        hook.wait().unwrap();
    };
    say("s1");
    let report = on_report.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(report.event.session, "ssh:a:s1");
    assert_eq!(report.event.folder.as_deref(), Some("api · Work"));

    // A permission, at the address written there.
    let url = settings["hooks"]["PermissionRequest"][0]["hooks"][0]["url"].clone();
    let path = url
        .as_str()
        .unwrap()
        .splitn(4, '/')
        .last()
        .unwrap()
        .to_owned();
    let body = r#"{"session_id":"s1","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
    let mut stream = TcpStream::connect(("127.0.0.1", remote_port)).unwrap();
    write!(stream, "POST /{path} HTTP/1.1\r\nHost: 127.0.0.1:{remote_port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let Permission::Asked(asked) = on_ask.recv_timeout(Duration::from_secs(5)).unwrap() else {
        panic!("not a request");
    };
    asked.reply.answer("{\"yes\":1}".into());
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    assert!(answer.ends_with("{\"yes\":1}"), "{answer}");

    // What Codex writes there, without what was said.
    let day = home.join(".codex/sessions/2026/12/22");
    fs::create_dir_all(&day).unwrap();
    let thread = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
    let line =
        json!({ "type": "event_msg", "payload": { "type": "user_message", "message": "SECRET" } });
    fs::write(
        day.join(format!("rollout-2026-12-22T10-00-00-{thread}.jsonl")),
        format!("{line}\n"),
    )
    .unwrap();
    let lines = loop {
        match on_told.recv_timeout(Duration::from_secs(5)).unwrap() {
            Told::Log { lines, .. } => break lines,
            _ => continue,
        }
    };
    assert!(lines[0].contains("user_message") && !lines[0].contains("SECRET"));

    // The server goes away and comes back: so does the tunnel.
    let _ = sshd.child.kill();
    let _ = sshd.child.wait();
    let children = Command::new("pkill")
        .args(["-f", &format!("sshd.*{}", folder.display())])
        .status();
    drop(children);
    let lost = Command::new("pkill")
        .args(["-f", &format!("UserKnownHostsFile={}", known.display())])
        .status();
    assert!(lost.unwrap().success());
    sshd.child = run_sshd(&folder, port, !stdio);
    until(State::Connected);
    say("s2");
    let report = on_report.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(report.event.session, "ssh:a:s2");

    // Closed here, nothing is left open there.
    drop(tunnel);
    let started = Instant::now();
    while TcpListener::bind(("127.0.0.1", remote_port)).is_err() {
        assert!(started.elapsed() < Duration::from_secs(5), "still open");
        std::thread::sleep(Duration::from_millis(50));
    }
    remote.uninstall().unwrap();
    let left = fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert_eq!(left, "{}");
}
