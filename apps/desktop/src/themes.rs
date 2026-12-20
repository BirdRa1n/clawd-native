//! Where themes come from: the app itself and `~/.clawd-native/themes/`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use theme::{Listed, Theme, cached, dark_assets, parse, prepare, read_variant};

pub const DEFAULT: &str = "pebble";
pub const CONVERSION_LIMIT: Duration = Duration::from_secs(30);
const BUILT_IN: [(&str, &str); 2] = [
    (
        DEFAULT,
        include_str!("../../../assets/themes/pebble/theme.json"),
    ),
    (
        "pebble-dots",
        include_str!("../../../assets/themes/pebble-dots/theme.json"),
    ),
];

/// A theme that can be shown.
#[derive(Clone, Debug)]
pub struct Skin {
    pub theme: Theme,
    /// One folder per drawing.
    pub clips: PathBuf,
    /// Where an outside theme comes from.
    pub folder: Option<PathBuf>,
}

impl Skin {
    /// `None` if the app has no such theme.
    pub fn built_in(id: &str) -> Option<Self> {
        let (_, json) = BUILT_IN.iter().find(|(own, _)| *own == id)?;
        Some(Self {
            theme: parse(id, json).expect("checked by a test"),
            clips: Path::new(env!("OUT_DIR")).join(id),
            folder: None,
        })
    }

    pub fn fallback() -> Self {
        Self::built_in(DEFAULT).expect("it is in the list")
    }
}

/// How to show a theme: which of its variants, and whether its dark drawings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub variant: Option<String>,
    pub dark: bool,
}

#[derive(Clone, Debug)]
pub struct Themes {
    pub folder: PathBuf,
    cache: PathBuf,
    /// The dark drawings, converted apart.
    dark_cache: PathBuf,
}

impl Themes {
    /// `own` is `~/.clawd-native`.
    pub fn new(own: &Path) -> Self {
        Self {
            folder: own.join("themes"),
            cache: own.join("theme-cache"),
            dark_cache: own.join("theme-cache-dark"),
        }
    }

    /// The built-in ones first.
    pub fn list(&self) -> Vec<Listed> {
        let built_in = BUILT_IN.iter().map(|(id, _)| Listed {
            id: (*id).to_string(),
            name: Skin::built_in(id).map_or_else(String::new, |skin| skin.theme.name),
            problem: None,
        });
        let is_outside = |theme: &Listed| BUILT_IN.iter().all(|(id, _)| *id != theme.id);
        let outside = theme::list(&self.folder).into_iter().filter(is_outside);
        built_in.chain(outside).collect()
    }

    /// An outside theme as `look` asks, and whether its dark drawings are used: a theme without
    /// a usable dark look shows its light drawings.
    pub fn open(&self, id: &str, look: &Look) -> Result<(Theme, PathBuf, bool), String> {
        let (_, folder) = theme::open(&self.folder, id)?;
        let theme = read_variant(&folder, look.variant.as_deref())?;
        let dark = look.dark && dark_assets(&folder).is_ok_and(|dir| dir.is_some());
        Ok((theme, folder, dark))
    }

    /// Whether the theme has dark drawings to choose.
    pub fn has_dark(&self, skin: &Skin) -> bool {
        (skin.folder.as_ref()).is_some_and(|folder| dark_assets(folder).is_ok_and(|d| d.is_some()))
    }

    fn cache(&self, dark: bool) -> &Path {
        if dark { &self.dark_cache } else { &self.cache }
    }

    /// A theme that needs no conversion.
    pub fn ready(&self, id: &str, look: &Look) -> Option<Skin> {
        Skin::built_in(id).or_else(|| {
            let (theme, folder, dark) = self.open(id, look).ok()?;
            let clips = cached(&folder, self.cache(dark))?;
            Some(Skin {
                theme,
                clips,
                folder: Some(folder),
            })
        })
    }

