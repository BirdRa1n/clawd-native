//! The terminals with tabs, panes or workspaces of their own: Ghostty, cmux, Orca, herdr,
//! Superset, and the terminals inside VS Code and Cursor. What is on disk is looked for by the
//! caller; only the commands are decided here.

use super::{
    Command, LOOK_AT, Output, QUICK_MS, Run, SCRIPT_MS, TAB_DELAY_MS, Target, base_name, bundle_of,
    first_tty, join,
};
use serde_json::Value;

/// Ghostty's window may still be changing Space after the first focus.
const SETTLE_MS: u64 = 600;
const CLI_MS: u64 = 6000;
const HERDR_MS: u64 = 3000;
const ORCA_DELAY_MS: u64 = 150;
const EDITOR_DELAY_MS: u64 = 800;
const CMUX_TUI: &str = "/Contents/Resources/bin/cmux-tui";
const CMUX: &str = "Contents/Resources/bin/cmux";

/// The pane a session runs in, as its terminal named it to the hook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pane {
    /// `$ORCA_PANE_KEY`, such as `tab:leaf`.
    Orca(String),
    /// `$HERDR_PANE_ID`, such as `w5:p4`, and its server's socket.
    Herdr { id: String, socket: Option<String> },
    /// `$CMUX_TUI_TERMINAL_ID`, and its server's socket.
    Cmux {
        terminal: String,
        socket: Option<String>,
    },
}

impl Pane {
    pub fn orca(key: &str) -> Option<Self> {
        pane_key(key).map(Self::Orca)
    }

    pub fn herdr(id: &str, socket: Option<&str>) -> Option<Self> {
        // It becomes an argument, so it must not look like an option.
        let id = pane_key(id).filter(|id| !id.starts_with('-'))?;
        let socket = socket.and_then(socket_path);
        Some(Self::Herdr { id, socket })
    }

    pub fn cmux(terminal: &str, socket: Option<&str>) -> Option<Self> {
        let terminal = terminal.trim();
        is_hex_id(terminal, "term_").then(|| Self::Cmux {
            terminal: terminal.into(),
            socket: socket.and_then(socket_path),
        })
    }
}

/// Two names joined by a colon.
fn pane_key(value: &str) -> Option<String> {
    let text = value.trim();
    let named =
        |part: &str| !part.is_empty() && part.chars().all(|c| super::is_word(c) || c == '-');
    let (tab, leaf) = text.split_once(':')?;
    (text.len() <= 256 && named(tab) && named(leaf)).then(|| text.into())
}

fn socket_path(value: &str) -> Option<String> {
    let text = value.trim();
    let fine = text.len() <= 4096 && text.starts_with('/') && !text.contains(['\0', '\r', '\n']);
    fine.then(|| text.into())
}

