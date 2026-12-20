//! The real program converts themes in a second process.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use theme::{cached, prepare};

const LIMIT: Duration = Duration::from_secs(60);
const DRAWING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="12" y="10" width="40" height="48" fill="#f00"/></svg>"##;
const THEME: &str = r#"{
    "schemaVersion": 1, "name": "Blob", "version": "1",
    "viewBox": {"x": 0, "y": 0, "width": 64, "height": 64},
    "layout": {"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}},
    "states": {"idle": ["idle.svg"], "working": ["idle.svg"], "thinking": ["idle.svg"], "sleeping": ["idle.svg"]},
    "sleepSequence": {"mode": "direct"}
}"#;

struct Home {
    root: PathBuf,
    theme: PathBuf,
    cache: PathBuf,
}

impl Home {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("clawd-app-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let theme = root.join("themes/blob");
        fs::create_dir_all(theme.join("assets")).unwrap();
        fs::write(theme.join("theme.json"), THEME).unwrap();
        fs::write(theme.join("assets/idle.svg"), DRAWING).unwrap();
        let cache = root.join("theme-cache");
        Self { root, theme, cache }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn converter(theme: &Path, out: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_clawd-native"));
    command.arg("convert-theme").arg(theme).arg(out);
    command
}

fn shell(script: &str) -> impl Fn(&Path, &Path) -> Command {
    move |_, _| {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }
}

fn never(_: &Path, _: &Path) -> Command {
    panic!("converted again")
}

#[test]
fn second_start_reads_the_cache() {
    let home = Home::new("second");
    let first = prepare(&home.theme, &home.cache, LIMIT, converter).unwrap();
    assert!(first.join("idle.svg/clip.json").is_file());
    assert!(
        theme::read(&first).is_err(),
        "the result is no theme source"
    );
    assert_eq!(
        prepare(&home.theme, &home.cache, LIMIT, never),
        Ok(first.clone())
    );
    assert_eq!(cached(&home.theme, &home.cache), Some(first));
    let left = fs::read_dir(&home.cache).unwrap().count();
    assert_eq!(left, 1, "no temporary folder stays");
}

#[test]
fn edited_drawing_is_converted_again() {
    let home = Home::new("edited");
    prepare(&home.theme, &home.cache, LIMIT, converter).unwrap();
    let edited = DRAWING.replace("#f00", "#0f0f0f");
    fs::write(home.theme.join("assets/idle.svg"), edited).unwrap();
    assert_eq!(cached(&home.theme, &home.cache), None);
    prepare(&home.theme, &home.cache, LIMIT, converter).unwrap();
    assert!(cached(&home.theme, &home.cache).is_some());
}

#[test]
fn half_written_cache_is_ignored() {
    let home = Home::new("half");
    let folder = prepare(&home.theme, &home.cache, LIMIT, converter).unwrap();
    fs::remove_file(folder.join("complete")).unwrap();
    assert_eq!(cached(&home.theme, &home.cache), None);
    assert_eq!(
        prepare(&home.theme, &home.cache, LIMIT, converter),
        Ok(folder)
    );
}

#[test]
fn slow_conversion_is_stopped() {
    let home = Home::new("slow");
    let start = Instant::now();
    let limit = Duration::from_millis(300);
    let error = prepare(&home.theme, &home.cache, limit, shell("exec sleep 20")).unwrap_err();
    assert!(error.contains("too long"), "{error}");
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(fs::read_dir(&home.cache).unwrap().count(), 0);
}

#[test]
fn crash_is_reported() {
    let home = Home::new("crash");
    let error = prepare(&home.theme, &home.cache, LIMIT, shell("kill -SEGV $$")).unwrap_err();
    assert!(error.contains("crashed"), "{error}");
    let error = prepare(&home.theme, &home.cache, LIMIT, shell("exit 0")).unwrap_err();
    assert!(error.contains("incomplete"), "{error}");
}

#[test]
fn a_bad_drawing_is_named() {
    let home = Home::new("bad");
    fs::write(home.theme.join("assets/idle.svg"), "<svg").unwrap();
    let error = prepare(&home.theme, &home.cache, LIMIT, converter).unwrap_err();
    assert!(error.contains("idle.svg"), "{error}");
}
