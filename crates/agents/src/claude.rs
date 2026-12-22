//! Claude Code's `settings.json`. Only our own entries are ever added, changed or removed.
//!
//! Follows `hooks/install.js` of clawd-on-desk.

pub use crate::program::Version;

use crate::program;
use crate::windows_command::{is_windows_path, portable_node, powershell};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const SCRIPT_NAME: &str = "clawd-native-hook.js";
const SCRIPT: &str = include_str!("../../../hooks/clawd-native-hook.js");
const START_NAME: &str = "clawd-native-start.js";
const START: &str = include_str!("../../../hooks/clawd-native-start.js");
const LINE_NAME: &str = "clawd-native-statusline.js";
const LINE: &str = include_str!("../../../hooks/clawd-native-statusline.js");
/// The status line that was there before ours, beside our scripts. The script runs it.
const LINE_BEFORE: &str = "claude-statusline-before.json";
const START_EVENT: &str = "SessionStart";
const BACKUP_NAME: &str = "settings.json.clawd-native-backup";
const TIMEOUT_SECONDS: u32 = 5;
/// The app's first port. If it ever runs on another, the request fails and Claude Code asks in
/// the terminal, as it does when the app is closed.
const PERMISSION_URL: &str = "http://127.0.0.1:23433/permission";
/// As long as Claude Code waits for the original's hook.
const PERMISSION_SECONDS: u32 = 600;
const PERMISSION: &str = "PermissionRequest";
/// The first that starts a program with `args` and no shell.
const WITHOUT_SHELL: Version = Version(2, 1, 160);

/// `WorktreeCreate` is missing on purpose: that hook has to create the worktree, so listening
/// to it breaks `claude -w`.
const EVENTS: [(&str, Version); 17] = [
    ("SessionStart", ALWAYS),
    ("SessionEnd", ALWAYS),
    ("UserPromptSubmit", ALWAYS),
    ("PreToolUse", ALWAYS),
    ("PostToolUse", ALWAYS),
    ("PostToolUseFailure", ALWAYS),
    ("Stop", ALWAYS),
    ("SubagentStart", ALWAYS),
    ("SubagentStop", ALWAYS),
    ("Notification", ALWAYS),
    ("Elicitation", ALWAYS),
    // Blocking: the app answers it from the permission bubble.
    (PERMISSION, ALWAYS),
    ("PreCompact", Version(2, 1, 76)),
    ("PostCompact", Version(2, 1, 76)),
    ("StopFailure", Version(2, 1, 78)),
    ("UserPromptExpansion", Version(2, 1, 265)),
    ("PostToolBatch", Version(2, 1, 280)),
];
const ALWAYS: Version = Version(0, 0, 0);

/// What to install.
#[derive(Clone, Debug)]
pub struct Hook {
    pub node: PathBuf,
    pub script: PathBuf,
    /// Claude Code's. Without it, only the events that every version knows are added.
    pub version: Option<Version>,
    /// The app's program, when a session that starts is to open it.
    pub start: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookStatus {
    Missing,
    /// Some entries are missing or out of date. Installing again repairs them.
    Partial,
    Installed,
    /// The settings cannot be read, so they are left alone. Says why.
    Unreadable(String),
}

pub fn status(claude_home: &Path, hook: &Hook) -> HookStatus {
    let mut settings = match Settings::read(claude_home) {
        Ok(settings) => settings,
        Err(error) => return HookStatus::Unreadable(error.to_string()),
    };
    if !settings.has_ours() {
        HookStatus::Missing
    } else if settings.add(hook) {
        HookStatus::Partial
    } else {
        HookStatus::Installed
    }
}

/// Adds our hooks or repairs them.
pub fn install(claude_home: &Path, hook: &Hook) -> io::Result<()> {
    if !claude_home.is_dir() {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            format!("{} does not exist", claude_home.display()),
        ));
    }
    let mut settings = Settings::read(claude_home)?;
    let is_first = !settings.has_ours();
    if !settings.add(hook) {
        return Ok(());
    }
    if is_first && settings.before.is_some() {
        fs::copy(&settings.path, claude_home.join(BACKUP_NAME))?;
    }
    settings.save()
}

