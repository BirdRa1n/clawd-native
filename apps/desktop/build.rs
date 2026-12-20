//! Converts the built-in themes once per build.

use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let themes = Path::new("../../assets/themes");
    println!("cargo::rerun-if-changed={}", themes.display());
    for theme in std::fs::read_dir(themes).unwrap() {
        let theme = theme.unwrap().path();
        let Some(id) = theme.file_name().filter(|_| theme.is_dir()) else {
            continue;
        };
        let lost = theme::convert_all(&theme, &Path::new(&out).join(id)).unwrap();
        assert!(lost.is_empty(), "{id:?}: {lost:?}");
    }
}
