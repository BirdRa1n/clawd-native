//! Unpacking a package, putting it where the old version is, and taking it away.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
const MAX_FILE_BYTES: u32 = 40 * 1024 * 1024;
/// A virus scanner or a child process may hold a file for a moment.
const PATIENCE: Duration = Duration::from_secs(10);
/// Of the place of the app, only for changing its files.
pub const WORK: &str = ".clawd-native-update";
/// Everything a version ever had in its folder on Windows, the program first: without it, the
/// rest is not a program any more. The scripts are of versions before 0.1.2.
const PARTS: [&str; 6] = [
    "clawd-native.exe",
    "resources",
    "Install.cmd",
    "Uninstall.cmd",
    "setup.ps1",
    WORK,
];

/// Unpacks a package into `folder`, which must not exist yet. A refusal leaves nothing behind.
pub fn unpack(package: &Path, folder: &Path) -> Result<(), String> {
    let bytes = fs::read(package).map_err(|error| error.to_string())?;
    unpack_bytes(&bytes, folder)
}

/// The same for one that is in memory.
pub fn unpack_bytes(bytes: &[u8], folder: &Path) -> Result<(), String> {
    let files = theme::zip_files(bytes)?;
    // Everything is looked at before anything is written.
    let mut seen = HashSet::new();
    let mut total = 0;
    for file in &files {
        let bad = |part: &str| {
            part.ends_with(['.', ' ']) || part.contains(|c: char| c.is_control() || c == ':')
        };
        if file.name.trim_end_matches('/').split('/').any(bad) {
            return Err(format!("unsafe name in the package: {}", file.name));
        }
        // Links would lead out of the folder.
        if !matches!(file.mode & 0o170_000, 0 | 0o100_000 | 0o040_000) {
            return Err(format!("not a plain file in the package: {}", file.name));
        }
        if !seen.insert(file.name.to_lowercase()) {
            return Err(format!("twice in the package: {}", file.name));
        }
        total += u64::from(file.size);
    }
    if total > MAX_UNPACKED_BYTES {
        return Err("the package is too large".into());
    }
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::create_dir(folder).map_err(|error| error.to_string())?;
    let result = files
        .iter()
        .filter(|file| !file.directory)
        .try_for_each(|file| {
            let to = folder.join(&file.name);
            let contents = theme::zip_read(bytes, &file.name, MAX_FILE_BYTES)?;
            fs::create_dir_all(to.parent().unwrap_or(folder))
                .and_then(|()| fs::write(&to, contents))
                .map_err(|error| error.to_string())
        });
    if result.is_err() {
        let _ = fs::remove_dir_all(folder);
    }
    result
}

/// New files in the place of old ones, which are kept until [`Swap::finish`].
#[derive(Debug)]
pub struct Swap {
    into: PathBuf,
    /// Beside the files, so that moving is only a change of name.
    work: PathBuf,
    /// Each name, and whether there was an old one.
    done: Vec<(String, bool)>,
}

impl Swap {
    /// Puts each of `items`, a file or folder and the name it gets, in `into`. When something
    /// fails, everything is as it was. `work` is a folder of `into` that is only for this.
    pub fn start(items: &[(PathBuf, String)], into: &Path, work: &str) -> Result<Self, String> {
        let work = into.join(work);
        let said = |what: &str, error: io::Error| format!("{what}: {error}");
        if work.exists() {
            fs::remove_dir_all(&work).map_err(|error| said("an earlier update", error))?;
        }
        let (new, old) = (work.join("new"), work.join("old"));
        let mut swap = Self {
            into: into.to_owned(),
            work,
            done: Vec::new(),
        };
        // The slow part, and the one that needs room, before the old ones are touched.
        let copied = fs::create_dir_all(&new)
            .and_then(|()| fs::create_dir_all(&old))
            .and_then(|()| (items.iter()).try_for_each(|(from, name)| copy(from, &new.join(name))));
        if let Err(error) = copied {
            let _ = fs::remove_dir_all(&swap.work);
            return Err(said("copying the new version", error));
        }
        for (_, name) in items {
            let place = into.join(name);
            let had = place.exists();
            let moved = if had {
                rename(&place, &old.join(name))
            } else {
                Ok(())
            };
            let result = moved.and_then(|()| {
                swap.done.push((name.clone(), had));
                rename(&new.join(name), &place)
            });
            if let Err(error) = result {
                let problem = said(name, error);
                return Err(match swap.undo() {
                    Ok(()) => problem,
                    Err(worse) => format!("{problem}; the old version was not put back: {worse}"),
                });
            }
        }
        Ok(swap)
    }

