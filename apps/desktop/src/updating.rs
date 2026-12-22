//! Changing the packaged app for a new version of itself.
//!
//! The running app unpacks the new version in its own folder and starts it as
//! `clawd-native apply-update <where the old one is>`. That process waits for the app to end,
//! puts itself in its place and opens it. If the new version does not start, the old one goes
//! back. Later versions must keep understanding these words, and [`started`].

use crate::report;
use serde_json::{Value, json};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use updates::Swap;

pub const MODE: &str = "apply-update";
/// Of the place of the app, only for changing its files.
const WORK: &str = ".clawd-native-update";
/// Here while a new version was opened and has not said that it runs.
const STARTING: &str = "update-starting";
const FAILED: &str = "update-failed.json";
const TO_END: Duration = Duration::from_secs(60);
/// A virus scanner may read the whole new program first.
const TO_START: Duration = Duration::from_secs(90);

/// Where the packaged app is: its folder on Windows, its bundle on macOS. `None` for a build
/// that runs from anywhere else, which nothing replaces.
pub fn installed() -> Option<PathBuf> {
    let resources = platform::native::bundle_resources()?;
    let up = if cfg!(windows) { 1 } else { 2 };
    resources.ancestors().nth(up).map(Path::to_owned)
}

/// The folder whose contents change.
fn changes(target: &Path) -> &Path {
    if cfg!(windows) {
        target
    } else {
        target.parent().unwrap_or(target)
    }
}

/// Whether the owner may change the app where it is. macOS runs an app that was never moved
/// from where it was downloaded in a place of its own, which cannot be written.
pub fn can_change(target: &Path) -> bool {
    let probe = changes(target).join(format!("{WORK}-{}", std::process::id()));
    let made = std::fs::create_dir(&probe).is_ok();
    made && std::fs::remove_dir(&probe).is_ok()
}

/// Unpacks the new version into `folder` and gives its program.
pub fn stage(package: &Path, folder: &Path) -> Result<PathBuf, String> {
    #[cfg(windows)]
    let program = {
        updates::unpack(package, folder)?;
        let app = folder.join("Clawd Native");
        if !app.join("resources").join("themes").is_dir() {
            return Err("the package has no drawings".into());
        }
        app.join("clawd-native.exe")
    };
    #[cfg(target_os = "macos")]
    let program = {
        // The system's own, which keeps what the signature covers.
        run(Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .args([package, folder]))?;
        let app = folder.join("Clawd Native.app");
        run(Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&app))?;
        app.join("Contents/MacOS/clawd-native")
    };
    (program.is_file().then_some(program)).ok_or_else(|| "the package has no program".into())
}

#[cfg(target_os = "macos")]
fn run(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
}

/// Starts the new version's half. The app has to end next.
pub fn hand_over(program: &Path, target: &Path, own: &Path) -> io::Result<()> {
    quiet(Command::new(program).arg(MODE).arg(target), own)
        .spawn()
        .map(drop)
}

/// Not in the folder that changes, which could not be moved then.
fn quiet<'a>(command: &'a mut Command, folder: &Path) -> &'a mut Command {
    agents::without_window(command);
    (command.current_dir(folder))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}

/// The new version's half.
pub fn apply(target: &Path) -> io::Result<()> {
    let own = crate::own_folder()?;
    let result = replace(target, &own);
    if let Err(why) = &result {
        let version = env!("CARGO_PKG_VERSION");
        let text = json!({"version": version, "why": why}).to_string();
        report(std::fs::write(own.join(FAILED), text));
        // The old version tells the owner.
        if let Err(error) = open(target, &own) {
            eprintln!("clawd-native: {error}");
        }
    }
    result.map_err(io::Error::other)
}

fn replace(target: &Path, own: &Path) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let items = items(&program, target).map_err(|error| error.to_string())?;
    // Held while the files change, so that nothing opens the app meanwhile.
    let lock = wait_for_end(own, TO_END).ok_or("the old version did not end")?;
    let swap = Swap::start(&items, changes(target), WORK)?;
    let starting = own.join(STARTING);
    let marked = std::fs::write(&starting, env!("CARGO_PKG_VERSION"));
    drop(lock);
    let opened = marked.and_then(|()| open(target, own));
    let why = match opened {
        Ok(mut child) => {
            if runs(&starting, child.as_mut()) {
                #[cfg(windows)]
                platform::native::set_installed_version(target, env!("CARGO_PKG_VERSION"));
                swap.finish();
                return Ok(());
            }
            if let Some(child) = &mut child {
                let _ = child.kill();
                let _ = child.wait();
            }
            "the new version did not start".to_owned()
        }
        Err(error) => error.to_string(),
    };
    let _ = std::fs::remove_file(&starting);
    let _lock = wait_for_end(own, Duration::from_secs(10));
    swap.undo()?;
    Err(why)
}

/// What the new version has, and the names it gets. The program is the last to change.
fn items(program: &Path, target: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let missing = || io::Error::other("not a packaged version");
    if cfg!(windows) {
        let folder = program.parent().ok_or_else(missing)?;
        let mut items = Vec::new();
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().into_string().map_err(|_| missing())?;
            items.push((entry.path(), name));
        }
        items.sort_by_key(|(path, _)| path == program);
        return Ok(items);
    }
    let app = program.ancestors().nth(3).ok_or_else(missing)?;
    // The owner may have given it another name.
    let name = target.file_name().and_then(|name| name.to_str());
    Ok(vec![(app.to_owned(), name.ok_or_else(missing)?.to_owned())])
}

fn wait_for_end(own: &Path, wait: Duration) -> Option<std::fs::File> {
    let until = Instant::now() + wait;
    loop {
        if let Ok(Some(lock)) = crate::only_one(own) {
            return Some(lock);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Only Windows gives the process: on macOS the system opens the app.
fn open(target: &Path, own: &Path) -> io::Result<Option<Child>> {
    if cfg!(windows) {
        let program = target.join("clawd-native.exe");
        return quiet(&mut Command::new(program), own).spawn().map(Some);
    }
    let status = quiet(Command::new("/usr/bin/open").arg(target), own).status()?;
    (status.success().then_some(None)).ok_or_else(|| io::Error::other("macOS did not open it"))
}

/// Whether the app that was opened said that it runs, and goes on running a little.
fn runs(starting: &Path, child: Option<&mut Child>) -> bool {
    let mut ended = child.map(|child| move || !matches!(child.try_wait(), Ok(None)));
    let mut until = Instant::now() + TO_START;
    let mut gone = false;
    while starting.exists() {
        // Another copy may have been opened just before, and is the one that will say it.
        if !gone && ended.as_mut().is_some_and(|ended| ended()) {
            gone = true;
            until = until.min(Instant::now() + Duration::from_secs(5));
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if gone {
        return true;
    }
    std::thread::sleep(Duration::from_secs(3));
    !ended.as_mut().is_some_and(|ended| ended())
}

/// The app runs: a new version stays.
pub fn started(own: &Path) {
    let _ = std::fs::remove_file(own.join(STARTING));
}

/// The version that was not installed and why, told once.
pub fn take_failure(own: &Path) -> Option<(String, String)> {
    let file = own.join(FAILED);
    let text = std::fs::read_to_string(&file).ok()?;
    let _ = std::fs::remove_file(&file);
    let said: Value = serde_json::from_str(&text).ok()?;
    let part = |name: &str| said[name].as_str().map(str::to_owned);
    Some((part("version")?, part("why")?))
}
