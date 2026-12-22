//! The tunnel with a made-up `ssh`: a script that does what the test asks.
// The made-up `ssh` is a script for `sh`.
#![cfg(unix)]

use remote::profile::Profile;
use remote::ssh::Reason;
use remote::tunnel::{Setup, State, Tunnel};
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn start(name: &str, script: &str) -> (Folder, Tunnel, Receiver<State>) {
    let folder = std::env::temp_dir().join(format!("clawd-tunnel-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join("ssh");
    let text = format!(
        "#!/bin/sh\nD='{}'\necho $$ >> \"$D/pids\"\n{script}\n",
        folder.display()
    );
    fs::write(&program, text).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let profile = json!({ "id": "a", "label": "x", "host": "box" });
    let (send, states) = channel();
    let setup = Setup {
        program,
        profile: Profile::parse(&profile).unwrap(),
        local_port: 5000,
        wait: |_| Duration::from_millis(50),
        on_told: std::sync::Arc::new(|_| {}),
    };
    let tunnel = Tunnel::start(setup, move |state| {
        let _ = send.send(state);
    })
    .unwrap();
    (Folder(folder), tunnel, states)
}

fn next(states: &Receiver<State>) -> State {
    states.recv_timeout(Duration::from_secs(10)).unwrap()
}

fn pids(folder: &Path) -> Vec<String> {
    let text = fs::read_to_string(folder.join("pids")).unwrap();
    text.lines().map(String::from).collect()
}

fn is_running(pid: &str) -> bool {
    let asked = std::process::Command::new("kill")
        .args(["-0", pid])
        .output();
    asked.unwrap().status.success()
}

#[test]
fn connects_and_leaves_nothing_behind() {
    let script = "echo Welcome; echo clawd-native-ready; exec cat";
    let (folder, tunnel, states) = start("open", script);
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Connected);
    let pid = pids(&folder.0).remove(0);
    assert!(is_running(&pid));
    let asked = Instant::now();
    drop(tunnel);
    assert!(asked.elapsed() < Duration::from_secs(2));
    assert!(!is_running(&pid));
}

#[test]
fn one_that_drops_comes_back() {
    let script = "echo clawd-native-ready; [ $(wc -l < \"$D/pids\") -gt 1 ] && exec cat
echo 'client_loop: send disconnect: Broken pipe' >&2; exit 255";
    let (_folder, _tunnel, states) = start("drop", script);
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Connected);
    assert!(matches!(next(&states), State::Waiting(Reason::Network, _)));
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Connected);
}

#[test]
fn a_refused_key_waits_for_the_owner() {
    let script = "echo 'me@box: Permission denied (publickey).' >&2; exit 255";
    let (folder, tunnel, states) = start("refused", script);
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Failed(Reason::Refused));
    assert!(states.recv_timeout(Duration::from_millis(400)).is_err());
    assert_eq!(pids(&folder.0).len(), 1);
    tunnel.try_now();
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Failed(Reason::Refused));
}

#[test]
fn many_errors_do_not_block_it() {
    let script = "yes 'debug: words' | head -c 300000 >&2; echo clawd-native-ready; exec cat";
    let (_folder, _tunnel, states) = start("noise", script);
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Connected);
}

#[test]
fn a_port_still_held_by_the_last_connection_is_tried_again() {
    let script = "N=$(wc -l < \"$D/pids\")
[ $N -eq 2 ] && { echo 'Error: remote port forwarding failed for listen port 23433' >&2; exit 255; }
echo clawd-native-ready; [ $N -gt 2 ] && exec cat
exit 255";
    let (_folder, _tunnel, states) = start("held", script);
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Connected);
    assert!(matches!(next(&states), State::Waiting(Reason::Other, _)));
    assert_eq!(next(&states), State::Connecting);
    assert!(matches!(
        next(&states),
        State::Waiting(Reason::PortTaken, _)
    ));
    assert_eq!(next(&states), State::Connecting);
    assert_eq!(next(&states), State::Connected);
}
