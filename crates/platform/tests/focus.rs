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
        env: Vec::new(),
        without: None,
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
fn the_environment_is_added_to_and_cleaned() {
    let mut print = command("/usr/bin/env", &[], 2000, 0);
    print.env = vec![("CARGO_MINE".into(), "1".into())];
    let before = run_command(&print).stdout;
    assert!(before.contains("CARGO_MINE=1") && before.contains("CARGO_MANIFEST_DIR="));
    // Cargo sets several for its tests. What is added stays.
    print.without = Some("CARGO_");
    let after = run_command(&print).stdout;
    assert!(after.contains("CARGO_MINE=1") && !after.contains("CARGO_MANIFEST_DIR="));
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

#[test]
fn what_the_terminals_keep_is_found() {
    use platform::macos::{all_processes, cmux_panel, superset_homes};
    let me = std::process::id();
    let all = all_processes();
    assert!(all.iter().any(|(pid, parent, path)| {
        *pid == me && *parent == std::os::unix::process::parent_id() && path.contains("focus")
    }));

    let home = std::env::temp_dir().join(format!("clawd-focus-{me}"));
    let cmux = home.join("Library/Application Support/cmux");
    std::fs::create_dir_all(&cmux).unwrap();
    let session = |tty: &str| {
        format!(
            r#"{{"windows":[{{"tabManager":{{"workspaces":[{{"workspaceId":"W","panels":[{{"id":"P","ttyName":"{tty}"}}]}}]}}}}]}}"#
        )
    };
    std::fs::write(cmux.join("session-a.json"), session("ttys001")).unwrap();
    std::fs::write(cmux.join("session-b-previous.json"), session("ttys002")).unwrap();
    std::fs::write(cmux.join("session-c.json"), "{").unwrap();
    assert_eq!(cmux_panel(&home, "ttys001").unwrap().workspace, "W");
    assert_eq!(cmux_panel(&home, "ttys002"), None);

    for folder in [".superset", ".superset-dev", ".superset-empty", "superset"] {
        std::fs::create_dir(home.join(folder)).unwrap();
    }
    for folder in [".superset", ".superset-dev", "superset"] {
        std::fs::write(home.join(folder).join("local.db"), "").unwrap();
    }
    let found = superset_homes(&home);
    let found: Vec<&str> = found.iter().map(|home| home.folder.as_str()).collect();
    assert_eq!(found, [".superset", ".superset-dev"]);
    std::fs::remove_dir_all(&home).unwrap();
}
