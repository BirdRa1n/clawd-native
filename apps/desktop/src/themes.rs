//! Where themes come from: the app itself and `~/.clawd-native/themes/`.

use clawd_core::State;
use extras::catalog;
use platform::Portrait;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use theme::{
    Listed, Theme, cached, dark_assets, parse, parse_look, prepare, prepare_more, read_look,
};

pub const DEFAULT: &str = "pebble";
/// The pet of who has not chosen one. The packages bring it ([`bundled`]); its art is not in the
/// repository, so a build without it downloads it, and [`DEFAULT`] shows until then.
pub const PREFERRED: &str = "clawd-alive";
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

/// The converted drawings of the built-in themes: in the app bundle, or where they were built.
pub fn drawings_folder() -> &'static Path {
    static FOLDER: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| {
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(folder) = platform::native::bundle_resources() {
            return folder.join("themes");
        }
        Path::new(env!("OUT_DIR")).join("themes")
    });
    &FOLDER
}

/// The folder of a drawing that is of no theme, from `assets/effects`.
#[cfg(any(windows, target_os = "macos"))]
pub fn effect(name: &str) -> PathBuf {
    drawings_folder().join("effects").join(name)
}

/// The folder of what the pet can wear, from `assets/accessories`.
pub fn accessory(accessory: theme::Accessory) -> PathBuf {
    let name = format!("{}.svg", accessory.id());
    drawings_folder().join("accessories").join(name)
}

/// What the packages bring of [`PREFERRED`], put there by `clawd-native bundle-pet`: its archive
/// as its catalogue publishes it, and a folder with its drawings converted and its `theme.json`.
pub fn bundled() -> Option<PathBuf> {
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(folder) = platform::native::bundle_resources() {
        return Some(folder.join("bundled")).filter(|folder| folder.is_dir());
    }
    None
}

/// [`PREFERRED`] in the catalogue that comes with the app, which has the hash of its archive.
pub fn preferred_entry() -> Option<Value> {
    let list = catalog::snapshot()?;
    let mut themes = list["themes"].as_array()?.iter();
    themes.find(|entry| entry["id"] == PREFERRED).cloned()
}

fn archive_of(bundled: &Path) -> PathBuf {
    bundled.join(format!("{PREFERRED}.zip"))
}

/// Fills a package's `bundled` folder from the archive.
pub fn bundle(archive: &Path, out: &Path, now_iso: &str) -> Result<(), String> {
    let failed = |error: std::io::Error| error.to_string();
    let entry = preferred_entry().ok_or("the catalogue has no such theme")?;
    let clips = out.join(PREFERRED);
    std::fs::create_dir_all(&clips).map_err(failed)?;
    let work = out.join("work");
    catalog::install(archive, &entry, &work, now_iso)?;
    let theme = work.join(PREFERRED);
    for lost in theme::convert_all(&theme, &clips)? {
        eprintln!("{lost}");
    }
    // The licence goes with the art.
    for file in ["theme.json", "LICENSE", "README.md"] {
        std::fs::copy(theme.join(file), clips.join(file)).map_err(|e| format!("{file}: {e}"))?;
    }
    std::fs::remove_dir_all(&work).map_err(failed)?;
    std::fs::copy(archive, archive_of(out)).map_err(failed)?;
    Ok(())
}

fn built_in_json(id: &str) -> Option<&'static str> {
    let (_, json) = BUILT_IN.iter().find(|(own, _)| *own == id)?;
    Some(json)
}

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
        let json = built_in_json(id)?;
        Some(Self {
            theme: parse(id, json).expect("checked by a test"),
            clips: drawings_folder().join(id),
            folder: None,
        })
    }

    /// The theme's drawings that were not converted.
    fn missing(&self) -> Vec<String> {
        let files = self.theme.files().into_iter();
        files
            .filter(|file| !self.clips.join(file).join("clip.json").is_file())
            .map(String::from)
            .collect()
    }

    pub fn fallback() -> Self {
        Self::built_in(DEFAULT).expect("it is in the list")
    }

    /// [`PREFERRED`] straight from the package, for a screen without the owner's themes.
    #[cfg(any(windows, test))]
    pub fn of_package() -> Self {
        bundled()
            .and_then(|folder| Self::in_bundle(&folder))
            .unwrap_or_else(Self::fallback)
    }

    #[cfg(any(windows, test))]
    fn in_bundle(bundled: &Path) -> Option<Self> {
        let clips = bundled.join(PREFERRED);
        let json = std::fs::read_to_string(clips.join("theme.json")).ok()?;
        Some(Self {
            theme: parse(PREFERRED, &json).ok()?,
            clips,
            folder: None,
        })
    }

    /// The drawing of this state, for a screen to show.
    pub fn portrait(&self, state: State) -> Option<Portrait> {
        let file = self.theme.files_for(state.into()).first()?;
        let side = theme::WINDOW;
        Some(Portrait {
            dir: self.clips.join(file),
            canvas: self.theme.canvas_rect(state, file, side),
            // Standing, whatever it holds.
            body: self.theme.standing(side).1,
        })
    }
}

