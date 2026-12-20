//! Importing a theme from a zip. The cases come from `tools/record-import.cjs`.

use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use theme::import_zip;

fn base64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let digits: Vec<u8> = text.bytes().filter(|c| *c != b'=').map(value).collect();
    let mut out = Vec::new();
    for chunk in digits.chunks(4) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, d)| n | u32::from(*d) << (18 - 6 * i));
        out.extend(&n.to_be_bytes()[1..chunk.len()]);
    }
    out
}

struct Temporary(PathBuf);

impl Temporary {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("clawd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn left(themes: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(themes)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn imports_and_refuses_as_the_original() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/import_cases.json");
    let cases: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    for (n, case) in cases.as_array().unwrap().iter().enumerate() {
        let name = case["name"].as_str().unwrap();
        let home = Temporary::new(&format!("import-{n}"));
        let zip = home.0.join("package.zip");
        fs::write(&zip, base64(case["zip"].as_str().unwrap())).unwrap();
        let themes = home.0.join("themes");
        let result = import_zip(&zip, &themes);
        match case["imported"].as_str() {
            Some(id) => assert_eq!(result.map(|i| i.id).as_deref(), Ok(id), "{name}"),
            None => assert!(result.is_err(), "{name}: {result:?}"),
        }
        let expected: Vec<String> = (case["left"].as_array().unwrap().iter())
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        assert_eq!(left(&themes), expected, "{name}");
    }
}

#[test]
fn an_imported_theme_has_only_its_files() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/import_cases.json");
    let cases: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let case = (cases.as_array().unwrap().iter())
        .find(|case| case["name"] == "other files outside the folder")
        .unwrap();
    let home = Temporary::new("import-files");
    let zip = home.0.join("package.zip");
    fs::write(&zip, base64(case["zip"].as_str().unwrap())).unwrap();
    let themes = home.0.join("themes");
    let imported = import_zip(&zip, &themes).unwrap();
    assert_eq!(
        (imported.id.as_str(), imported.name.as_str()),
        ("blob", "Blob")
    );
    let blob = themes.join("blob");
    assert!(blob.join("theme.json").is_file() && blob.join("assets/idle.svg").is_file());
    assert!(!blob.join("readme.txt").exists() && !themes.join("readme.txt").exists());
    // The same again: it is there already.
    assert!(import_zip(&zip, &themes).unwrap_err().contains("already"));
    assert_eq!(left(&themes), ["blob"]);
}

#[test]
fn our_own_themes_are_reserved_too() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/import_cases.json");
    let cases: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let case = (cases.as_array().unwrap().iter())
        .find(|case| case["name"] == "at the root")
        .unwrap();
    let home = Temporary::new("import-reserved");
    let themes = home.0.join("themes");
    for id in ["pebble", "Pebble-Dots"] {
        let zip = home.0.join(format!("{id}.zip"));
        fs::write(&zip, base64(case["zip"].as_str().unwrap())).unwrap();
        assert!(
            import_zip(&zip, &themes).unwrap_err().contains("reserved"),
            "{id}"
        );
    }
    assert_eq!(left(&themes), Vec::<String>::new());
}
