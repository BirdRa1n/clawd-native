// Adapted from hooks/antigravity-install.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Antigravity's status line, in the only place its settings have for one. One that is the
//! owner's own is never touched.

use crate::file::{Config, quote};
use crate::install::{parse_object, pretty, script_path};
use serde_json::{Value, json};
use std::io;
use std::path::{Path, PathBuf};

pub(crate) const LINE_NAME: &str = "clawd-native-antigravity-line.js";
pub(crate) const LINE: &str = include_str!("../../../hooks/clawd-native-antigravity-line.js");

pub fn settings_path(home: &Path) -> PathBuf {
    home.join(".gemini/antigravity-cli/settings.json")
}

fn is_ours(line: &Value) -> bool {
    (line["command"].as_str()).is_some_and(|command| command.contains(LINE_NAME))
}

/// Only where Antigravity already has settings and no other status line.
pub(crate) fn install_line(home: &Path, node: &Path) -> io::Result<()> {
    let config = Config::read(&settings_path(home))?;
    if config.before.is_none() {
        return Ok(());
    }
    let mut root = parse_object(&config)?;
    let before = root.get("statusLine");
    if before.is_some_and(|line| line.is_object() && !is_ours(line)) {
        return Ok(());
    }
    let script = script_path(home).with_file_name(LINE_NAME);
    let node = node.to_string_lossy();
    let line = json!({
        "type": "",
        "command": format!("{} {}", quote(&node), quote(&script.to_string_lossy())),
        "enabled": true,
    });
    if before == Some(&line) {
        return Ok(());
    }
    root.insert("statusLine".into(), line);
    config.back_up()?;
    config.replace(pretty(&Value::Object(root)).as_bytes())
}

pub(crate) fn uninstall_line(home: &Path) -> io::Result<()> {
    let config = Config::read(&settings_path(home))?;
    let mut root = parse_object(&config)?;
    if !root.get("statusLine").is_some_and(is_ours) {
        return Ok(());
    }
    root.shift_remove("statusLine");
    // The owner's file as it was, when nothing else in it changed.
    let backup = config.backup_path();
    if let Ok(bytes) = std::fs::read(&backup)
        && serde_json::from_slice::<Value>(&bytes)
            .is_ok_and(|was| was == Value::Object(root.clone()))
    {
        config.replace(&bytes)?;
        return std::fs::remove_file(backup);
    }
    config.replace(pretty(&Value::Object(root)).as_bytes())
}
