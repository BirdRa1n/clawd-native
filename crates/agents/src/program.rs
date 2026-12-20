use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A release such as 2.1.280.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Finds the first `a.b.c` in a text.
    pub(crate) fn find(text: &str) -> Option<Self> {
        text.split(|c: char| !c.is_ascii_digit() && c != '.')
            .find_map(|word| {
                let mut parts = word.split('.').map(str::parse);
                match (parts.next(), parts.next(), parts.next()) {
                    (Some(Ok(a)), Some(Ok(b)), Some(Ok(c))) => Some(Self(a, b, c)),
                    _ => None,
                }
            })
    }
}

/// Where programs usually are. An app opened from the Finder gets a short `PATH`.
pub fn search_folders(home: &Path) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<_> = std::env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .collect();
    folders.extend([
        home.join(".local/bin"),
        home.join(".claude/local"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
    ]);
    folders
}

pub(crate) fn version(program: &Path, folders: &[PathBuf]) -> Option<Version> {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null());
    // Scripts look for their own interpreter.
    if let Ok(path) = std::env::join_paths(folders) {
        command.env("PATH", path);
    }
    let output = command.output().ok()?;
    Version::find(&String::from_utf8_lossy(&output.stdout))
}
