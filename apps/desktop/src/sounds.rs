//! A sound when the work is done and one when the agent needs the user.

use crate::themes::Skin;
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

    pub fn name(self) -> &'static str {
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
    /// The theme's, or one the owner picked.
    File(PathBuf),
    Own(Cue),
}

pub struct Sounds {
    /// For the app's own ones: the player reads files.
    folder: PathBuf,
    /// The ones the owner picked, in a folder per theme.
    picked: PathBuf,
    last: Cell<Option<u64>>,
}

impl Sounds {
    /// `own` is `~/.clawd-native`.
    pub fn new(own: &Path) -> Self {
        Self {
            folder: own.join("sounds"),
            picked: own.join("sound-overrides"),
            last: Cell::default(),
        }
    }

    /// As `play_now`, unless another sound played a moment ago.
    pub fn play(&self, cue: Cue, skin: &Skin, picked: Option<&str>, volume: f64, now_ms: u64) {
        if self.source(cue, skin, picked).is_some() && self.is_quiet(now_ms) {
            self.play_now(cue, skin, picked, volume);
        }
    }

    /// `picked` is the owner's file for this theme and sound, `volume` from 0 to 1. Does not
    /// wait for the sound.
    pub fn play_now(&self, cue: Cue, skin: &Skin, picked: Option<&str>, volume: f64) {
        let Some(source) = self.source(cue, skin, picked) else {
            return;
        };
        let own = self.folder.join(format!("{}.wav", cue.name()));
        std::thread::spawn(move || {
            let play = || -> io::Result<()> {
                let file = match source {
                    Source::File(file) => file,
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

    fn source(&self, cue: Cue, skin: &Skin, picked: Option<&str>) -> Option<Source> {
        let own = choose(cue, &skin.theme, skin.folder.as_deref())?;
        let picked = picked.map(|file| self.picked_folder(&skin.theme.id).join(file));
        Some(
            picked
                .filter(|file| file.is_file())
                .map_or(own, Source::File),
        )
    }

    /// Where the owner's sounds for a theme are.
    pub fn picked_folder(&self, theme: &str) -> PathBuf {
        self.picked.join(theme)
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
    Some(found.map_or(Source::Own(cue), Source::File))
}

/// The kinds of sound that can be picked. The original also takes `.ogg`, which the player of
/// macOS does not read.
pub const KINDS: [&str; 5] = ["mp3", "wav", "m4a", "aac", "flac"];
const MAX_SOUND_BYTES: u64 = 20 * 1024 * 1024;

/// Copies a sound to the theme's folder of picked ones, in place of the one before it, and
/// gives the name it has there. The error is for people.
pub fn keep_picked(from: &Path, folder: &Path, cue: Cue) -> Result<String, String> {
    let kind = from.extension().and_then(|kind| kind.to_str());
    let kind = kind.unwrap_or_default().to_lowercase();
    if !KINDS.contains(&kind.as_str()) {
        return Err(format!("not one of {}", KINDS.join(", ")));
    }
    let copy = || -> io::Result<String> {
        let found = fs::metadata(from)?;
        if !found.is_file() || found.len() > MAX_SOUND_BYTES {
            return Err(io::Error::other("larger than 20 MB, or not a file"));
        }
        fs::create_dir_all(folder)?;
        let name = format!("{}.{kind}", cue.name());
        // First beside it: the sound picked may be this same file.
        let copy = folder.join(format!(".{name}.new"));
        fs::copy(from, &copy)?;
        fs::rename(copy, folder.join(&name))?;
        for other in KINDS.iter().filter(|other| **other != kind) {
            // Our own copy of the one before.
            let _ = fs::remove_file(folder.join(format!("{}.{other}", cue.name())));
        }
        Ok(name)
    };
    copy().map_err(|error| error.to_string())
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
        let sounds = Sounds::new(Path::new(""));
        let played: Vec<_> = [0, 1, 9_999, 10_000, 10_001, 25_000]
            .into_iter()
            .filter(|at| sounds.is_quiet(*at))
            .collect();
        assert_eq!(played, [0, 10_000, 25_000]);
    }

    #[test]
    fn the_picked_sound_wins_while_its_file_is_there() {
        let root = std::env::temp_dir().join(format!("clawd-picked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let sounds = Sounds::new(&root);
        let skin = |sounds: &str| Skin {
            theme: theme(sounds),
            clips: PathBuf::new(),
            folder: None,
        };
        let folder = sounds.picked_folder("t");
        let pick = |name: &str| {
            fs::write(root.join(name), name).unwrap();
            keep_picked(&root.join(name), &folder, Cue::Complete)
        };
        assert_eq!(pick("Ding.MP3").unwrap(), "complete.mp3");
        assert_eq!(pick("Boo.wav").unwrap(), "complete.wav");
        assert!(pick("song.ogg").is_err());
        assert!(keep_picked(&root, &folder, Cue::Complete).is_err());
        let left: Vec<_> = fs::read_dir(&folder).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "{left:?}");

        let source = |json: &str, file| sounds.source(Cue::Complete, &skin(json), file);
        let file = Source::File(folder.join("complete.wav"));
        let found = [
            source("{}", Some("complete.wav")),
            source("{}", Some("complete.mp3")),
            source("{}", None),
            // The theme wants silence there: the original offers no sound to change.
            source(r#"{"complete": null}"#, Some("complete.wav")),
        ];
        fs::remove_dir_all(&root).unwrap();
        let own = Some(Source::Own(Cue::Complete));
        assert_eq!(found, [Some(file), own.clone(), own, None]);
    }

    #[test]
    fn sound_outside_the_theme_is_refused() {
        let root = std::env::temp_dir().join(format!("clawd-sounds-{}", std::process::id()));
        let folder = root.join("theme");
        fs::create_dir_all(folder.join("sounds")).unwrap();
        fs::write(root.join("secret.mp3"), "x").unwrap();
        fs::write(folder.join("sounds/done.mp3"), "x").unwrap();
        // Windows lets few accounts make links: there it is one more that is gone.
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("secret.mp3"), folder.join("sounds/link.mp3"))
            .unwrap();
        let chosen = |sounds: &str| choose(Cue::Complete, &theme(sounds), Some(&folder));

        let inside = folder.join("sounds/done.mp3").canonicalize().unwrap();
        assert_eq!(
            chosen(r#"{"complete": "done.mp3"}"#),
            Some(Source::File(inside))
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