/// How to show a theme: which of its variants, whether its dark drawings, and the owner's
/// changes to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub variant: Option<String>,
    pub dark: bool,
    pub overrides: Option<Value>,
    /// The drawing to rest in, when it is not the theme's own.
    pub resting: Option<String>,
}

impl Look {
    fn without_changes(&self) -> Self {
        Self {
            overrides: None,
            ..self.clone()
        }
    }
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

    /// Puts [`PREFERRED`] among the owner's themes from the package, ready to show and without the
    /// network. One that is already there stays.
    pub fn install_bundled(&self, bundled: &Path, now_iso: &str) -> Result<(), String> {
        let theme = self.folder.join(PREFERRED);
        if theme.exists() {
            return Ok(());
        }
        let entry = preferred_entry().ok_or("the catalogue has no such theme")?;
        catalog::install(&archive_of(bundled), &entry, &self.folder, now_iso)?;
        theme::adopt(&theme, &self.cache, &bundled.join(PREFERRED)).map(drop)
    }

    /// The theme to open with: the one chosen, or else the preferred one when it is here.
    pub fn first(&self, chosen: Option<&str>) -> Option<String> {
        let here = || theme::open(&self.folder, PREFERRED).is_ok();
        (chosen.map(str::to_owned)).or_else(|| here().then(|| PREFERRED.to_owned()))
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
        let mut theme = read_look(&folder, look.variant.as_deref(), look.overrides.as_ref())?;
        theme.rest_on(look.resting.as_deref());
        let dark = look.dark && dark_assets(&folder).is_ok_and(|dir| dir.is_some());
        Ok((theme, folder, dark))
    }

    /// The theme's own description, without the owner's changes.
    pub fn unchanged(&self, id: &str, look: &Look) -> Option<Theme> {
        let own = Skin::built_in(id).map(|skin| skin.theme);
        own.or_else(|| Some(self.open(id, &look.without_changes()).ok()?.0))
    }

    /// The drawings the owner can pick for this theme.
    pub fn drawings(&self, id: &str) -> Vec<String> {
        match Skin::built_in(id) {
            Some(skin) => skin.theme.files().into_iter().map(String::from).collect(),
            None => theme::drawings(&self.folder.join(id)),
        }
    }

    /// Whether the theme has dark drawings to choose.
    pub fn has_dark(&self, skin: &Skin) -> bool {
        (skin.folder.as_ref()).is_some_and(|folder| dark_assets(folder).is_ok_and(|d| d.is_some()))
    }

    fn cache(&self, dark: bool) -> &Path {
        if dark { &self.dark_cache } else { &self.cache }
    }

    /// A theme that needs no conversion. Changes that cannot be used, such as to a drawing
    /// that is gone, are left out.
    pub fn ready(&self, id: &str, look: &Look) -> Option<Skin> {
        match self.as_asked(id, look) {
            Ok(skin) => skin.missing().is_empty().then_some(skin),
            Err(_) if look.overrides.is_some() => self.ready(id, &look.without_changes()),
            Err(_) => None,
        }
    }

    /// Exactly as `look` asks. The folder with the clips may be missing, or some of them.
    fn as_asked(&self, id: &str, look: &Look) -> Result<Skin, String> {
        if let Some(mut skin) = Skin::built_in(id) {
            skin.theme.rest_on(look.resting.as_deref());
            let Some(overrides) = &look.overrides else {
                return Ok(skin);
            };
            let json = built_in_json(id).unwrap_or_default();
            let theme = parse_look(id, json, None, Some(overrides));
            let mut theme = theme.map_err(|e| e.join("\n"))?;
            theme.rest_on(look.resting.as_deref());
            let skin = Skin { theme, ..skin };
            return match skin.missing().first() {
                Some(file) => Err(format!("{file}: the theme has no such drawing")),
                None => Ok(skin),
            };
        }
        let (theme, folder, dark) = self.open(id, look)?;
        Ok(Skin {
            theme,
            clips: cached(&folder, self.cache(dark)).unwrap_or_default(),
            folder: Some(folder),
        })
    }

    /// Converts the theme if needed, which can take up to 30 seconds. The error is for people.
    pub fn prepare(&self, id: &str, look: &Look) -> Result<Skin, String> {
        match self.prepare_as_asked(id, look) {
            Err(problem) if look.overrides.is_some() => {
                eprintln!("the changes to theme {id} are left out: {problem}");
                self.prepare_as_asked(id, &look.without_changes())
            }
            result => result,
        }
    }