fn is_hex_id(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix).is_some_and(|id| {
        id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// The program `source` runs, as `ps` names it.
fn source_program(target: &Target, run: Run) -> Option<String> {
    let source = target.source.to_string();
    let args = ["-o", "comm=", "-p", &source];
    let comm = run(&Command::new("ps", &args, QUICK_MS));
    comm.ok.then(|| comm.stdout.trim().to_owned())
}

fn is_source(target: &Target, name: &str, run: Run) -> bool {
    source_program(target, run).is_some_and(|comm| base_name(&comm).to_lowercase() == name)
}

fn osascript(script: &str, timeout_ms: u64, delay_ms: u64) -> Command {
    Command {
        delay_ms,
        ..Command::new("osascript", &["-e", script], timeout_ms)
    }
}

// --- Ghostty ---

/// Picks Ghostty's terminal: by its tty, else by its process, else by the folder it is in.
/// `folders` are the session's folder and what it really is.
pub fn ghostty_tab(target: &Target, folders: &[String], run: Run) {
    if folders.is_empty() || !is_source(target, "ghostty", run) {
        return;
    }
    let found = |out: &Output| out.ok && out.stdout.trim().starts_with("ok-");
    let pids: Vec<u32> = target
        .chain
        .iter()
        .copied()
        .filter(|pid| *pid != target.source)
        .take(LOOK_AT)
        .collect();
    if !pids.is_empty() {
        let args = ["-o", "pid=,tty=", "-p", &join(&pids, ",")];
        let ttys = run(&Command::new("ps", &args, QUICK_MS));
        let tty = first_tty(&ttys.stdout).filter(|tty| ttys.ok && super::is_device_name(tty));
        if let Some(tty) = tty {
            let script = ghostty_tty_script(tty);
            if found(&run(&osascript(&script, SCRIPT_MS, TAB_DELAY_MS))) {
                return;
            }
        }
        let script = ghostty_pid_script(&pids);
        if found(&run(&osascript(&script, SCRIPT_MS, TAB_DELAY_MS))) {
            return;
        }
    }
    // A tab that is not selected is reached through the one that is, so that macOS goes to the
    // window's Space instead of bringing the window here.
    let probe = run(&osascript(&ghostty_probe_script(folders), 2 * SCRIPT_MS, 0));
    let through = probe.stdout.trim().strip_prefix("via:");
    if let Some(to) = through.filter(|_| probe.ok) {
        let id = to.split_once('|').and_then(|(_, id)| terminal_id(id));
        let script = id.map_or_else(
            || ghostty_folder_script(folders),
            |id| ghostty_id_script(&id),
        );
        if found(&run(&osascript(&script, SCRIPT_MS, SETTLE_MS))) {
            return;
        }
    }
    let script = ghostty_folder_script(folders);
    run(&osascript(&script, SCRIPT_MS, TAB_DELAY_MS));
}

fn terminal_id(value: &str) -> Option<String> {
    let text = value.replace(['\r', '\n', '\t'], " ").trim().to_owned();
    (!text.is_empty() && text.chars().count() <= 160).then_some(text)
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn quoted_list(texts: &[String]) -> String {
    let texts: Vec<String> = texts.iter().map(|text| quoted(text)).collect();
    texts.join(", ")
}

fn ghostty_tty_script(tty: &str) -> String {
    format!(
        r#"
      tell application "Ghostty"
        set targetTtys to {{"{tty}", "/dev/{tty}"}}
        repeat with ttyLiteral in targetTtys
          try
            set matches to every terminal whose tty ends with (contents of ttyLiteral)
            if (count of matches) > 0 then
              focus (item 1 of matches)
              return "ok-tty"
            end if
          on error errMsg number errNum
            return "unsupported-tty:" & errNum
          end try
        end repeat
        return "miss-tty"
      end tell"#
    )
}

fn ghostty_pid_script(pids: &[u32]) -> String {
    let pids = join(pids, ", ");
    format!(
        r#"
      tell application "Ghostty"
        set targetPids to {{{pids}}}
        repeat with pidLiteral in targetPids
          try
            set matches to every terminal whose pid is (contents of pidLiteral)
            if (count of matches) > 0 then
              focus (item 1 of matches)
              return "ok-pid"
            end if
          on error errMsg number errNum
            return "unsupported-pid:" & errNum
          end try
        end repeat
        return "miss-pid"
      end tell"#
    )
}

fn ghostty_probe_script(folders: &[String]) -> String {
    let folders = quoted_list(folders);
    format!(
        r#"
      tell application "Ghostty"
        set targetCwds to {{{folders}}}
        repeat with cwdLiteral in targetCwds
          repeat with w in windows
            repeat with t in tabs of w
              try
                set matches to (every terminal of t whose working directory is (contents of cwdLiteral))
                if (count of matches) > 0 then
                  set targetTerm to item 1 of matches
                  if selected of t is true then return "direct:" & ((id of targetTerm) as text)
                  set stoneTerminal to (focused terminal of (selected tab of w))
                  focus stoneTerminal
                  return "via:" & ((id of stoneTerminal) as text) & "|" & ((id of targetTerm) as text)
                end if
              end try
            end repeat
          end repeat
        end repeat
        return "miss"
      end tell"#
    )
}

fn ghostty_id_script(id: &str) -> String {
    let id = quoted(id);
    format!(
        r#"
      tell application "Ghostty"
        set targetId to {id}
        repeat with terminalRef in terminals
          try
            if ((id of terminalRef) as text) is targetId then
              focus terminalRef
              return "ok-id"
            end if
          on error errMsg number errNum
            return "unsupported-id:" & errNum
          end try
        end repeat
        return "miss-id"
      end tell"#
    )
}

fn ghostty_folder_script(folders: &[String]) -> String {
    let folders = quoted_list(folders);
    format!(
        r#"
      tell application "Ghostty"
        set targetCwds to {{{folders}}}
        repeat with cwdLiteral in targetCwds
          set matches to every terminal whose working directory is (contents of cwdLiteral)
          if (count of matches) > 0 then
            focus (item 1 of matches)
            return "ok-cwd"
          end if
        end repeat
        return "miss-cwd"
      end tell"#
    )
}

// --- cmux ---

/// Shows cmux's tab. Its version 2 is asked for the terminal the hook named; the versions before
/// it for the panel with the agent's tty, which `panel` finds in the files it keeps.
pub fn cmux_tab(target: &Target, panel: &mut dyn FnMut(&str) -> Option<CmuxPanel>, run: Run) {
    if let Some(Pane::Cmux { terminal, socket }) = &target.pane {
        let comm = source_program(target, run).unwrap_or_default();
        // Only the program beside the server it runs under: a hook never chooses one.
        let bundle = comm.strip_suffix(CMUX_TUI);
        if let Some(bundle) = bundle.filter(|b| b.starts_with('/') && b.ends_with(".app")) {
            return cmux_terminal(
                &format!("{bundle}/{CMUX}"),
                terminal,
                socket.as_deref(),
                run,
            );
        }
    }
    let list = join(&target.chain[..target.chain.len().min(LOOK_AT)], ",");
    if list.is_empty() {
        return;
    }
    let comms = run(&Command::new("ps", &["-o", "comm=", "-p", &list], QUICK_MS));
    let is_cmux = |line: &str| base_name(line.trim()).to_lowercase() == "cmux";
    if !comms.ok || !comms.stdout.lines().any(is_cmux) {
        return;
    }
    let query = "kMDItemCFBundleIdentifier=com.cmuxterm.app";
    let app = run(&Command::new("mdfind", &[query], 2000));
    let app = app.stdout.trim().lines().next().filter(|_| app.ok);
    let program = format!("{}/{CMUX}", app.unwrap_or("/Applications/cmux.app"));
    let args = ["-o", "pid=,tty=", "-p", &list];
    let ttys = run(&Command::new("ps", &args, QUICK_MS));
    let Some(found) = first_tty(&ttys.stdout).filter(|_| ttys.ok).and_then(panel) else {
        return;
    };
    let workspace = ["--workspace", &found.workspace];
    let mut focus = Command::new(&program, &["focus-panel"], SCRIPT_MS);
    focus.args.extend(workspace.map(str::to_owned));
    focus
        .args
        .extend(["--panel", &found.panel].map(str::to_owned));
    focus.delay_ms = TAB_DELAY_MS;
    if run(&focus).ok {
        return;
    }
    let mut select = Command::new(&program, &["select-workspace"], SCRIPT_MS);
    select.args.extend(workspace.map(str::to_owned));
    if run(&select).ok {
        return;
    }
    let panel = quoted(&found.panel);
    let script = format!("tell application \"cmux\" to focus terminal id {panel}");
    run(&osascript(&script, SCRIPT_MS, 0));
}

fn cmux_terminal(program: &str, terminal: &str, socket: Option<&str>, run: Run) {
    let mut env = vec![("CMUX_TUI_TERMINAL_ID".to_owned(), terminal.to_owned())];
    env.extend(socket.map(|socket| ("CMUX_TUI_SOCKET".to_owned(), socket.to_owned())));
    let mut ask = |args: &[&str]| -> Option<Value> {
        let mut all: Vec<&str> = socket.map_or(vec![], |socket| vec!["--socket", socket]);
        all.push("--json");
        all.extend(args);
        let out = run(&Command {
            env: env.clone(),
            // Those of the terminal this app may have been started from.
            without: Some("CMUX_"),
            ..Command::new(program, &all, CLI_MS)
        });
        serde_json::from_str(&out.stdout).ok().filter(|_| out.ok)
    };
    let Some(tab) = ask(&["tab", "caller", "show"]) else {
        return;
    };
    let id = tab["id"].as_str().filter(|id| is_hex_id(id, "tab_"));
    if tab["content_kind"] == "terminal"
        && tab["content_id"] == terminal
        && let Some(id) = id
    {
        ask(&["agents", "terminal", "focus", id]);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CmuxPanel {
    pub workspace: String,
    pub panel: String,
}

/// The panel with this tty in one of cmux's `session-*.json`.
pub fn cmux_panel(session: &str, tty: &str) -> Option<CmuxPanel> {
    let session: Value = serde_json::from_str(session).ok()?;
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    for window in list(&session["windows"]) {
        for workspace in list(&window["tabManager"]["workspaces"]) {
            let Some(id) = workspace["workspaceId"]
                .as_str()
                .filter(|id| !id.is_empty())
            else {
                continue;
            };
            let panels = list(&workspace["panels"]);
            let panel = panels.iter().find_map(|panel| {
                let id = panel["id"].as_str().filter(|id| !id.is_empty())?;
                (panel["ttyName"] == tty).then(|| id.to_owned())
            });
            if let Some(panel) = panel {
                return Some(CmuxPanel {
                    workspace: id.into(),
                    panel,
                });
            }
        }
    }
    None
}

// --- Orca ---

/// Shows Orca's pane, then its window. Its terminals run apart from its window, so nothing else
/// brings it forward; when the pane is not found, nothing moves. `apps` are the places Orca may be.
pub fn orca_pane(target: &Target, program: &str, apps: &[String], run: Run) -> bool {
    let Some(Pane::Orca(key)) = &target.pane else {
        return false;
    };
    // It answers in JSON even when it refuses.
    let mut ask = |args: &[&str], delay_ms: u64| -> Value {
        let out = run(&Command {
            delay_ms,
            ..Command::new(program, args, CLI_MS)
        });
        serde_json::from_str(&out.stdout).unwrap_or_default()
    };
    let list = ask(&["terminal", "list", "--json"], ORCA_DELAY_MS);
    let terminals = list["result"]["terminals"].as_array();
    let Some(terminals) = terminals.filter(|_| list["ok"] == true) else {
        return false;
    };
    let Some(handle) = orca_handle(terminals, key, target.cwd.as_deref()) else {
        return false;
    };
    let args = ["terminal", "switch", "--terminal", &handle, "--json"];
    if ask(&args, 0)["ok"] != true {
        return false;
    }
    apps.iter()
        .any(|app| run(&Command::new("/usr/bin/open", &[app], super::OPEN_MS)).ok)
}

/// The pane itself, else the only one in the deepest worktree around the folder.
fn orca_handle(terminals: &[Value], key: &str, cwd: Option<&str>) -> Option<String> {
    let handle = |terminal: &Value| {
        let handle = terminal["handle"].as_str()?;
        (!handle.is_empty() && !handle.starts_with('-')).then(|| handle.to_owned())
    };
    let (tab, leaf) = key.split_once(':')?;
    let exact = terminals
        .iter()
        .find(|terminal| terminal["tabId"] == tab && terminal["leafId"] == leaf);
    if let Some(handle) = exact.and_then(handle) {
        return Some(handle);
    }
    let clean = |path: &str| {
        let path = path.trim().replace('\\', "/");
        let path = path.trim_end_matches('/').to_owned();
        (!path.is_empty()).then_some(path)
    };
    let cwd = clean(cwd?)?;
    let around: Vec<(usize, String)> = terminals
        .iter()
        .filter_map(|terminal| {
            let worktree = clean(terminal["worktreePath"].as_str()?)?;
            let rest = cwd.strip_prefix(&worktree)?;
            let inside = rest.is_empty() || rest.starts_with('/');
            if inside {
                Some((worktree.len(), handle(terminal)?))
            } else {
                None
            }
        })
        .collect();
    let deepest = around.iter().map(|(length, _)| *length).max()?;
    let mut there = around.iter().filter(|(length, _)| *length == deepest);
    match (there.next(), there.next()) {
        (Some((_, handle)), None) => Some(handle.clone()),
        _ => None,
    }
}

// --- herdr ---

/// Shows herdr's pane in every window attached to its server.
pub fn herdr_pane(target: &Target, program: &str, run: Run) {
    let Some(Pane::Herdr { id, socket }) = &target.pane else {
        return;
    };
    let socket = socket.iter();
    run(&Command {
        env: socket
            .map(|socket| ("HERDR_SOCKET_PATH".to_owned(), socket.clone()))
            .collect(),
        ..Command::new(program, &["agent", "focus", id], HERDR_MS)
    });
}

// --- Superset ---

/// A folder of Superset's, as `.superset` or `.superset-name`, and its database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupersetHome {
    pub folder: String,
    pub database: String,
}

/// Opens Superset's workspace for the session's worktree.
pub fn superset_workspace(target: &Target, folders: &[String], homes: &[SupersetHome], run: Run) {
    if folders.is_empty() || homes.is_empty() || !is_source(target, "superset", run) {
        return;
    }
    for home in homes {
        let Some(scheme) = superset_scheme(&home.folder) else {
            continue;
        };
        for folder in folders {
            let folder = folder.replace('\'', "''");
            let sql = format!(
                "SELECT ws.id FROM workspaces ws JOIN worktrees w ON w.id = ws.worktree_id \
                 WHERE w.path = '{folder}' ORDER BY COALESCE(ws.last_opened_at, 0) DESC LIMIT 1;"
            );
            let args = ["-readonly", &home.database, &sql];
            let out = run(&Command::new("sqlite3", &args, SCRIPT_MS));
            let id = out.stdout.trim();
            // Different on purpose: the original puts anything it read into the address.
            if !out.ok || id.is_empty() || !id.chars().all(|c| super::is_word(c) || c == '-') {
                continue;
            }
            let url = format!("{scheme}://workspace/{id}");
            let args = ["-b", "com.superset.desktop", &url];
            run(&Command::new("/usr/bin/open", &args, SCRIPT_MS));
            return;
        }
    }
}

fn superset_scheme(folder: &str) -> Option<String> {
    let name = folder.strip_prefix(".superset")?;
    if name.is_empty() {
        return Some("superset".into());
    }
    let name = name.strip_prefix('-')?;
    let fine = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    (fine && !name.is_empty()).then(|| format!("superset-{name}"))
}

// --- VS Code and Cursor ---

/// Asks the original's editor extension, if one of the editor's windows has it, for the tab with
/// one of these processes. Its windows listen on five ports of this computer.
pub fn editor_tab(target: &Target, run: Run) {
    if target.chain.is_empty() {
        return;
    }
    let Some(comm) = source_program(target, run) else {
        return;
    };
    let editors = [
        "Visual Studio Code.app",
        "Visual Studio Code - Insiders.app",
        "Cursor.app",
    ];
    let app = bundle_of(&comm).map(base_name);
    if !app.is_some_and(|app| editors.contains(&app)) {
        return;
    }
    let body = format!("{{\"pids\":[{}]}}", join(&target.chain, ","));
    let mut command = Command::new(
        "/usr/bin/curl",
        &[
            "--silent",
            "--noproxy",
            "*",
            "--max-time",
            "0.3",
            "--header",
            "Content-Type: application/json",
            "--data",
            &body,
            "http://127.0.0.1:[23456-23460]/focus-tab",
        ],
        2 * SCRIPT_MS,
    );
    command.delay_ms = EDITOR_DELAY_MS;
    run(&command);
}
