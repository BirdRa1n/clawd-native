//! Converts the test character once per build.

use std::path::Path;

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    for name in ["idle", "sleep"] {
        let source = format!("../../assets/test-pet/{name}.svg");
        println!("cargo::rerun-if-changed={source}");
        // 2 points per unit on a 2x display.
        let output = svg2anim::convert(&std::fs::read_to_string(&source).unwrap(), 4.0).unwrap();
        assert!(output.warnings.is_empty(), "{:?}", output.warnings);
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
