//! The owner's own check run for real, with small shell scripts.
#![cfg(target_os = "macos")]

use clawd_core::review::{Command, Verdict};
use platform::macos::review;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How many run at once is counted for the whole program.
fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn start(script: &str, timeout_ms: u64) -> (platform::macos::Review, Receiver<Verdict>) {
    let command = Command {
        parts: ["/bin/sh", "-c", script].map(str::to_owned).to_vec(),
        timeout_ms,
    };
    let (send, receive) = channel();
    let running = review(
        command,
        Some("{\"tool\":\"Bash\"}".into()),
        move |verdict| {
            let _ = send.send(verdict);
        },
    );
    (running, receive)
}

fn verdict(script: &str, timeout_ms: u64) -> Verdict {
    let (_running, receive) = start(script, timeout_ms);
    receive.recv_timeout(Duration::from_secs(10)).unwrap()
}

#[test]
fn it_reads_the_request_and_decides_with_its_exit() {
    let _alone = alone();
    let fine = verdict("grep -q '\"tool\":\"Bash\"' && echo fine", 5000);
    assert!(!fine.holds);
    assert_eq!(fine.note.as_deref(), Some("fine"));
    let held = verdict("echo touches prod; echo secret >&2; exit 2", 5000);
    assert!(held.holds && held.warning);
    assert_eq!(held.note.as_deref(), Some("touches prod"));
    // Killed by a signal.
    assert!(verdict("kill -9 $$", 5000).holds);
    // It prints more than is kept, and still ends.
    assert!(!verdict("head -c 300000 /dev/zero | tr '\\0' x", 5000).holds);
}

#[test]
fn what_cannot_start_holds() {
    let _alone = alone();
    let (send, receive) = channel();
    let command = Command {
        parts: vec!["/no/such/gate".into()],
        timeout_ms: 5000,
    };
    let _running = review(command, Some("{}".into()), move |verdict| {
        send.send(verdict).unwrap();
    });
    assert!(receive.recv_timeout(Duration::from_secs(5)).unwrap().holds);
}

#[test]
fn a_slow_one_holds_and_ends_with_what_it_started() {
    let _alone = alone();
    let file = std::env::temp_dir().join(format!("clawd-review-{}", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let script = format!("(sleep 1; touch '{}') & sleep 30", file.display());
    let begun = Instant::now();
    assert!(verdict(&script, 300).holds);
    assert!(begun.elapsed() < Duration::from_secs(3));
    // One that ends but leaves its output open is also slow.
    assert!(verdict("sleep 30 & exit 0", 300).holds);
    std::thread::sleep(Duration::from_millis(1300));
    assert!(!file.exists(), "a child went on");
}

#[test]
fn a_stopped_one_says_nothing() {
    let _alone = alone();
    let (running, receive) = start("sleep 30", 5000);
    std::thread::sleep(Duration::from_millis(200));
    drop(running);
    assert!(receive.recv_timeout(Duration::from_secs(2)).is_err());
}

#[test]
fn a_fifth_at_once_holds() {
    let _alone = alone();
    let four: Vec<_> = (0..4).map(|_| start("sleep 30", 5000)).collect();
    std::thread::sleep(Duration::from_millis(300));
    let begun = Instant::now();
    assert!(verdict("exit 0", 5000).holds);
    assert!(begun.elapsed() < Duration::from_secs(1));
    drop(four);
    std::thread::sleep(Duration::from_millis(300));
    assert!(!verdict("exit 0", 5000).holds);
}
