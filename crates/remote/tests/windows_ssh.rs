//! The tunnel with the `ssh` that comes with Windows, at a door where nobody answers.
#![cfg(windows)]

use remote::profile::Profile;
use remote::ssh::Reason;
use remote::tunnel::{Setup, State, Tunnel};
use serde_json::json;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

#[test]
fn says_that_nobody_answers_and_stops_at_once() {
    let system = std::env::var_os("SystemRoot").unwrap();
    let program = PathBuf::from(system).join(r"System32\OpenSSH\ssh.exe");
    if !program.is_file() {
        eprintln!("this Windows has no OpenSSH: skipped");
        return;
    }
    let profile = json!({ "id": "a", "label": "x", "host": "127.0.0.1", "port": 1 });
    let (send, states) = channel();
    let setup = Setup {
        program,
        profile: Profile::parse(&profile).unwrap(),
        local_port: 5000,
        wait: |_| Duration::from_secs(60),
        on_told: std::sync::Arc::new(|_| {}),
    };
    let tunnel = Tunnel::start(setup, move |state| {
        let _ = send.send(state);
    })
    .unwrap();
    let next = || states.recv_timeout(Duration::from_secs(30)).unwrap();
    assert_eq!(next(), State::Connecting);
    assert!(matches!(next(), State::Waiting(Reason::Network, _)));
    let asked = Instant::now();
    drop(tunnel);
    assert!(asked.elapsed() < Duration::from_secs(2));
}
