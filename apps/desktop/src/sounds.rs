//! A sound when the work is done and one when the agent needs the user.

use clawd_core::State;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{fs, io};
use theme::{Theme, find_sound};

/// Between two sounds, in milliseconds.
const QUIET: u64 = 10_000;
const LONGEST_SECONDS: &str = "10";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Complete,
    Confirm,
}

impl Cue {
    /// What to hear when this state appears.
    pub fn of(state: State) -> Option<Self> {
        match state {
            State::Attention => Some(Self::Complete),
            State::Notification => Some(Self::Confirm),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Confirm => "confirm",
        }
    }

    fn own_sound(self) -> &'static [u8] {
        match self {
            Self::Complete => include_bytes!("../../../assets/sounds/complete.wav"),
            Self::Confirm => include_bytes!("../../../assets/sounds/confirm.wav"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Source {
    Theme(PathBuf),
    Own(Cue),
}

pub struct Sounds {
    /// For the app's own ones: the player reads files.
    folder: PathBuf,
    last: Cell<Option<u64>>,
}

impl Sounds {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            last: Cell::default(),
        }
    }

    /// `folder` is that of an outside theme, `volume` from 0 to 1. Does not wait for the sound.
    pub fn play(&self, cue: Cue, theme: &Theme, folder: Option<&Path>, volume: f64, now_ms: u64) {
        let Some(source) = choose(cue, theme, folder).filter(|_| self.is_quiet(now_ms)) else {
            return;
        };
        let own = self.folder.join(format!("{}.wav", cue.name()));
        std::thread::spawn(move || {
            let play = || -> io::Result<()> {
                let file = match source {
                    Source::Theme(file) => file,
                    Source::Own(cue) => {
                        write_if_changed(&own, cue.own_sound())?;
                        own
                    }
                };
                // In its own process: a broken file cannot harm the pet, and its memory goes away.
                Command::new("/usr/bin/afplay")
                    .args(["-t", LONGEST_SECONDS])
                    .args(["-v", &volume.clamp(0.0, 1.0).to_string()])
                    .arg(file)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(drop)
            };
            crate::report(play());
        });
    }

    /// Whether enough time has passed. If so, the time starts again.
    fn is_quiet(&self, now_ms: u64) -> bool {
        let quiet = self.last.get().is_none_or(|last| now_ms >= last + QUIET);
        if quiet {
            self.last.set(Some(now_ms));
        }
        quiet
    }
}

/// The theme's sound, or ours if it has none. `None` if the theme wants silence.
fn choose(cue: Cue, theme: &Theme, folder: Option<&Path>) -> Option<Source> {
    let name = theme.sounds.get(cue.name())?.as_deref()?;
    let found = folder.and_then(|folder| find_sound(folder, name));
    Some(found.map_or(Source::Own(cue), Source::Theme))
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: &str = r#"{
        "schemaVersion": 1, "name": "T", "version": "1",
        "viewBox": {"x": 0, "y": 0, "width": 64, "height": 64},
        "layout": {"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}},
        "states": {"idle": ["i.svg"], "working": ["i.svg"], "thinking": ["i.svg"], "sleeping": ["i.svg"]},
        "sleepSequence": {"mode": "direct"}, "sounds": SOUNDS
    }"#;

    fn theme(sounds: &str) -> Theme {
        theme::parse("t", &THEME.replace("SOUNDS", sounds)).unwrap()
    }

    #[test]
    fn only_two_states_are_heard() {
        let heard = |state: &State| Cue::of(*state).is_some();
        let heard: Vec<_> = State::ALL.into_iter().filter(heard).collect();
        assert_eq!(heard, [State::Notification, State::Attention]);
    }

    #[test]
    fn one_sound_in_ten_seconds() {
        let sounds = Sounds::new(PathBuf::new());
        let played: Vec<_> = [0, 1, 9_999, 10_000, 10_001, 25_000]
            .into_iter()
            .filter(|at| sounds.is_quiet(*at))
            .collect();
        assert_eq!(played, [0, 10_000, 25_000]);
    }

    #[test]
    fn sound_outside_the_theme_is_refused() {
        let root = std::env::temp_dir().join(format!("clawd-sounds-{}", std::process::id()));
        let folder = root.join("theme");
        fs::create_dir_all(folder.join("sounds")).unwrap();
        fs::write(root.join("secret.mp3"), "x").unwrap();
        fs::write(folder.join("sounds/done.mp3"), "x").unwrap();
        std::os::unix::fs::symlink(root.join("secret.mp3"), folder.join("sounds/link.mp3"))
            .unwrap();
        let chosen = |sounds: &str| choose(Cue::Complete, &theme(sounds), Some(&folder));

        let inside = folder.join("sounds/done.mp3").canonicalize().unwrap();
        assert_eq!(
            chosen(r#"{"complete": "done.mp3"}"#),
            Some(Source::Theme(inside))
        );
        for other in [
            "../../secret.mp3",
            "link.mp3",
            "https://example.com/a.mp3",
            "gone.mp3",
        ] {
            let sounds = format!(r#"{{"complete": "{other}"}}"#);
            assert_eq!(chosen(&sounds), Some(Source::Own(Cue::Complete)), "{other}");
        }
        assert_eq!(chosen("{}"), Some(Source::Own(Cue::Complete)));
        assert_eq!(chosen(r#"{"complete": null}"#), None);
        fs::remove_dir_all(&root).unwrap();
    }
}
