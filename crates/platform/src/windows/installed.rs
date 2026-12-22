//! What Windows knows of the installed program: its entry in *Installed apps*, its shortcuts,
//! whether it starts with Windows, and the copies of it that run.

use super::bundle::{APPROVED, NAME, RUN, SCHEME};
use super::main_loop::ask_copies_to_leave;
use super::process::{all_processes, end, program_path};
use super::{registry, shell};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs};

const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Clawd Native";
/// What a program is asked with to take itself away.
pub const UNINSTALL: &str = "uninstall";
/// What the packages before 0.1.2 had for that.
const OLD_SCRIPTS: [&str; 3] = ["Install.cmd", "Uninstall.cmd", "setup.ps1"];

/// Where all this is kept.
#[derive(Clone, Debug)]
pub struct Places {
    desktop: PathBuf,
    /// The programs of the Start menu.
    menu: PathBuf,
    /// Takes the place of `Software` in the registry.
    software: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Desktop,
    StartMenu,
}

/// The copy that is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub folder: PathBuf,
    pub version: String,
}

fn program_in(folder: &Path) -> PathBuf {
    folder.join("clawd-native.exe")
}

/// Whether both lead to the same place, whatever their letters.
pub fn same_place(one: &Path, other: &Path) -> bool {
    let whole = |path: &Path| {
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        path.to_string_lossy().to_lowercase()
    };
    whole(one) == whole(other)
}

/// The program at the start of a command.
fn program_of(command: &str) -> Option<&Path> {
    let quoted = command
        .strip_prefix('"')
        .and_then(|it| it.split('"').next());
    quoted.map(Path::new)
}

impl Places {
    /// Those of the account.
    pub fn of_account() -> Option<Self> {
        Some(Self {
            desktop: shell::known_folder(&FOLDERID_Desktop)?,
            menu: shell::known_folder(&FOLDERID_Programs)?,
            software: "Software".into(),
        })
    }

    /// Others, for tests: folders in this one, and a key of this name.
    pub fn apart(folder: &Path, name: &str) -> Self {
        Self {
            desktop: folder.join("Desktop"),
            menu: folder.join("Programs"),
            software: format!(r"Software\Clawd Native Tests\{name}"),
        }
    }

    fn key(&self, key: &str) -> String {
        key.replacen("Software", &self.software, 1)
    }

    /// The copy in *Installed apps*, if it is still there.
    pub fn installed(&self) -> Option<Installed> {
        let entry = self.key(ENTRY);
        let folder = PathBuf::from(registry::read_text(&entry, "InstallLocation")?);
        let there = program_in(&folder).is_file();
        there.then(|| Installed {
            folder,
            version: registry::read_text(&entry, "DisplayVersion").unwrap_or_default(),
        })
    }

    /// Writes the entry in *Installed apps*, for this account.
    pub fn add_entry(&self, folder: &Path, version: &str, bytes: u64) -> Result<(), String> {
        let program = program_in(folder);
        let program = program.to_string_lossy();
        let entry = self.key(ENTRY);
        let place = folder.to_string_lossy();
        let texts = [
            ("DisplayName", NAME),
            ("DisplayVersion", version),
            ("DisplayIcon", &program),
            ("Publisher", NAME),
            ("InstallLocation", &place),
            ("URLInfoAbout", "https://github.com/BirdRa1n/clawd-native"),
        ];
        let kilobytes = u32::try_from(bytes / 1024).unwrap_or(u32::MAX);
        let numbers = [
            ("EstimatedSize", kilobytes),
            ("NoModify", 1),
            ("NoRepair", 1),
        ];
        let written = (texts.iter()).all(|(name, text)| registry::write_text(&entry, name, text))
            && (numbers.iter()).all(|(name, n)| registry::write_number(&entry, name, *n))
            && self.write_uninstall(&program);
        written
            .then_some(())
            .ok_or_else(|| "Windows did not take the entry in Installed apps".into())
    }

    fn write_uninstall(&self, program: &str) -> bool {
        let entry = self.key(ENTRY);
        let command = format!("\"{program}\" {UNINSTALL}");
        registry::write_text(&entry, "UninstallString", &command)
            && registry::write_text(
                &entry,
                "QuietUninstallString",
                &format!("{command} --quiet"),
            )
    }

    /// After a new version took the place of the one in `folder`: what *Installed apps* says of
    /// it, if it is that one. A copy that nobody installed stays unknown.
    pub fn updated(&self, folder: &Path, version: &str) {
        let entry = self.key(ENTRY);
        let place = registry::read_text(&entry, "InstallLocation");
        if !place.is_some_and(|place| same_place(Path::new(&place), folder)) {
            return;
        }
        registry::write_text(&entry, "DisplayVersion", version);
        if self.write_uninstall(&program_in(folder).to_string_lossy()) {
            for script in OLD_SCRIPTS {
                let _ = std::fs::remove_file(folder.join(script));
            }
        }
    }

