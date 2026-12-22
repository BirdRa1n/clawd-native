//! Codex's hooks: `hooks.json` in Codex's folder, and the `hooks` feature in its `config.toml`,
//! as the original's `hooks/codex-install.js` and `codex-install-utils.js`.

use crate::install::Command;
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The original's order.
pub(crate) const EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "PreCompact",
    "PostCompact",
    "Interrupt",
    "Stop",
    "SessionEnd",
];

const BACKUP_SUFFIX: &str = ".clawd-native-backup";
/// Written beside `config.toml` when we made it.
const MADE_SUFFIX: &str = ".clawd-native-made";

pub(crate) fn entry(cmd: &Command, event: &str) -> Value {
    let timeout = match event {
        "PermissionRequest" => 600,
        // Codex waits for these before it goes on.
        "Interrupt" | "SessionEnd" => 3,
        _ => 30,
    };
    json!({ "hooks": [{ "type": "command", "command": cmd.shell(event), "timeout": timeout }] })
}

/// Codex's folder: `CODEX_HOME` when set to an absolute path, or `~/.codex`.
pub fn home(home: &Path) -> PathBuf {
    let set = std::env::var_os("CODEX_HOME").map(PathBuf::from);
    folder(set, home)
}

/// As [`home`], for a given `CODEX_HOME`.
pub fn folder(codex_home: Option<PathBuf>, home: &Path) -> PathBuf {
    codex_home
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".codex"))
}

fn config_path(home: &Path) -> PathBuf {
    self::home(home).join("config.toml")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[derive(Debug, PartialEq, Eq)]
enum Feature {
    On,
    Off,
    NotABoolean,
    Missing,
}

fn header(line: &str) -> Option<String> {
    let line = line.trim();
    if line.starts_with("[[") || !line.starts_with('[') {
        return None;
    }
    let inside = line[1..].split(']').next()?.trim();
    Some(inside.trim_matches('"').trim_matches('\'').to_owned())
}

/// `(index, key, value)` of the feature's line inside `[features]`.
fn find(lines: &[&str]) -> (Option<usize>, Option<(usize, String, String)>) {
    let mut table = None;
    for (index, line) in lines.iter().enumerate() {
        if let Some(name) = header(line) {
            if table.is_some() {
                break;
            }
            if name == "features" {
                table = Some(index);
            }
            continue;
        }
        if table.is_none() || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key == "hooks" || key == "codex_hooks" {
            let value = value
                .split('#')
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            return (table, Some((index, key.to_owned(), value)));
        }
    }
    (table, None)
}

fn feature(text: &str) -> Feature {
    let lines: Vec<_> = text.lines().collect();
    match find(&lines).1 {
        Some((_, key, _)) if key != "hooks" => Feature::Missing,
        Some((_, _, value)) if value == "true" => Feature::On,
        Some((_, _, value)) if value == "false" => Feature::Off,
        Some(_) => Feature::NotABoolean,
        None => Feature::Missing,
    }
}

/// `config.toml` with the feature on, or a warning when the user turned it off.
pub fn with_feature(text: &str) -> Result<String, String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let borrowed: Vec<&str> = lines.iter().map(String::as_str).collect();
    match find(&borrowed) {
        (_, Some((_, key, value))) if key == "hooks" => match value.as_str() {
            "true" => return Ok(text.to_owned()),
            "false" => {
                return Err(
                    "config.toml already has [features].hooks = false; leaving Codex hooks disabled."
                        .into(),
                );
            }
            _ => {
                return Err(
                    "config.toml already has [features].hooks, but it is not a boolean; leaving it unchanged."
                        .into(),
                );
            }
        },
        // The old name.
        (_, Some((index, _, value))) => {
            if value != "true" {
                return Err(
                    "config.toml has [features].codex_hooks = false; leaving Codex hooks disabled."
                        .into(),
                );
            }
            lines[index] = lines[index].replacen("codex_hooks", "hooks", 1);
        }
        (Some(table), None) => lines.insert(table + 1, "hooks = true".into()),
        (None, None) => {
            if lines.last().is_some_and(|line| !line.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[features]".into());
            lines.push("hooks = true".into());
        }
    }
    let mut out = lines.join(newline);
    out.push_str(newline);
    Ok(out)
}

pub(crate) fn feature_on(home: &Path) -> bool {
    let text = fs::read_to_string(config_path(home)).unwrap_or_default();
    feature(&text) == Feature::On
}

pub(crate) fn enable_feature(home: &Path) -> io::Result<Option<String>> {
    let path = config_path(home);
    let config = crate::file::Config::read(&path)?;
    let before = config.text()?.to_owned();
    let after = match with_feature(&before) {
        Ok(after) => after,
        Err(warning) => return Ok(Some(warning)),
    };
    if after == before && config.before.is_some() {
        return Ok(None);
    }
    match &config.before {
        Some(bytes) => {
            let backup = with_suffix(&config.path, BACKUP_SUFFIX);
            if !backup.exists() {
                fs::write(backup, bytes)?;
            }
        }
        None => fs::write(with_suffix(&config.path, MADE_SUFFIX), b"")?,
    }
    config.replace(after.as_bytes())?;
    Ok(None)
}

/// Gives back `config.toml` as it was, if nothing else changed since we turned the feature on.
pub(crate) fn restore_feature(home: &Path) -> io::Result<()> {
    let path = config_path(home);
    let config = crate::file::Config::read(&path)?;
    let now = config.text()?.to_owned();
    let backup = with_suffix(&config.path, BACKUP_SUFFIX);
    let made = with_suffix(&config.path, MADE_SUFFIX);
    if let Ok(old) = fs::read_to_string(&backup) {
        if with_feature(&old).is_ok_and(|ours| ours == now) {
            config.replace(old.as_bytes())?;
        }
        fs::remove_file(backup)?;
    } else if made.exists() {
        if with_feature("").is_ok_and(|ours| ours == now) {
            config.remove()?;
        }
        fs::remove_file(made)?;
    }
    Ok(())
}