/// Removes our hooks. Gives back the file as it was, if nothing else changed since.
pub fn uninstall(claude_home: &Path) -> io::Result<()> {
    let mut settings = Settings::read(claude_home)?;
    if settings.remove(|_, _| true).is_empty() {
        return Ok(());
    }
    let backup_path = claude_home.join(BACKUP_NAME);
    let backup = fs::read(&backup_path).ok();
    match &backup {
        Some(bytes) if parse(bytes).is_ok_and(|old| tidy(old) == tidy(settings.root.clone())) => {
            settings.replace(bytes)?;
        }
        // We created it.
        None if settings.root.is_empty() => fs::remove_file(&settings.path)?,
        _ => settings.save()?,
    }
    if backup.is_some() {
        fs::remove_file(backup_path)?;
    }
    Ok(())
}

/// Where the script stays when the app moves.
pub fn script_path(home: &Path) -> PathBuf {
    home.join(".clawd-native/hooks").join(SCRIPT_NAME)
}

/// Writes the scripts or brings them up to date. Returns where the main one is.
pub fn write_script(home: &Path) -> io::Result<PathBuf> {
    let path = script_path(home);
    write_one(&path.with_file_name(START_NAME), START)?;
    write_one(&path, SCRIPT)?;
    Ok(path)
}

