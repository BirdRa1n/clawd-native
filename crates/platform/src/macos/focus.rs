//! Runs what [`clawd_core::focus`] decides, off the main thread.

use clawd_core::focus::{self, Command, Output, Target};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

/// Where tmux is usually installed, as the original looks for it.
const TMUX_PLACES: [&str; 6] = [
    "/opt/homebrew/bin/tmux",
    "/usr/local/bin/tmux",
    "/opt/local/bin/tmux",
    "/usr/bin/tmux",
    "/bin/tmux",
    "/run/current-system/sw/bin/tmux",
];

/// Runs a command after its delay, and kills it at its timeout. Blocks.
pub fn run(command: &Command) -> Output {
    thread::sleep(Duration::from_millis(command.delay_ms));
    let child = std::process::Command::new(&command.program)
        .args(&command.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Output::default();
    };
    let mut stdout = child.stdout.take().expect("piped");
    // Read while it runs, so that a full pipe never holds it.
    let reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + Duration::from_millis(command.timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    Output {
        ok: status.is_some_and(|status| status.success()),
        stdout: reader.join().unwrap_or_default(),
    }
}

/// The tmux program, if installed in one of the usual places.
pub fn tmux_program(home: Option<&Path>) -> Option<PathBuf> {
    let nix = home.map(|home| home.join(".nix-profile/bin/tmux"));
    TMUX_PLACES
        .iter()
        .map(PathBuf::from)
        .chain(nix)
        .find(|path| path.is_file())
}

/// The clients attached to a tmux pane, by pid and name. Blocks for up to half a second.
pub fn tmux_clients(tmux: &Path, socket: Option<&str>, pane: &str) -> Vec<(u32, Option<String>)> {
    let command = focus::tmux_clients_command(&tmux.to_string_lossy(), socket, pane);
    let out = run(&command);
    if out.ok {
        focus::tmux_clients(&out.stdout)
    } else {
        Vec::new()
    }
}

/// Brings the session's terminal forward, then its tab and pane. `raised` runs once the raise is
/// done, on another thread.
pub fn focus(target: Target, tmux: Option<PathBuf>, raised: impl FnOnce() + Send + 'static) {
    let tabs = target.clone();
    thread::spawn(move || {
        focus::raise(&target, &mut run);
        raised();
    });
    thread::spawn(move || {
        focus::iterm_tab(&tabs, &mut run);
        if let Some(tmux) = tmux {
            focus::tmux_pane(&tabs, &tmux.to_string_lossy(), &mut run);
        }
    });
}
