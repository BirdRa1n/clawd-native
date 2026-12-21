//! Running the focus commands for real: only harmless programs.
#![cfg(target_os = "macos")]

use clawd_core::focus::Command;
use platform::macos::run_command;
use std::time::{Duration, Instant};

fn command(program: &str, args: &[&str], timeout_ms: u64, delay_ms: u64) -> Command {
    Command {
        program: program.into(),
        args: args.iter().map(|arg| (*arg).into()).collect(),
        timeout_ms,
        delay_ms,
    }
}

#[test]
fn reads_what_it_prints() {
    let me = std::process::id().to_string();
    let out = run_command(&command("ps", &["-o", "pid=", "-p", &me], 2000, 0));
    assert!(out.ok);
    assert_eq!(out.stdout.trim(), me);
}

#[test]
fn a_slow_program_is_stopped() {
    let start = Instant::now();
    let out = run_command(&command("/bin/sleep", &["5"], 100, 0));
    assert!(!out.ok);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn waits_its_delay_and_reports_failures() {
    let start = Instant::now();
    let out = run_command(&command("/usr/bin/false", &[], 1000, 150));
    assert!(!out.ok);
    assert!(start.elapsed() >= Duration::from_millis(150));
    assert!(!run_command(&command("/no/such/program", &[], 1000, 0)).ok);
}