    /// As `prepare`, but changes that cannot be used are an error.
    pub fn prepare_as_asked(&self, id: &str, look: &Look) -> Result<Skin, String> {
        let mut skin = self.as_asked(id, look)?;
        let Some(folder) = skin.folder.clone().filter(|_| !skin.missing().is_empty()) else {
            return Ok(skin);
        };
        let dark = self.open(id, look)?.2;
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        let convert = |theme: &Path, out: &Path, only: &[String]| {
            let mut command = Command::new(&program);
            agents::without_window(&mut command);
            command.arg("convert-theme").arg(theme).arg(out);
            if dark {
                command.arg("--dark");
            }
            for file in only {
                command.arg("--only").arg(file);
            }
            command
        };
        skin.clips = prepare(&folder, self.cache(dark), CONVERSION_LIMIT, |theme, out| {
            convert(theme, out, &[])
        })?;
        // Drawings the owner picked that the theme itself does not use.
        let more = skin.missing();
        if !more.is_empty() {
            prepare_more(&skin.clips, &more, CONVERSION_LIMIT, |out| {
                convert(&folder, out, &more)
            })?;
        }
        Ok(skin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clawd_core::{Rules, Shown};

    #[test]
    fn every_accessory_has_its_drawing() {
        for one in theme::Accessory::ALL {
            let clip = std::fs::read(accessory(one).join("clip.json")).unwrap();
            let clip: anim::Clip = serde_json::from_slice(&clip).unwrap();
            assert_eq!(clip.duration_ms > 0.0, !one.is_hat(), "{one:?}");
        }
    }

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
            overrides: None,
            resting: None,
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
    fn changes_to_a_built_in_theme() {
        let themes = Themes::new(Path::new("/nonexistent/clawd"));
        let look = |file: &str| Look {
            overrides: Some(serde_json::json!({"states": {"error": {"file": file}}})),
            ..Look::default()
        };
        let shown = |look: &Look| {
            let theme = themes.ready(DEFAULT, look).unwrap().theme;
            theme.files_for(State::Error.into())[0].clone()
        };
        let own = shown(&Look::default());
        let drawings = themes.drawings(DEFAULT);
        let other = drawings.iter().find(|file| **file != own).unwrap();
        assert_eq!(shown(&look(other)), *other);
        // One the theme does not have is left out, and refused when it is asked for.
        assert_eq!(shown(&look("gone.svg")), own);
        assert!(themes.prepare_as_asked(DEFAULT, &look("gone.svg")).is_err());
        let unchanged = themes.unchanged(DEFAULT, &look(other)).unwrap();
        assert_eq!(unchanged.files_for(State::Error.into())[0], own);
    }

    #[test]
    fn the_preferred_pet_opens_only_when_it_is_here_and_none_was_chosen() {
        let own = std::env::temp_dir().join(format!("clawd-themes-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&own);
        let themes = Themes::new(&own);
        let before = themes.first(None);
        let folder = own.join("themes").join(PREFERRED);
        std::fs::create_dir_all(folder.join("assets")).unwrap();
        let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/themes/pebble-dots");
        std::fs::copy(built.join("theme.json"), folder.join("theme.json")).unwrap();
        for entry in std::fs::read_dir(built.join("assets")).unwrap().flatten() {
            std::fs::copy(entry.path(), folder.join("assets").join(entry.file_name())).unwrap();
        }
        let after = (themes.first(None), themes.first(Some(DEFAULT)));
        std::fs::remove_dir_all(&own).unwrap();
        assert_eq!(before, None);
        assert_eq!(after, (Some(PREFERRED.into()), Some(DEFAULT.into())));
    }

    #[test]
    fn a_portrait_stands_where_the_pet_does() {
        let skin = Skin::fallback();
        for state in [State::Idle, State::Working, State::Notification] {
            let portrait = skin.portrait(state).unwrap();
            assert!(portrait.dir.join("clip.json").is_file());
            assert_eq!(portrait.body.map(f64::round), [80.0, 132.0, 80.0, 96.0]);
            assert!(portrait.canvas[2] > 0.0 && portrait.canvas[3] > 0.0);
        }
    }

    #[test]
    fn a_package_without_the_preferred_pet_shows_the_built_in_one() {
        assert_eq!(Skin::of_package().theme.id, DEFAULT);
        assert!(Skin::in_bundle(Path::new("/nonexistent/clawd")).is_none());
        // The hash the packages are checked against is in the catalogue that comes with the app.
        assert!(preferred_entry().unwrap()["archive"]["sha256"].is_string());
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
