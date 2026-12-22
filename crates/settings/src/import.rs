// The rules for older files are adapted from `migrate` in src/prefs.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! What to bring from the settings of clawd-on-desk (`clawd-prefs.json`). It only reads.

use crate::{VERSION, validate_value};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// A settings file is a few kilobytes.
const MOST: u64 = 4 * 1024 * 1024;

/// Where the original keeps its settings on macOS.
pub fn find(home: &Path) -> Option<PathBuf> {
    let support = home.join("Library/Application Support");
    ["clawd-on-desk", "Clawd on Desk"]
        .map(|folder| support.join(folder).join("clawd-prefs.json"))
        .into_iter()
        .find(|file| file.is_file())
}

pub fn read(file: &Path) -> Option<Value> {
    let size = std::fs::metadata(file).ok()?.len();
    let bytes = (size <= MOST).then(|| std::fs::read(file).ok())??;
    serde_json::from_slice(&bytes).ok()
}

/// The wanted keys that the file holds with a value this version takes. `None` when it is not
/// a settings file, or is from a newer version, whose keys may mean something else.
pub fn pick<'a>(raw: &Value, wanted: &[&'a str]) -> Option<Vec<(&'a str, Value)>> {
    let mut raw = raw.as_object()?.clone();
    let version = match raw.get("version") {
        None | Some(Value::Null) => 1.0,
        Some(version) => version.as_f64()?,
    };
    if version > VERSION as f64 {
        return None;
    }
    // One switch hid every bubble before each kind had its own.
    if let (Some(hidden), None) = (
        raw.get("hideBubbles").and_then(Value::as_bool),
        raw.get("permissionBubblesEnabled"),
    ) {
        raw.insert("permissionBubblesEnabled".into(), json!(!hidden));
    }
    // `Control` meant Command on a Mac until version 16.
    if version < 16.0
        && let Some(shortcuts) = raw.get_mut("shortcuts").and_then(Value::as_object_mut)
    {
        for keys in shortcuts.values_mut() {
            if let Some(text) = keys.as_str() {
                let parts = text.split('+').map(|part| {
                    if part.trim().eq_ignore_ascii_case("control") {
                        "CommandOrControl"
                    } else {
                        part
                    }
                });
                *keys = json!(parts.collect::<Vec<_>>().join("+"));
            }
        }
    }
    let found = wanted.iter().filter_map(|key| {
        let value = validate_value(key, raw.get(*key)?)?;
        Some((*key, value))
    });
    Some(found.collect())
}
