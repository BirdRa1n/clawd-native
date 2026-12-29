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
    // Pixels per unit: sharp on a Retina display up to a 480-point pet.
    for (kind, scale) in [("effects", 18.0), ("accessories", 32.0)] {
        let folder = Path::new("../../assets").join(kind);
        println!("cargo::rerun-if-changed={}", folder.display());
        for drawing in std::fs::read_dir(folder).unwrap() {
            let drawing = drawing.unwrap().path();
            let Some(name) = drawing.file_name().filter(|_| drawing.is_file()) else {
                continue;
            };
            let to = drawings.join(kind).join(name);
            let lost = theme::convert_drawing(&drawing, &to, scale).unwrap();
            assert!(lost.is_empty(), "{name:?}: {lost:?}");
        }
    }
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        windows::add_resources(Path::new(&out), "clawd-native", "Clawd Native");
    }
}
