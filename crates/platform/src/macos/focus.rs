//! Runs what [`clawd_core::focus`] decides, off the main thread.

use clawd_core::focus::{self, CmuxPanel, Command, Output, Pane, SupersetHome, Target};
use std::collections::HashMap;
use std::fs;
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
    let mut program = std::process::Command::new(&command.program);
    if let Some(start) = command.without {
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with(start) {
                program.env_remove(name);
            }
        }
    }
    let child = program
        .args(&command.args)
        .envs(command.env.iter().map(|(name, value)| (name, value)))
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

/// Every process: its pid, its parent and its program.
pub fn all_processes() -> Vec<(u32, u32, String)> {
    let command = Command {
        program: "ps".into(),
        args: ["-A", "-o", "pid=,ppid=,comm="].map(str::to_owned).to_vec(),
        timeout_ms: 1000,
        delay_ms: 0,
        env: Vec::new(),
        without: None,
    };
    let out = run(&command).stdout;
    let row = |line: &str| {
        let (pid, rest) = line.trim().split_once(char::is_whitespace)?;
        let (parent, path) = rest.trim_start().split_once(char::is_whitespace)?;
        Some((pid.parse().ok()?, parent.parse().ok()?, path.trim().into()))
    };
    out.lines().filter_map(row).collect()
}

/// A terminal's own program. The app's `PATH` is short when Finder opens it.
fn program(name: &str, home: &Path, more: &[String]) -> Option<String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut places: Vec<PathBuf> = std::env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .collect();
    places.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    places.extend([home.join(".cargo/bin"), home.join(".local/bin")]);
    let mut files = (places.iter().map(|folder| folder.join(name))).chain(
        more.iter()
            .map(|app| Path::new(app).join("Contents/Resources/bin").join(name)),
    );
    let found = files.find(|file| file.is_file())?;
    Some(found.to_string_lossy().into_owned())
}

/// Superset's folders in the home folder that have a database.
pub fn superset_homes(home: &Path) -> Vec<SupersetHome> {
    let entries = fs::read_dir(home).into_iter().flatten().flatten();
    let mut homes: Vec<SupersetHome> = entries
        .filter_map(|entry| {
            let folder = entry.file_name().into_string().ok()?;
            let database = entry.path().join("local.db");
            let fine = folder.starts_with(".superset") && database.is_file();
            let database = database.to_string_lossy().into_owned();
            fine.then_some(SupersetHome { folder, database })
        })
        .collect();
    homes.sort_by(|a, b| a.folder.cmp(&b.folder));
    homes
}

/// The panel with this tty in the sessions cmux keeps, the newest first.
pub fn cmux_panel(home: &Path, tty: &str) -> Option<CmuxPanel> {
    let folder = home.join("Library/Application Support/cmux");
    let mut files: Vec<_> = fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let fine = name.starts_with("session-")
                && name.ends_with(".json")
                && !name.contains("-previous");
            let changed = entry.metadata().ok()?.modified().ok()?;
            fine.then(|| (changed, name, entry.path()))
        })
        .collect();
    files.sort();
    let mut texts = files
        .iter()
        .rev()
        .filter_map(|(_, _, path)| fs::read_to_string(path).ok());
    texts.find_map(|text| focus::cmux_panel(&text, tty))
}

/// Brings the session's terminal forward, then its tab and pane. `raised` runs once the raise is
/// done, on another thread.
pub fn focus(target: Target, tmux: Option<PathBuf>, raised: impl FnOnce() + Send + 'static) {
    let tabs = target.clone();
    let home = std::env::home_dir().unwrap_or_default();
    thread::spawn(move || {
        if matches!(target.pane, Some(Pane::Orca(_))) {
            let own = home.join("Applications/Orca.app");
            let apps = [
                "/Applications/Orca.app".into(),
                own.to_string_lossy().into(),
            ];
            if let Some(orca) = program("orca", &home, &apps) {
                focus::orca_pane(&target, &orca, &apps, &mut run);
            }
        } else {
            focus::raise(&target, &mut run);
        }
        raised();
    });
    thread::spawn(move || pick_tab(&tabs, tmux.as_deref()));
}

fn pick_tab(target: &Target, tmux: Option<&Path>) {
    let home = std::env::home_dir().unwrap_or_default();
    // Each terminal asks `ps` who the source is, so the answers are kept for the others.
    let mut known: HashMap<Vec<String>, Output> = HashMap::new();
    let run = &mut |command: &Command| {
        if command.program != "ps" {
            return run(command);
        }
        let out = known.entry(command.args.clone());
        out.or_insert_with(|| run(command)).clone()
    };
    focus::iterm_tab(target, run);
    if let Some(tmux) = tmux {
        focus::tmux_pane(target, &tmux.to_string_lossy(), run);
    }
    if matches!(target.pane, Some(Pane::Herdr { .. }))
        && let Some(herdr) = program("herdr", &home, &[])
    {
        focus::herdr_pane(target, &herdr, run);
    }
    let mut folders: Vec<String> = target.cwd.iter().cloned().collect();
    let real = (target.cwd.as_ref()).and_then(|cwd| fs::canonicalize(cwd).ok());
    if let Some(real) = real.map(|real| real.to_string_lossy().into_owned())
        && !folders.contains(&real)
    {
        folders.push(real);
    }
    focus::ghostty_tab(target, &folders, run);
    focus::cmux_tab(target, &mut |tty| cmux_panel(&home, tty), run);
    focus::superset_workspace(target, &folders, &superset_homes(&home), run);
    focus::editor_tab(target, run);
}
