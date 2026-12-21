//! Loading and saving the file, always in a temporary folder.

use serde_json::{Value, json};
use settings::{Refused, Store, VERSION};
use std::fs;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("clawd-store-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn read(path: &PathBuf) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn a_fresh_file_is_the_defaults_and_written_on_the_first_change() {
    let folder = folder("fresh");
    let path = folder.join("settings.json");
    let mut store = Store::load(path.clone());
    assert!(store.is_fresh());
    assert_eq!(store.get("soundVolume"), &json!(1));
    assert!(!store.is_saved("soundVolume"));
    assert!(!path.exists());
    store.set("soundVolume", json!(0.5)).unwrap();
    assert!(store.is_saved("soundVolume"));
    let saved = read(&path);
    assert_eq!(saved["soundVolume"], json!(0.5));
    assert_eq!(saved["version"], json!(VERSION));
    let again = Store::load(path);
    assert!(again.get("soundVolume") == &json!(0.5));
    assert!(again.is_saved("soundVolume") && !again.is_saved("gravity"));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_refused_value_changes_nothing() {
    let folder = folder("refused");
    let path = folder.join("settings.json");
    let mut store = Store::load(path.clone());
    assert_eq!(store.set("soundVolume", json!(3)), Err(Refused::Invalid));
    assert_eq!(store.set("nonsense", json!(1)), Err(Refused::Unknown));
    assert_eq!(store.get("soundVolume"), &json!(1));
    assert!(!path.exists());
    // A rule between keys applies on the way in.
    store.set("sessionStaleMs", json!(120_000)).unwrap();
    store.set("workingStaleMs", json!(600_000)).unwrap();
    assert_eq!(store.get("workingStaleMs"), &json!(120_000));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn what_this_version_does_not_know_stays_in_the_file() {
    let folder = folder("extra");
    let path = folder.join("settings.json");
    let file = json!({"version": VERSION, "future": {"a": 1}, "tgApproval": {"enabled": true}});
    fs::write(&path, file.to_string()).unwrap();
    let mut store = Store::load(path.clone());
    assert_eq!(store.extra("future"), Some(&json!({"a": 1})));
    store.set("gravity", json!(true)).unwrap();
    store.set_extra("mine", Some(json!(2))).unwrap();
    let saved = read(&path);
    assert_eq!(saved["future"], json!({"a": 1}));
    assert_eq!(saved["tgApproval"], json!({"enabled": true}));
    assert_eq!(saved["mine"], json!(2));
    assert!(
        saved.get("autoApproveAllPermissions").is_none(),
        "never written"
    );
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_broken_file_is_set_aside() {
    let folder = folder("broken");
    let path = folder.join("settings.json");
    fs::write(&path, "{not json").unwrap();
    let store = Store::load(path.clone());
    assert_eq!(store.get("theme"), &json!("clawd"));
    assert_eq!(
        fs::read_to_string(folder.join("settings.json.bak")).unwrap(),
        "{not json"
    );
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_newer_file_is_read_and_never_overwritten() {
    let folder = folder("newer");
    let path = folder.join("settings.json");
    let file = json!({"version": VERSION + 1, "gravity": true}).to_string();
    fs::write(&path, &file).unwrap();
    let mut store = Store::load(path.clone());
    assert_eq!(store.get("gravity"), &json!(true));
    assert!(store.set("gravity", json!(false)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), file);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_names_of_earlier_builds_are_renamed_once() {
    let folder = folder("legacy");
    let path = folder.join("settings.json");
    let file = json!({"theme": "pebble", "roam": true, "muted": true, "size": 18.0,
        "keepSize": true, "alwaysOnTop": false, "hideInFullscreen": true, "keptSize": 200.0});
    fs::write(&path, file.to_string()).unwrap();
    let store = Store::load(path.clone());
    assert_eq!(store.get("theme"), &json!("pebble"));
    assert_eq!(store.get("freeRoam"), &json!(true));
    assert_eq!(store.get("soundMuted"), &json!(true));
    assert_eq!(store.get("size"), &json!("P:18"));
    assert_eq!(store.get("keepSizeAcrossDisplays"), &json!(true));
    assert_eq!(store.get("petAlwaysOnTop"), &json!(false));
    assert_eq!(store.get("fullscreenAutoHide"), &json!(true));
    assert_eq!(store.extra("keptSize"), Some(&json!(200.0)));
    assert_eq!(store.extra("roam"), None);
    fs::remove_dir_all(&folder).unwrap();
}
