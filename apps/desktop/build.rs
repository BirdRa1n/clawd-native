//! Converts the test character once per build.

use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    let folder = Path::new("../../assets/test-pet");
    println!("cargo::rerun-if-changed={}", folder.display());
    for source in std::fs::read_dir(folder).unwrap() {
        let source = source.unwrap().path();
        let name = source.file_stem().unwrap().to_str().unwrap();
        if name == "menu-bar" {
            continue;
        }
        // 2 points per unit on a 2x display.
        let output = svg2anim::convert(
            &std::fs::read_to_string(&source).unwrap(),
            4.0,
            None,
            &svg2anim::Limits::default(),
        )
        .unwrap();
        assert!(output.warnings.is_empty(), "{name}: {:?}", output.warnings);
        let dir = Path::new(&out).join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, png) in &output.images {
            std::fs::write(dir.join(file), png).unwrap();
        }
        std::fs::write(
            dir.join("clip.json"),
            serde_json::to_vec(&output.clip).unwrap(),
        )
        .unwrap();
    }
}
