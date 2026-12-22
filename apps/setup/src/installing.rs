//! Putting the app in its folder and telling Windows of it.

use platform::native::{Places, Shortcut, close_copies, same_place};
use std::path::{Path, PathBuf};
use std::time::Duration;
use updates::{Swap, WORK, contents, remove_program, wait_for_end};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROGRAM: &str = "clawd-native.exe";
/// How long an open app may take to close by itself.
const TO_LEAVE: Duration = Duration::from_secs(5);
const TO_END: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub folder: PathBuf,
    pub desktop: bool,
    pub with_windows: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Closing,
    Copying,
    Telling,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    /// The app still runs.
    Running,
    Files(String),
}

pub struct Installing<'a> {
    pub places: &'a Places,
    /// `~/.clawd-native`.
    pub own: &'a Path,
    /// The unpacked app.
    pub from: &'a Path,
    pub size: u64,
    /// Whether copies in other folders are asked to close too.
    pub everywhere: bool,
}

impl Installing<'_> {
    /// Gives back what is missing though the app is installed.
    pub fn run(&self, wanted: &Wanted, tell: impl Fn(Step)) -> Result<Vec<String>, Problem> {
        let files = |error: std::io::Error| Problem::Files(error.to_string());
        let (places, folder) = (self.places, &wanted.folder);
        tell(Step::Closing);
        let before = places.installed().map(|it| it.folder);
        let moved = before.filter(|it| !same_place(it, folder));
        for one in [Some(folder), moved.as_ref()].into_iter().flatten() {
            close_copies(one, self.everywhere, TO_LEAVE);
        }
        std::fs::create_dir_all(self.own).map_err(files)?;
        // Held to the end, so that nothing opens the app meanwhile.
        let _lock = wait_for_end(self.own, TO_END).ok_or(Problem::Running)?;

        tell(Step::Copying);
        let items = contents(&self.from.join(PROGRAM)).map_err(files)?;
        std::fs::create_dir_all(folder).map_err(files)?;
        let swap = Swap::start(&items, folder, WORK).map_err(|error| {
            // Only when it is empty, as when it was made for this.
            let _ = std::fs::remove_dir(folder);
            Problem::Files(error)
        })?;
        swap.finish();

        tell(Step::Telling);
        if let Some(old) = &moved {
            places.forget(old);
        }
        let mut done = vec![places.add_entry(folder, VERSION, self.size)];
        // Takes the scripts of older versions away.
        places.updated(folder, VERSION);
        done.push(places.add_shortcut(Shortcut::StartMenu, folder));
        if wanted.desktop {
            done.push(places.add_shortcut(Shortcut::Desktop, folder));
        } else {
            places.remove_shortcut(Shortcut::Desktop, folder);
        }
        // One turned off in the Task Manager stays so.
        if places.starts_with_windows(folder) != wanted.with_windows {
            done.push(places.set_starts_with_windows(folder, wanted.with_windows));
        }
        if let Some(old) = &moved {
            done.push(remove_program(old));
        }
        Ok(done.into_iter().filter_map(Result::err).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Apart(PathBuf, Places);

    impl Drop for Apart {
        fn drop(&mut self) {
            self.1.clean();
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn it_is_installed_again_moved_and_only_its_own_files_go() {
        let name = format!("clawd-installing-{}", std::process::id());
        let root = std::env::temp_dir().join(&name);
        let apart = Apart(root.clone(), Places::apart(&root, &name));
        let places = &apart.1;
        let from = root.join("new");
        std::fs::create_dir_all(from.join("resources/themes")).unwrap();
        std::fs::write(from.join(PROGRAM), "version two").unwrap();
        let own = root.join("own");
        let installing = Installing {
            places,
            own: &own,
            from: &from,
            size: 2048,
            everywhere: false,
        };
        // As a version with scripts left it, with a file of the owner's.
        let first = root.join("first");
        std::fs::create_dir_all(first.join("resources/old")).unwrap();
        for (file, text) in [
            (PROGRAM, "version one"),
            ("setup.ps1", "x"),
            ("mine.txt", "x"),
        ] {
            std::fs::write(first.join(file), text).unwrap();
        }
        let mut wanted = Wanted {
            folder: first.clone(),
            desktop: true,
            with_windows: true,
        };
        let steps = std::cell::RefCell::new(Vec::new());
        let tell = |step| steps.borrow_mut().push(step);
        assert_eq!(installing.run(&wanted, tell), Ok(Vec::new()));
        assert_eq!(steps.take(), [Step::Closing, Step::Copying, Step::Telling]);
        let program = std::fs::read_to_string(first.join(PROGRAM)).unwrap();
        assert_eq!(program, "version two");
        assert!(!first.join("resources/old").exists() && !first.join("setup.ps1").exists());
        assert_eq!(places.installed().unwrap().version, VERSION);
        assert!(places.has_shortcut(Shortcut::Desktop, &first));
        assert!(places.starts_with_windows(&first));

        // To another folder, without the icon.
        let second = root.join("a/second");
        wanted.folder = second.clone();
        wanted.desktop = false;
        assert_eq!(installing.run(&wanted, |_| ()), Ok(Vec::new()));
        assert_eq!(places.installed().unwrap().folder, second);
        assert!(!places.has_shortcut(Shortcut::Desktop, &second));
        assert!(places.has_shortcut(Shortcut::StartMenu, &second));
        assert!(places.starts_with_windows(&second));
        let left: Vec<_> = std::fs::read_dir(&first).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "only the owner's file");
        assert!(second.join("resources/themes").is_dir() && !second.join(WORK).exists());
    }
}