    /// Takes away the entry, the shortcuts, the start with Windows and the addresses, as far as
    /// they lead to the program in `folder`.
    pub fn forget(&self, folder: &Path) {
        let program = program_in(folder);
        for shortcut in [Shortcut::Desktop, Shortcut::StartMenu] {
            if self.has_shortcut(shortcut, folder) {
                let _ = std::fs::remove_file(self.shortcut(shortcut));
            }
        }
        if self.starts_with_windows(folder) {
            registry::delete_value(&self.key(RUN), NAME);
            registry::delete_value(&self.key(APPROVED), NAME);
        }
        let scheme = self.key(SCHEME);
        let opens = registry::read_text(&format!(r"{scheme}\shell\open\command"), "");
        if opens.is_some_and(|it| program_of(&it).is_some_and(|it| same_place(it, &program))) {
            registry::delete_key(&scheme);
        }
        let entry = self.key(ENTRY);
        let place = registry::read_text(&entry, "InstallLocation");
        if place.is_some_and(|place| same_place(Path::new(&place), folder)) {
            registry::delete_key(&entry);
        }
    }

    fn shortcut(&self, which: Shortcut) -> PathBuf {
        let folder = match which {
            Shortcut::Desktop => &self.desktop,
            Shortcut::StartMenu => &self.menu,
        };
        folder.join(format!("{NAME}.lnk"))
    }

    /// Whether there is one that opens the program in `folder`.
    pub fn has_shortcut(&self, which: Shortcut, folder: &Path) -> bool {
        let target = shell::shortcut_target(&self.shortcut(which));
        target.is_some_and(|target| same_place(&target, &program_in(folder)))
    }

    /// In place of one that was there.
    pub fn add_shortcut(&self, which: Shortcut, folder: &Path) -> Result<(), String> {
        let shortcut = self.shortcut(which);
        let parent = shortcut.parent().unwrap_or(&shortcut);
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        shell::write_shortcut(&shortcut, &program_in(folder), NAME)
    }

    /// Only one that opens the program in `folder`.
    pub fn remove_shortcut(&self, which: Shortcut, folder: &Path) {
        if self.has_shortcut(which, folder) {
            let _ = std::fs::remove_file(self.shortcut(which));
        }
    }

    pub fn starts_with_windows(&self, folder: &Path) -> bool {
        let run = registry::read_text(&self.key(RUN), NAME);
        run.is_some_and(|run| {
            program_of(&run).is_some_and(|it| same_place(it, &program_in(folder)))
        })
    }

    pub fn set_starts_with_windows(&self, folder: &Path, on: bool) -> Result<(), String> {
        let run = self.key(RUN);
        if !on {
            if self.starts_with_windows(folder) {
                registry::delete_value(&run, NAME);
            }
            return Ok(());
        }
        let command = format!("\"{}\"", program_in(folder).display());
        if !registry::write_text(&run, NAME, &command) {
            return Err("Windows did not take the start with Windows".into());
        }
        registry::delete_value(&self.key(APPROVED), NAME);
        Ok(())
    }

    /// Everything a test wrote.
    #[doc(hidden)]
    pub fn clean(&self) {
        if self.software != "Software" {
            registry::delete_key(&self.software);
        }
    }
}

/// Ends the copies of the program in `folder`: those that know how close by themselves, and the
/// others are stopped after `patience`. With `everywhere`, copies in other folders are asked too,
/// but never stopped. Whether none of `folder` runs any more. Slow.
pub fn close_copies(folder: &Path, everywhere: bool, patience: Duration) -> bool {
    let program = program_in(folder);
    let running = || -> Vec<u32> {
        let own = std::process::id();
        let all = all_processes().into_iter();
        all.filter(|(pid, _, name)| *pid != own && name.eq_ignore_ascii_case("clawd-native.exe"))
            .filter(|(pid, ..)| program_path(*pid).is_some_and(|it| same_place(&it, &program)))
            .map(|(pid, ..)| pid)
            .collect()
    };
    let ours = running();
    let closing = ask_copies_to_leave(|pid| everywhere || ours.contains(&pid));
    let until = Instant::now() + patience;
    loop {
        let left = running();
        // One that does not know the question is not waited for.
        let knows = |pid: &u32| closing.contains(pid);
        if left.is_empty() || Instant::now() >= until || !left.iter().any(knows) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    running().into_iter().for_each(end);
    running().is_empty()
}

/// How many bytes this account can still write where this path is or will be.
pub fn free_space(path: &Path) -> Option<u64> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let there = path.ancestors().find(|it| it.is_dir())?;
    let there = super::window::wide(&there.to_string_lossy());
    let mut free = 0;
    // SAFETY: the path lives through the call, and only this result is asked for.
    let known = unsafe {
        GetDiskFreeSpaceExW(
            there.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (known != 0).then_some(free)
}