fn write_one(path: &Path, script: &str) -> io::Result<()> {
    if fs::read(path).is_ok_and(|bytes| bytes == script.as_bytes()) {
        return Ok(());
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // A hook can start at any moment.
    let draft = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&draft, script)?;
    fs::rename(&draft, path)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusLine {
    Missing,
    Ours,
    /// The owner's own, or another program's.
    Other,
}

pub fn status_line(claude_home: &Path) -> io::Result<StatusLine> {
    Ok(match Settings::read(claude_home)?.root.get("statusLine") {
        None | Some(Value::Null) => StatusLine::Missing,
        Some(line) if is_our_line(line) => StatusLine::Ours,
        Some(_) => StatusLine::Other,
    })
}

fn is_our_line(line: &Value) -> bool {
    (line["command"].as_str()).is_some_and(|command| command.contains(LINE_NAME))
}

/// Puts our status line in Claude Code's only place for one. The one that was there is kept in
/// a file, and our script goes on showing what it prints.
pub fn install_status_line(claude_home: &Path, home: &Path, node: &Path) -> io::Result<()> {
    install_status_line_for(claude_home, home, home, node)
}

/// As [`install_status_line`], in a copy at `home` of the home folder that is really `named`.
pub fn install_status_line_for(
    claude_home: &Path,
    home: &Path,
    named: &Path,
    node: &Path,
) -> io::Result<()> {
    let mut settings = Settings::read(claude_home)?;
    let script = script_path(home).with_file_name(LINE_NAME);
    write_one(&script, LINE)?;
    let shown = script_path(named).with_file_name(LINE_NAME);
    let before = settings.root.get("statusLine").cloned();
    let mut ours = match &before {
        // Its padding and the like stay as they were.
        Some(line) if line.is_object() => line.clone(),
        _ => json!({}),
    };
    ours["type"] = "command".into();
    ours["command"] = if is_windows_path(&node.to_string_lossy()) {
        // Claude Code runs it with Git's Bash or, without it, PowerShell.
        let script = shown.to_string_lossy().replace('\\', "/");
        format!("{} \"{script}\"", portable_node(&node.to_string_lossy())).into()
    } else {
        // Of another computer, perhaps, seen from Windows.
        let shown = if cfg!(windows) {
            shown.to_string_lossy().replace('\\', "/").into()
        } else {
            shown
        };
        format!("{} {}", quote(node), quote(&shown)).into()
    };
    if before.as_ref() == Some(&ours) {
        return Ok(());
    }
    if !before.as_ref().is_some_and(is_our_line) {
        // First, so that it is never lost.
        let kept = json!({ "statusLine": before });
        write_one(&script.with_file_name(LINE_BEFORE), &kept.to_string())?;
    }
    settings.root.insert("statusLine".into(), ours);
    settings.save()
}

/// Puts back what was there before ours. A status line that is not ours stays.
pub fn uninstall_status_line(claude_home: &Path, home: &Path) -> io::Result<()> {
    let mut settings = Settings::read(claude_home)?;
    let kept = script_path(home).with_file_name(LINE_BEFORE);
    if settings.root.get("statusLine").is_some_and(is_our_line) {
        let before = match fs::read(&kept) {
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes)?["statusLine"].take(),
            Err(error) if error.kind() == ErrorKind::NotFound => Value::Null,
            Err(error) => return Err(error),
        };
        if before.is_null() {
            settings.root.shift_remove("statusLine");
        } else {
            settings.root.insert("statusLine".into(), before);
        }
        settings.save()?;
    }
    match fs::remove_file(kept) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Brings the script up to date where our status line is in use.
pub fn refresh_status_line(claude_home: &Path, home: &Path) -> io::Result<()> {
    if status_line(claude_home)? == StatusLine::Ours {
        write_one(&script_path(home).with_file_name(LINE_NAME), LINE)?;
    }
    Ok(())
}

/// Claude Code's version. The terminal's and the desktop app's read the same settings, so the
/// older one counts.
pub fn find_version(home: &Path, folders: &[PathBuf]) -> Option<Version> {
    let builds = home.join(if cfg!(windows) {
        "AppData/Roaming/Claude/claude-code"
    } else {
        "Library/Application Support/Claude/claude-code"
    });
    let builds = fs::read_dir(builds).into_iter().flatten().flatten();
    let app = builds
        .filter_map(|folder| Version::find(&folder.file_name().to_string_lossy()))
        .max();
    let mut programs = folders.iter();
    match programs.find_map(|folder| program::program_in(folder, "claude")) {
        Some(program) => {
            let terminal = program::version(&program, folders)?;
            Some(app.map_or(terminal, |app| app.min(terminal)))
        }
        None => app,
    }
}

struct Settings {
    /// The real file, if `settings.json` is a link.
    path: PathBuf,
    before: Option<Vec<u8>>,
    root: Map<String, Value>,
}

impl Settings {
    fn read(claude_home: &Path) -> io::Result<Self> {
        let path = claude_home.join("settings.json");
        match fs::read(&path) {
            Ok(before) => Ok(Self {
                path: fs::canonicalize(&path)?,
                root: parse(&before)?,
                before: Some(before),
            }),
            Err(error) if error.kind() == ErrorKind::NotFound && !path.is_symlink() => Ok(Self {
                path,
                before: None,
                root: Map::new(),
            }),
            Err(error) => Err(error),
        }
    }

    fn has_ours(&self) -> bool {
        let hooks = self.root.get("hooks").and_then(Value::as_object);
        let groups = hooks.into_iter().flat_map(Map::values);
        let groups = groups.filter_map(Value::as_array).flatten();
        let entries = groups.filter_map(|group| group["hooks"].as_array());
        entries.flatten().any(is_ours)
    }

    /// Whether our entries may start Node.js by themselves; see [`run_entry`].
    fn without_shell(&self, hook: &Hook) -> bool {
        // Grok reads these hooks, too, and knows no `args`.
        let home = self.path.parent().and_then(Path::parent);
        let grok = home.is_some_and(|home| home.join(".grok").exists())
            || std::env::var_os("GROK_HOME").is_some_and(|folder| Path::new(&folder).is_dir());
        let has_args = || {
            let hooks = self.root.get("hooks").and_then(Value::as_object);
            let groups = hooks.into_iter().flat_map(Map::values);
            let groups = groups.filter_map(Value::as_array).flatten();
            let entries = groups
                .filter_map(|group| group["hooks"].as_array())
                .flatten();
            entries
                .into_iter()
                .any(|entry| is_ours(entry) && entry["args"].is_array())
        };
        // What was there before is known to work.
        !grok
            && hook
                .version
                .map_or_else(has_args, |version| version >= WITHOUT_SHELL)
    }

    /// Returns whether anything changed.
    fn add(&mut self, hook: &Hook) -> bool {
        let without_shell = self.without_shell(hook);
        let start = hook.start.as_ref();
        let start = start.map(|app| start_entry(hook, app, without_shell));
        let is_start =
            |event: &str, entry: &Value| event == START_EVENT && start.as_ref() == Some(entry);
        let is_current = |event: &str, entry: &Value| {
            let known = EVENTS.iter().find(|(name, _)| *name == event);
            known.is_some_and(|(_, since)| hook.version.is_none_or(|version| version >= *since))
                && *entry == entry_for(hook, event, without_shell)
        };
        let mut seen = BTreeSet::new();
        let mut changed = self.remove(|event, entry| {
            // One per event, and one that opens the app.
            let kind = if is_start(event, entry) {
                START_NAME
            } else if is_current(event, entry) {
                event
            } else {
                return true;
            };
            !seen.insert(kind.to_owned())
        });
        let hooks = self.root.entry("hooks").or_insert_with(|| json!({}));
        let mut wanted = Vec::new();
        if let Some(start) = &start
            && !seen.contains(START_NAME)
        {
            wanted.push((START_EVENT, start.clone()));
        }
        for (event, since) in EVENTS {
            let is_wanted = match hook.version {
                Some(version) => version >= since,
                // What was there before is known to work.
                None => since == ALWAYS || changed.contains(event),
            };
            if is_wanted && !seen.contains(event) {
                wanted.push((event, entry_for(hook, event, without_shell)));
            }
        }
        for (event, entry) in wanted {
            if hooks[event].is_null() {
                hooks[event] = json!([]);
            }
            if let Some(groups) = hooks[event].as_array_mut() {
                groups.push(json!({ "matcher": "", "hooks": [entry] }));
                changed.insert(event.to_owned());
            }
        }
        !changed.is_empty()
    }

    /// Removes our entries that match. Returns the events that had any.
    fn remove(&mut self, mut matches: impl FnMut(&str, &Value) -> bool) -> BTreeSet<String> {
        let mut changed = BTreeSet::new();
        let Some(hooks) = self.root.get_mut("hooks").and_then(Value::as_object_mut) else {
            return changed;
        };
        hooks.retain(|event, groups| {
            let Some(groups) = groups.as_array_mut() else {
                return true;
            };
            let mut removed = false;
            groups.retain_mut(|group| {
                let Some(entries) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                    return true;
                };
                let before = entries.len();
                entries.retain(|entry| !(is_ours(entry) && matches(event, entry)));
                let is_shorter = entries.len() != before;
                removed |= is_shorter;
                !(is_shorter && entries.is_empty())
            });
            if removed {
                changed.insert(event.clone());
            }
            !(removed && groups.is_empty())
        });
        if !changed.is_empty() && hooks.is_empty() {
            self.root.shift_remove("hooks");
        }
        changed
    }

    fn save(&self) -> io::Result<()> {
        let mut text = serde_json::to_string_pretty(&self.root)?;
        let ends_line = |before: &Vec<u8>| before.ends_with(b"\n");
        if self.before.as_ref().is_none_or(ends_line) {
            text.push('\n');
        }
        self.replace(text.as_bytes())
    }

    /// Writes the whole file at once, so Claude Code never reads half of it.
    fn replace(&self, bytes: &[u8]) -> io::Result<()> {
        let draft = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let result = self.write(&draft, bytes);
        if result.is_err() {
            let _ = fs::remove_file(&draft);
        }
        result
    }

    fn write(&self, draft: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut options = fs::File::options();
        options.write(true).create_new(true);
        // Settings can hold keys.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(draft)?;
        if self.before.is_some() {
            file.set_permissions(fs::metadata(&self.path)?.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        if fs::read(&self.path).ok() != self.before {
            return Err(io::Error::other("settings.json changed meanwhile"));
        }
        fs::rename(draft, &self.path)
    }
}

fn parse(bytes: &[u8]) -> io::Result<Map<String, Value>> {
    let invalid = |reason: String| io::Error::new(ErrorKind::InvalidData, reason);
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let root: Value =
        serde_json::from_slice(bytes).map_err(|error| invalid(format!("not JSON: {error}")))?;
    let Value::Object(root) = root else {
        return Err(invalid("not a JSON object".into()));
    };
    match root.get("hooks") {
        None => {}
        Some(Value::Object(hooks)) => {
            if let Some((event, _)) = hooks.iter().find(|(_, groups)| !groups.is_array()) {
                return Err(invalid(format!("\"hooks.{event}\" is not a list")));
            }
        }
        Some(_) => return Err(invalid("\"hooks\" is not an object".into())),
    }
    Ok(root)
}

fn entry_for(hook: &Hook, event: &str, without_shell: bool) -> Value {
    if event == PERMISSION {
        return json!({ "type": "http", "url": PERMISSION_URL, "timeout": PERMISSION_SECONDS });
    }
    run_entry(hook, &hook.script, event, without_shell)
}

/// Opens the app; the state hook beside it finds it once it runs.
fn start_entry(hook: &Hook, app: &Path, without_shell: bool) -> Value {
    let script = hook.script.with_file_name(START_NAME);
    run_entry(hook, &script, &app.to_string_lossy(), without_shell)
}

/// `without_shell` counts on Windows only. There Claude Code's usual shell is Git's Bash, which
/// may be missing and changes paths, so the others get PowerShell, as in the original.
fn run_entry(hook: &Hook, script: &Path, argument: &str, without_shell: bool) -> Value {
    let node = hook.node.to_string_lossy();
    let script_text = script.to_string_lossy();
    let mut entry = if !is_windows_path(&node) {
        // Events need no quotes.
        let argument = if argument.contains('/') {
            quote(Path::new(argument))
        } else {
            argument.into()
        };
        let command = format!("{} {} {argument}", quote(&hook.node), quote(script));
        json!({ "type": "command", "command": command })
    } else if without_shell && node.to_lowercase().ends_with(".exe") {
        json!({ "type": "command", "command": node, "args": [script_text, argument] })
    } else {
        let parts = [&*node, &*script_text, argument].map(String::from);
        json!({ "type": "command", "shell": "powershell", "command": powershell(&parts) })
    };
    // The agent does not wait for us.
    entry["async"] = true.into();
    entry["timeout"] = TIMEOUT_SECONDS.into();
    entry
}

/// For `sh`.
fn quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

fn is_ours(entry: &Value) -> bool {
    let args = entry["args"].as_array().into_iter().flatten();
    let mut words = args.chain([&entry["command"]]).filter_map(Value::as_str);
    words.any(|word| {
        [SCRIPT_NAME, START_NAME]
            .iter()
            .any(|own| word.contains(own))
    }) || entry["url"].as_str() == Some(PERMISSION_URL)
}

/// Without empty lists of hooks.
fn tidy(mut root: Map<String, Value>) -> Map<String, Value> {
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        hooks.retain(|_, groups| groups.as_array().is_none_or(|groups| !groups.is_empty()));
        if hooks.is_empty() {
            root.shift_remove("hooks");
        }
    }
    root
}