    /// Puts the old files back.
    pub fn undo(mut self) -> Result<(), String> {
        let (failed, old) = (self.work.join("failed"), self.work.join("old"));
        let mut problems = Vec::new();
        let _ = fs::create_dir_all(&failed);
        for (name, had) in self.done.drain(..).rev() {
            let place = self.into.join(&name);
            let mut result = Ok(());
            if place.exists() {
                result = rename(&place, &failed.join(&name));
            }
            if had {
                result = result.and_then(|()| rename(&old.join(&name), &place));
            }
            if let Err(error) = result {
                problems.push(format!("{name}: {error}"));
            }
        }
        if problems.is_empty() {
            let _ = fs::remove_dir_all(&self.work);
            Ok(())
        } else {
            // The old files stay in `work`, from where they can still be taken.
            Err(problems.join("; "))
        }
    }

    /// The new version works: the old files go.
    pub fn finish(self) {
        let until = Instant::now() + PATIENCE;
        while fs::remove_dir_all(&self.work).is_err() && self.work.exists() {
            if Instant::now() >= until {
                // The next update removes it.
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// What an unpacked version has, for [`Swap::start`]. The program is the last to change.
pub fn contents(program: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let bad = || io::Error::other("not a packaged version");
    let mut items = Vec::new();
    for entry in fs::read_dir(program.parent().ok_or_else(bad)?)? {
        let entry = entry?;
        let name = entry.file_name().into_string().map_err(|_| bad())?;
        items.push((entry.path(), name));
    }
    items.sort_by_key(|(path, _)| path == program);
    Ok(items)
}

/// Takes the program out of `folder`, and the folder too when nothing else is in it. What is
/// not the program's stays.
pub fn remove_program(folder: &Path) -> Result<(), String> {
    for part in PARTS {
        let path = folder.join(part);
        patiently(|| match fs::symlink_metadata(&path) {
            // A link goes, and not what it leads to.
            Ok(it) if it.is_dir() => fs::remove_dir_all(&path),
            Ok(it) if it.is_symlink() => fs::remove_file(&path).or_else(|_| fs::remove_dir(&path)),
            Ok(_) => fs::remove_file(&path),
            Err(error) => Err(error),
        })
        .or_else(|error| match error.kind() {
            io::ErrorKind::NotFound => Ok(()),
            _ => Err(format!("{part}: {error}")),
        })?;
    }
    let _ = fs::remove_dir(folder);
    Ok(())
}

/// `None` when a copy of the app runs with the same home folder, or its files are changing. The
/// system frees the lock when the process ends, however it ends.
pub fn only_one(own: &Path) -> io::Result<Option<fs::File>> {
    let lock = fs::File::create(own.join("running.lock"))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(error)) => Err(error),
    }
}

/// The same, after waiting for it to end.
pub fn wait_for_end(own: &Path, wait: Duration) -> Option<fs::File> {
    let until = Instant::now() + wait;
    loop {
        if let Ok(Some(lock)) = only_one(own) {
            return Some(lock);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    patiently(|| fs::rename(from, to))
}

fn patiently(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let until = Instant::now() + PATIENCE;
    loop {
        match work() {
            Err(error)
                if error.kind() == io::ErrorKind::PermissionDenied && Instant::now() < until =>
            {
                std::thread::sleep(Duration::from_millis(200));
            }
            result => return result,
        }
    }
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_symlink() {
        return Err(io::Error::other(format!("{} is a link", from.display())));
    }
    if !kind.is_dir() {
        return fs::copy(from, to).map(drop);
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy(&entry.path(), &to.join(entry.file_name()))?;
    }
    Ok(())
}
