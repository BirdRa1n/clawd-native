//! Whether the app can live in a folder.

use platform::native::{free_space, same_place};
use std::path::{Component, Path, PathBuf, Prefix};

pub const NAME: &str = "Clawd Native";
const PROGRAM: &str = "clawd-native.exe";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing, or not from a drive on.
    NotWhole,
    /// It has letters that no folder may have.
    Letters,
    NoDrive,
    /// Of Windows or of all accounts: the app could not update itself there.
    Protected,
    /// In the folder of the app's data, or in the installed app.
    Taken,
    CannotWrite,
    NoRoom,
}

/// What a choice is held against.
pub struct Around {
    /// `~/.clawd-native`.
    pub own: PathBuf,
    /// Where the app is now.
    pub installed: Option<PathBuf>,
    /// Folders only an administrator changes.
    pub protected: Vec<PathBuf>,
    /// How many bytes the app takes.
    pub size: u64,
}

impl Around {
    pub fn new(own: PathBuf, installed: Option<PathBuf>, size: u64) -> Self {
        let names = [
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
            "SystemRoot",
        ];
        let protected = names.iter().filter_map(std::env::var_os);
        Self {
            own,
            installed,
            protected: protected.map(PathBuf::from).collect(),
            size,
        }
    }

    /// The folder the app gets when the owner writes `typed`: that one, or one with its name in
    /// it when it has other things.
    pub fn look_at(&self, typed: &str) -> Result<PathBuf, Refusal> {
        let typed = Path::new(typed.trim().trim_matches('"'));
        let mut parts = typed.components();
        let drive = matches!(parts.next(), Some(Component::Prefix(it)) if matches!(it.kind(), Prefix::Disk(_)));
        if !drive || parts.next() != Some(Component::RootDir) {
            return Err(Refusal::NotWhole);
        }
        for part in parts {
            let Component::Normal(name) = part else {
                return Err(Refusal::NotWhole);
            };
            let name = name.to_string_lossy();
            let bad = |c: char| c.is_control() || r#"<>:"|?*"#.contains(c);
            if name.contains(bad) || name.ends_with(['.', ' ']) {
                return Err(Refusal::Letters);
            }
        }
        let folder = if is_for_us(typed) {
            typed.components().collect()
        } else {
            typed.join(NAME)
        };
        if self.protected.iter().any(|it| is_in(&folder, it)) {
            return Err(Refusal::Protected);
        }
        let taken = |it: &PathBuf| is_in(&folder, it) && !same_place(&folder, it);
        if is_in(&folder, &self.own) || self.installed.as_ref().is_some_and(taken) {
            return Err(Refusal::Taken);
        }
        let there = folder.ancestors().find(|it| it.exists());
        let there = there.ok_or(Refusal::NoDrive)?;
        let probe = there.join(format!(".clawd-native-probe-{}", std::process::id()));
        if std::fs::create_dir(&probe).is_err() {
            return Err(Refusal::CannotWrite);
        }
        let _ = std::fs::remove_dir(&probe);
        // Twice: the new files are written before the old ones go.
        if free_space(&folder).is_some_and(|free| free < self.size * 2) {
            return Err(Refusal::NoRoom);
        }
        Ok(folder)
    }
}

/// Whether nothing else is there.
fn is_for_us(folder: &Path) -> bool {
    let Some(name) = folder.file_name() else {
        return false;
    };
    let empty = || match std::fs::read_dir(folder) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => !folder.exists(),
    };
    name.eq_ignore_ascii_case(NAME) || folder.join(PROGRAM).is_file() || empty()
}

/// Whether `folder` is `other` or in it, whatever their letters.
fn is_in(folder: &Path, other: &Path) -> bool {
    folder.ancestors().any(|it| same_place(it, other))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_taken_only_when_the_app_can_live_in_it() {
        let root = std::env::temp_dir().join(format!("clawd-folder-{}", std::process::id()));
        for folder in ["full", "empty", "own", "ours", "windows"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("full/letter.txt"), "someone's").unwrap();
        std::fs::write(root.join("ours/clawd-native.exe"), "the app").unwrap();
        let around = |size| Around {
            own: root.join("own"),
            installed: Some(root.join("ours")),
            protected: vec![root.join("windows")],
            size,
        };
        let look = |typed: &str| around(1).look_at(&root.join(typed).to_string_lossy());
        assert_eq!(look("full"), Ok(root.join("full").join(NAME)), "of its own");
        for typed in ["empty", "new/deeper", "ours", "full/clawd native"] {
            let there: PathBuf = root.join(typed).components().collect();
            assert_eq!(look(typed), Ok(there), "{typed}");
        }
        assert_eq!(look("ours/resources/x"), Err(Refusal::Taken));
        assert_eq!(look("OWN/x"), Err(Refusal::Taken));
        assert_eq!(look("windows/x"), Err(Refusal::Protected));
        assert_eq!(look("a|b"), Err(Refusal::Letters));
        for typed in ["", "Apps", r"C:Apps", r"\\server\share\x", r"C:\a\..\b"] {
            assert_eq!(around(1).look_at(typed), Err(Refusal::NotWhole), "{typed}");
        }
        let empty = root.join("empty").to_string_lossy().into_owned();
        assert_eq!(around(u64::MAX / 2).look_at(&empty), Err(Refusal::NoRoom));
        assert_eq!(std::fs::read_dir(&empty).unwrap().count(), 0, "no trace");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
