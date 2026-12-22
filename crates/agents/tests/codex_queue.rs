use agents::codex_queue::{Outcome, send_through};
use std::fs;
use std::path::PathBuf;

const THREAD: &str = "0199aaaa-1111-7222-8333-444455556666";

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Only the test's own program, never one of this computer.
fn send(home: &std::path::Path, session: &str, text: &str) -> Outcome {
    let missing = home.join("missing");
    let ending = if cfg!(windows) { ".cmd" } else { "" };
    let program = home.join(format!(".local/bin/codex{ending}"));
    send_through(&[missing, program], home, session, text)
}

fn home(name: &str, originator: &str, program: &str) -> Home {
    let path = std::env::temp_dir().join(format!("clawd-queue-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    let day = path.join(".codex/sessions/2026/12/22");
    fs::create_dir_all(&day).unwrap();
    let meta = format!(r#"{{"type":"session_meta","payload":{{"originator":"{originator}"}}}}"#);
    let log = day.join(format!("rollout-2026-12-22T10-00-00-{THREAD}.jsonl"));
    fs::write(log, meta + "\n").unwrap();
    let bin = path.join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    #[cfg(windows)]
    fs::write(bin.join("codex.cmd"), format!("@echo off\r\n{program}\r\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let codex = bin.join("codex");
        fs::write(&codex, format!("#!/bin/sh\n{program}\n")).unwrap();
        fs::set_permissions(&codex, fs::Permissions::from_mode(0o755)).unwrap();
    }
    Home(path)
}

/// npm's `codex.cmd` goes through `cmd`, which no text with several lines passes whole.
#[cfg(windows)]
#[test]
fn a_message_goes_whole_or_not_at_all() {
    if std::env::var_os("CODEX_HOME").is_some() {
        return;
    }
    let home = home("sent", "codex-tui", "echo %*>\"%CODEX_HOME%\\said\"");
    assert_eq!(send(&home.0, THREAD, "one line"), Outcome::Queued);
    let said = home.0.join(".codex/said");
    let words = fs::read_to_string(&said).unwrap();
    assert!(
        words.contains(THREAD) && words.contains("--message=one line"),
        "{words}"
    );
    fs::remove_file(&said).unwrap();
    assert_eq!(send(&home.0, THREAD, "one\ntwo"), Outcome::NotSent);
    assert!(!said.exists());
}

#[cfg(unix)]
#[test]
fn a_message_goes_whole_to_its_own_conversation() {
    if std::env::var_os("CODEX_HOME").is_some() {
        return;
    }
    let home = home(
        "sent",
        "codex-tui",
        r#"printf '%s\n' "$@" > "$CODEX_HOME/said""#,
    );
    let text = "do $(it) \"now\" 100%\nand more";
    assert_eq!(
        send(&home.0, &format!("codex:{THREAD}"), text),
        Outcome::Queued
    );
    let said = fs::read_to_string(home.0.join(".codex/said")).unwrap();
    assert_eq!(
        said,
        format!("queue\n--thread={THREAD}\n--message={text}\n")
    );
    fs::remove_file(home.0.join(".codex/said")).unwrap();
    for other in ["default", "0199aaaa-1111-7222-8333-444455556667"] {
        assert_eq!(send(&home.0, other, text), Outcome::NotSent);
    }
    assert!(!home.0.join(".codex/said").exists());
}

#[test]
fn a_program_we_do_not_know_and_a_refusal_send_nothing() {
    if std::env::var_os("CODEX_HOME").is_some() {
        return;
    }
    let unknown = home("other", "someone_else", "exit 0");
    assert_eq!(send(&unknown.0, THREAD, "x"), Outcome::NotSent);
    let refused = home(
        "refused",
        "codex_cli_rs",
        if cfg!(windows) {
            "echo no rollout found 1>&2\r\nexit 1"
        } else {
            "echo 'no rollout found' >&2; exit 1"
        },
    );
    assert_eq!(send(&refused.0, THREAD, "x"), Outcome::NotSent);
}
