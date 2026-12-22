//! Reading theme folders. Nothing here touches the real home folder.

use std::fs;
use std::path::{Path, PathBuf};
use theme::{adopt, cached, convert_all, list, open, read};

const IDLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="12" y="10" width="40" height="48" fill="#f00"/></svg>"##;
const THEME: &str = r#"{
    "schemaVersion": 1, "name": "Blob", "version": "1",
    "viewBox": {"x": 0, "y": 0, "width": 64, "height": 64},
    "layout": {"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}},
    "states": {"idle": ["idle.svg"], "working": ["idle.svg"], "thinking": ["idle.svg"], "sleeping": ["idle.svg"]},
    "sleepSequence": {"mode": "direct"}
}"#;

struct Temporary(PathBuf);

impl Temporary {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("clawd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn theme(&self, id: &str, json: &str) -> PathBuf {
        let folder = self.0.join(id);
        fs::create_dir_all(folder.join("assets")).unwrap();
        fs::write(folder.join("theme.json"), json).unwrap();
        fs::write(folder.join("assets/idle.svg"), IDLE).unwrap();
        folder
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn problem(folder: &Path) -> String {
    read(folder).unwrap_err()
}

#[test]
fn lists_folders_with_their_problems() {
    let home = Temporary::new("list");
    home.theme("blob", THEME);
    home.theme("broken", "{");
    home.theme(".hidden", THEME);
    fs::create_dir_all(home.0.join("empty")).unwrap();
    fs::write(home.0.join("file"), "").unwrap();

    let themes = list(&home.0);
    let found: Vec<_> = (themes.iter())
        .map(|theme| (&*theme.id, &*theme.name, theme.problem.is_some()))
        .collect();
    assert_eq!(
        found,
        [
            ("blob", "Blob", false),
            ("broken", "broken", true),
            ("empty", "empty", true)
        ]
    );
    assert!(list(&home.0.join("nowhere")).is_empty());
}

#[test]
fn missing_drawing_is_named() {
    let home = Temporary::new("missing");
    let theme = home.theme("blob", &THEME.replacen("idle.svg", "gone.svg", 1));
    assert!(problem(&theme).contains("gone.svg"), "{}", problem(&theme));
}

fn red_png() -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    let red = image::RgbaImage::from_pixel(64, 64, image::Rgba([255, 0, 0, 255]));
    red.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

#[test]
fn wrong_extension_is_read_by_content() {
    let home = Temporary::new("content");
    let theme = home.theme("blob", &THEME.replace("idle.svg", "idle.gif"));
    fs::write(theme.join("assets/idle.gif"), red_png()).unwrap();
    let out = home.0.join("out");
    assert_eq!(convert_all(&theme, &out), Ok(vec![]));
    assert!(out.join("idle.gif/0.png").is_file());
    fs::write(theme.join("assets/idle.gif"), IDLE).unwrap();
    assert_eq!(convert_all(&theme, &out), Ok(vec![]));
}

#[test]
fn unknown_kinds_of_files_are_named() {
    let home = Temporary::new("kinds");
    let theme = home.theme("blob", &THEME.replacen("idle.svg", "idle.mp4", 1));
    fs::write(theme.join("assets/idle.mp4"), "x").unwrap();
    assert!(problem(&theme).contains("idle.mp4: not an SVG"));

    let theme = home.theme("cut", &THEME.replace("idle.svg", "idle.png"));
    for broken in [&red_png()[..40], &[0xff, 0xfe, 0x00][..], b""] {
        fs::write(theme.join("assets/idle.png"), broken).unwrap();
        let problem = convert_all(&theme, &home.0.join("out")).unwrap_err();
        assert!(problem.starts_with("idle.png: "), "{problem}");
    }
}

#[test]
fn ids_cannot_leave_the_folder() {
    let home = Temporary::new("ids");
    let themes = home.0.join("themes");
    home.theme("secret", THEME);
    fs::create_dir_all(&themes).unwrap();
    for id in ["../secret", "..", ".", "", "/etc", "a/b", ".hidden"] {
        assert!(open(&themes, id).is_err(), "{id}");
    }
}

/// A link in the theme may not bring in a file from elsewhere.
#[cfg(unix)]
#[test]
fn links_bring_in_nothing() {
    let home = Temporary::new("links");
    home.theme("secret", THEME);
    let theme = home.theme("linked", THEME);
    let drawing = theme.join("assets/idle.svg");
    fs::remove_file(&drawing).unwrap();
    std::os::unix::fs::symlink(home.0.join("secret/assets/idle.svg"), &drawing).unwrap();
    assert!(problem(&theme).contains("idle.svg"));
    let theme = home.theme("linked-json", THEME);
    fs::remove_file(theme.join("theme.json")).unwrap();
    std::os::unix::fs::symlink(home.0.join("secret/theme.json"), theme.join("theme.json")).unwrap();
    assert!(read(&theme).is_err());
}

#[cfg(unix)]
#[test]
fn a_pipe_is_not_waited_for() {
    let home = Temporary::new("pipe");
    let theme = home.theme("blob", THEME);
    let pipe = theme.join("theme.json");
    fs::remove_file(&pipe).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    assert!(read(&theme).is_err());
}

#[test]
fn converts_every_drawing_for_its_size_on_screen() {
    let home = Temporary::new("convert");
    let out = home.0.join("out");
    assert_eq!(
        convert_all(&home.theme("blob", THEME), &out),
        Ok(Vec::new())
    );
    let clip = fs::read(out.join("idle.svg/clip.json")).unwrap();
    let clip: serde_json::Value = serde_json::from_slice(&clip).unwrap();
    assert_eq!(clip["view_box"], serde_json::json!([0.0, 0.0, 64.0, 64.0]));
    // The body has 48 units and 0.58 of 240 points, drawn for a 480-point window on a 2x display.
    let image = find_image(&clip["root"]).unwrap();
    let png = fs::read(out.join("idle.svg").join(image)).unwrap();
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert!((556..=568).contains(&height), "{height}");
}

fn find_image(layer: &serde_json::Value) -> Option<String> {
    if let Some(file) = layer["image"]["file"].as_str() {
        return Some(file.to_string());
    }
    let children = layer["children"].as_array()?;
    children.iter().find_map(find_image)
}

#[test]
fn unknown_states_do_not_count() {
    let home = Temporary::new("unknown");
    let json = THEME.replace(r#""states": {"#, r#""states": {"napping": ["nap.gif"], "#);
    assert!(read(&home.theme("blob", &json)).is_ok());
}

#[test]
fn long_problems_are_shortened() {
    let home = Temporary::new("long");
    let files: Vec<String> = (0..150)
        .map(|n| format!("\"{n}{}.svg\"", "x".repeat(900)))
        .collect();
    let json = THEME.replace(
        r#""idle": ["idle.svg"]"#,
        &format!(r#""idle": [{}]"#, files.join(",")),
    );
    let text = problem(&home.theme("blob", &json));
    assert!(text.len() < 2_000, "{}", text.len());
    assert!(text.contains("and 145 more"), "{text}");
}

#[test]
fn converts_the_drawings_of_every_variant() {
    let home = Temporary::new("variants");
    let json = THEME.replace(
        r#""sleepSequence""#,
        r#""variants": {"busy": {"workingTiers": [{"minSessions": 1, "file": "busy.svg"}]}},
        "sleepSequence""#,
    );
    let folder = home.theme("blob", &json);
    fs::write(folder.join("assets/busy.svg"), IDLE).unwrap();
    let out = home.0.join("out");
    assert_eq!(convert_all(&folder, &out), Ok(Vec::new()));
    assert!(out.join("idle.svg/clip.json").is_file());
    assert!(
        out.join("busy.svg/clip.json").is_file(),
        "only the variant uses it"
    );
}

const DARK_IDLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="12" y="10" width="40" height="48" fill="#003"/></svg>"##;

fn dark_theme(home: &Temporary, dir: &str) -> PathBuf {
    let json = THEME.replace(
        r#""sleepSequence""#,
        &format!(r#""appearance": {{"dark": {{"assetsDir": "{dir}"}}}}, "sleepSequence""#),
    );
    home.theme("blob", &json)
}

#[test]
fn dark_needs_a_full_mirror() {
    use theme::dark_assets;
    let home = Temporary::new("dark");
    let plain = home.theme("plain", THEME);
    assert_eq!(dark_assets(&plain), Ok(None), "not declared");

    let folder = dark_theme(&home, "night");
    assert!(dark_assets(&folder).is_err(), "no folder");
    fs::create_dir_all(folder.join("night")).unwrap();
    assert!(
        dark_assets(&folder).unwrap_err().contains("idle.svg"),
        "a file missing"
    );
    fs::write(folder.join("night/idle.svg"), DARK_IDLE).unwrap();
    assert_eq!(dark_assets(&folder), Ok(Some("night".into())));
    // Every file of assets/, drawings or not.
    fs::create_dir_all(folder.join("assets/sub")).unwrap();
    fs::write(folder.join("assets/sub/extra.png"), "x").unwrap();
    assert!(dark_assets(&folder).is_err());
    fs::create_dir_all(folder.join("night/sub")).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/etc/hosts", folder.join("night/sub/extra.png")).unwrap();
        assert!(dark_assets(&folder).is_err(), "a link is not a file");
        fs::remove_file(folder.join("night/sub/extra.png")).unwrap();
    }
    fs::write(folder.join("night/sub/extra.png"), "x").unwrap();
    assert_eq!(dark_assets(&folder), Ok(Some("night".into())));

    for dir in ["assets", "ASSETS", "../night", "a/b", ".night", ""] {
        let home = Temporary::new("dark-name");
        let folder = dark_theme(&home, dir);
        assert!(dark_assets(&folder).is_err(), "{dir:?}");
    }
}

#[test]
fn converts_the_dark_look_from_its_folder() {
    let home = Temporary::new("dark-convert");
    let folder = dark_theme(&home, "night");
    fs::create_dir_all(folder.join("night")).unwrap();
    fs::write(folder.join("night/idle.svg"), DARK_IDLE).unwrap();
    let (light, dark) = (home.0.join("light"), home.0.join("dark"));
    assert_eq!(theme::convert_look(&folder, &light, false), Ok(Vec::new()));
    assert_eq!(theme::convert_look(&folder, &dark, true), Ok(Vec::new()));
    let png = |out: &Path| {
        let dir = out.join("idle.svg");
        let name = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|path| path.extension().is_some_and(|e| e == "png"))
            .unwrap();
        fs::read(name).unwrap()
    };
    assert_ne!(png(&light), png(&dark));
    // A theme without a dark look has nothing to convert for it.
    let plain = home.theme("plain", THEME);
    assert!(theme::convert_look(&plain, &home.0.join("none"), true).is_err());
}

#[test]
fn drawings_converted_before_are_used_as_the_cache() {
    let home = Temporary::new("adopt");
    let (theme, cache) = (home.theme("blob", THEME), home.0.join("cache"));
    let clips = home.0.join("clips");
    // Not whole: nothing is left behind.
    fs::create_dir_all(&clips).unwrap();
    assert!(adopt(&theme, &cache, &clips).is_err());
    assert_eq!(cached(&theme, &cache), None);
    convert_all(&theme, &clips).unwrap();
    let folder = adopt(&theme, &cache, &clips).unwrap();
    assert!(folder.join("idle.svg/clip.json").is_file());
    assert_eq!(cached(&theme, &cache), Some(folder));
    assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
}
