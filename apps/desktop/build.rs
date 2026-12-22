//! Converts the built-in themes once per build, and on Windows gives the program its icon,
//! its version and its manifest.

#[cfg(windows)]
#[path = "build_windows.rs"]
mod windows;

use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let themes = Path::new("../../assets/themes");
    println!("cargo::rerun-if-changed={}", themes.display());
    // Only the themes: the folder is copied whole into the packages.
    let drawings = Path::new(&out).join("themes");
    let _ = std::fs::remove_dir_all(&drawings);
    for theme in std::fs::read_dir(themes).unwrap() {
        let theme = theme.unwrap().path();
        let Some(id) = theme.file_name().filter(|_| theme.is_dir()) else {
            continue;
        };
        let lost = theme::convert_all(&theme, &drawings.join(id)).unwrap();
        assert!(lost.is_empty(), "{id:?}: {lost:?}");
    }
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        windows::add_resources(Path::new(&out), "clawd-native", "Clawd Native");
    }
}