    /// Converts the theme if needed, which can take up to 30 seconds. The error is for people.
    pub fn prepare(&self, id: &str, look: &Look) -> Result<Skin, String> {
        if let Some(skin) = self.ready(id, look) {
            return Ok(skin);
        }
        let (theme, folder, dark) = self.open(id, look)?;
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        let clips = prepare(&folder, self.cache(dark), CONVERSION_LIMIT, |theme, out| {
            let mut command = Command::new(program);
            command.arg("convert-theme").arg(theme).arg(out);
            if dark {
                command.arg("--dark");
            }
            command
        })?;
        Ok(Skin {
            theme,
            clips,
            folder: Some(folder),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clawd_core::{Rules, Shown, State};

    #[test]
    fn every_state_has_a_drawing() {
        for (id, _) in BUILT_IN {
            let skin = Skin::built_in(id).unwrap();
            let mut files = std::collections::BTreeSet::new();
            for state in State::ALL {
                for tier in 1..=3 {
                    for file in skin.theme.files_for(Shown {
                        tier,
                        ..state.into()
                    }) {
                        assert!(skin.clips.join(file).join("clip.json").is_file(), "{file}");
                        files.insert(file.clone());
                    }
                }
            }
            assert_eq!(files.len(), if id == DEFAULT { 17 } else { 4 }, "{files:?}");
            for file in skin.theme.files() {
                assert!(skin.clips.join(file).join("clip.json").is_file(), "{file}");
            }
        }
    }

    /// Nothing changes for who already has the pet.
    #[test]
    fn pebble_passes_the_checks() {
        let pebble = Skin::fallback().theme;
        let sorted = |mut tiers: Vec<usize>| {
            tiers.sort_unstable();
            tiers
        };
        let mut rules = pebble.rules();
        rules.working_tiers = sorted(rules.working_tiers);
        rules.juggling_tiers = sorted(rules.juggling_tiers);
        assert_eq!(rules.auto_return.remove(&State::Dizzy), Some(4_000));
        assert_eq!(format!("{rules:?}"), format!("{:?}", Rules::default()));
        // Two points per unit, with the feet at the bottom of the window.
        let canvas = pebble.canvas_rect(State::Idle, "idle.svg", theme::WINDOW);
        assert_eq!(canvas.map(f64::round), [56.0, 112.0, 128.0, 128.0]);
        let body = pebble.hit_rect(State::Idle, "idle.svg", theme::WINDOW);
        assert_eq!(body.map(f64::round), [80.0, 132.0, 80.0, 96.0]);
    }

    #[test]
    fn opens_the_variant_and_the_dark_look_asked() {
        let own = std::env::temp_dir().join(format!("clawd-themes-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&own);
        let blob = own.join("themes/blob");
        std::fs::create_dir_all(blob.join("assets")).unwrap();
        let json = include_str!("../../../assets/themes/pebble-dots/theme.json");
        let mut raw: serde_json::Value = serde_json::from_str(json).unwrap();
        raw["variants"] = serde_json::json!({"slow": {"timings": {"yawnDuration": 9000}}});
        std::fs::write(blob.join("theme.json"), raw.to_string()).unwrap();
        let assets =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/themes/pebble-dots/assets");
        for entry in std::fs::read_dir(assets).unwrap().flatten() {
            std::fs::copy(entry.path(), blob.join("assets").join(entry.file_name())).unwrap();
        }
        let themes = Themes::new(&own);
        let slow = Look {
            variant: Some("slow".into()),
            dark: true,
        };
        let (theme, _, dark) = themes.open("blob", &slow).unwrap();
        let plain = themes.open("blob", &Look::default()).unwrap().0;
        let found = (theme.variant.clone(), theme.timings.yawn_duration, dark);
        std::fs::remove_dir_all(&own).unwrap();
        // No dark look declared: its light drawings.
        assert_eq!(found, ("slow".into(), 9000.0, false));
        assert_eq!(plain.variant, "default");
        assert_ne!(plain.timings.yawn_duration, 9000.0);
    }

    #[test]
    fn missing_theme_falls_back_to_pebble() {
        let nowhere = Themes::new(Path::new("/nonexistent/clawd"));
        let look = Look::default();
        assert!(nowhere.ready("gone", &look).is_none());
        assert!(nowhere.prepare("gone", &look).is_err());
        assert!(nowhere.ready("../pebble", &look).is_none());
        assert_eq!(Skin::fallback().theme.name, "Pebble");
        let names: Vec<_> = nowhere.list().into_iter().map(|theme| theme.name).collect();
        assert_eq!(names, ["Pebble", "Pebble Dots"]);
    }
}
