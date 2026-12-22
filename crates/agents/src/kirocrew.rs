//! KiroCrew's `hooks.json`: one list for every event, which its gateway owns while it runs. As
//! the original's `hooks/kirocrew-install.js`.
//!
//! `PreToolUse` is left out on purpose: KiroCrew refuses the tool when that hook fails, and a
//! Node.js that moved would then stop the agent.

use crate::file::{Config, invalid};
use crate::install::{Command, Status, is_ours, parse_object, pretty};
use crate::system::{is_alive, links};
use serde_json::{Map, Value, json};
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;

const EVENTS: [&str; 4] = ["AgentSpawn", "UserPromptSubmit", "PostToolUse", "Stop"];

fn list(root: &mut Map<String, Value>) -> io::Result<&mut Vec<Value>> {
    (root.entry("hooks").or_insert_with(|| json!([])))
        .as_array_mut()
        .ok_or_else(|| invalid("\"hooks\" is not a list".into()))
}

pub(crate) fn status(config: &Config, cmd: &Command) -> io::Result<Status> {
    let mut root = parse_object(config)?;
    let ours: Vec<&Value> = list(&mut root)?.iter().filter(|it| is_ours(it)).collect();
    // An entry the owner turned off in KiroCrew stays off, and is still installed.
    let is_current = |event: &str| {
        let same = |it: &&&Value| it["event"] == event && it["command"] == cmd.shell(event);
        ours.iter().filter(same).count() == 1
    };
    Ok(if ours.is_empty() {
        Status::Missing
    } else if ours.len() == EVENTS.len() && EVENTS.iter().all(|event| is_current(event)) {
        Status::Installed
    } else {
        Status::Partial
    })
}

pub(crate) fn install(path: &Path, cmd: &Command) -> io::Result<()> {
    let _locks = lock(path)?;
    let config = Config::read(path)?;
    let mut root = parse_object(&config)?;
    let before = root.clone();
    let had_ours = before.values().any(is_ours);
    let hooks = list(&mut root)?;
    let mut old: Vec<Value> = Vec::new();
    hooks.retain(|it| {
        if is_ours(it) {
            old.push(it.clone());
        }
        !is_ours(it)
    });
    for (index, event) in EVENTS.iter().enumerate() {
        let kept = old.iter().find(|it| it["event"] == *event);
        let mut entry = kept.cloned().unwrap_or_else(|| {
            json!({
                "id": format!("c1a0d00{}", index + 1),
                "name": format!("Clawd Native — {event}"),
                "event": event,
                "matcher": "",
                "matcher_mode": "glob",
                "command": "",
                "skills": [],
                "timeout": 5,
                "enabled": true,
            })
        });
        entry["command"] = cmd.shell(event).into();
        hooks.push(entry);
    }
    if root == before {
        return Ok(());
    }
    if !had_ours {
        config.back_up()?;
    }
    config.replace(pretty(&Value::Object(root)).as_bytes())
}

pub(crate) fn uninstall(path: &Path) -> io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let _locks = lock(path)?;
    let config = Config::read(path)?;
    let mut root = parse_object(&config)?;
    if !root.values().any(is_ours) {
        return Ok(());
    }
    list(&mut root)?.retain(|it| !is_ours(it));
    let backup_path = config.backup_path();
    let backup = fs::read(&backup_path).ok();
    match &backup {
        Some(bytes) if serde_json::from_slice(bytes).ok() == Some(Value::Object(root.clone())) => {
            config.replace(bytes)?;
        }
        // We made the file.
        None if Value::Object(root.clone()) == json!({ "hooks": [] }) => config.remove()?,
        _ => config.replace(pretty(&Value::Object(root)).as_bytes())?,
    }
    if backup.is_some() {
        fs::remove_file(backup_path)?;
    }
    Ok(())
}

/// KiroCrew's own locks, in its order. Its gateway keeps the list in memory and writes it back
/// after every hook, so nothing written meanwhile would stay.
fn lock(path: &Path) -> io::Result<Vec<File>> {
    let running = || {
        io::Error::other("KiroCrew is running. Stop its gateway, then connect or disconnect again.")
    };
    if let Ok(meta) = fs::symlink_metadata(path)
        && (!meta.is_file() || links(path, &meta)? != 1)
    {
        return Err(invalid("hooks.json is a link".into()));
    }
    let folder = path.parent().ok_or_else(running)?;
    let gateway = folder.join("gateway.lock");
    let pid = fs::read_to_string(&gateway).ok();
    let pid = pid.and_then(|text| text.trim().parse::<i32>().ok());
    if pid.is_some_and(|pid| pid > 0 && is_alive(pid)) {
        return Err(running());
    }
    // Never emptied nor deleted: they are KiroCrew's.
    let file = |path: &Path| {
        let mut options = File::options();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        // Reading and writing, but not deleting: nobody puts another file in its place.
        #[cfg(windows)]
        std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0x3);
        options.open(path)
    };
    let take = |file: File| match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(running()),
        Err(TryLockError::Error(error)) => Err(error),
    };
    let mut locks = vec![take(file(&gateway)?)?];
    // Windows has no locks on folders, and KiroCrew takes none there.
    if cfg!(unix) {
        locks.push(take(File::open(folder)?)?);
    }
    locks.push(take(file(&folder.join("hooks.json.lock"))?)?);
    Ok(locks)
}
