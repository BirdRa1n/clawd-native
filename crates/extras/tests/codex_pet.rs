//! Codex Pets against the original's recorded verdicts (`tools/record-codex-pet.cjs`).

mod common;

use common::{cases, temp};
use extras::codex_pet;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases/codex-pets")
}

/// Upstream only refuses a bracketed private IPv6 host when it looks the name up, just before
/// connecting. Here the link itself is refused.
const STRICTER: [&str; 2] = [
    "clawd://import-pet?url=https://[::1]/pet.zip",
    "clawd://import-pet?url=https://[fe80::1]/pet.zip",
];

#[test]
fn import_links_and_hosts_match_the_original() {
    let recorded = cases("codex-pet");
    for case in recorded["links"].as_array().unwrap() {
        let link = case["link"].as_str().unwrap();
        let ours = codex_pet::parse_import_link(link);
        if STRICTER.contains(&link) {
            assert!(
                ours.unwrap_err()
                    .starts_with("blocked Codex Pet import host"),
                "{link}"
            );
            continue;
        }
        match (&case["output"]["ok"], ours) {
            (Value::Null, Err(error)) => assert_eq!(error, case["output"]["error"], "{link}"),
            (expected, Ok(remote)) if !expected.is_null() => {
                assert_eq!(remote.url, expected["url"], "{link}");
                let host = expected["asciiHostname"].as_str().unwrap();
                assert_eq!(remote.host, host.trim_matches(['[', ']']), "{link}");
            }
            (expected, ours) => panic!("{link}: expected {expected}, got {ours:?}"),
        }
    }
    for case in recorded["hosts"].as_array().unwrap() {
        let host = case["host"].as_str().unwrap();
        assert_eq!(codex_pet::blocked_host(host), case["output"], "{host}");
    }
    let resolved = |text: &str| codex_pet::blocked_ip(text.parse().unwrap());
    assert!(resolved("::1") && resolved("fd00::1") && resolved("::ffff:192.168.0.1"));
    assert!(resolved("10.0.0.1") && !resolved("2001:4860::8888") && !resolved("8.8.8.8"));
}

#[test]
fn slugs_match_the_original() {
    for case in cases("codex-pet")["slugs"].as_array().unwrap() {
        let text = |key: &str| case[key].as_str().unwrap().to_string();
        let made = codex_pet::slug(&text("packageDir"), &text("id"), &text("displayName"));
        assert_eq!(made, case["output"], "{case}");
    }
}

#[test]
fn packages_get_the_original_verdicts() {
    let rows: Vec<Value> = (codex_pet::ROWS.iter())
        .enumerate()
        .map(|(row, r)| json!({"key": r.key, "row": row, "durations": r.durations}))
        .collect();
    assert_eq!(Value::from(rows), cases("codex-pet")["rows"]);
    for case in cases("codex-pet")["verdicts"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let folder = fixtures().join(case["folder"].as_str().unwrap());
        match codex_pet::validate(&folder) {
            Ok(package) => {
                assert_eq!(case["ok"], true, "{name}");
                let info = &case["info"];
                assert_eq!(package.id, info["id"], "{name}");
                assert_eq!(package.display_name, info["displayName"], "{name}");
                assert_eq!(package.description, info["description"], "{name}");
                assert_eq!(package.slug, info["slug"], "{name}");
                assert_eq!(package.sheet_path, info["spritesheetPath"], "{name}");
                assert_eq!(package.atlas.version, info["spriteVersionNumber"], "{name}");
                assert_eq!(
                    codex_pet::theme_json(&package),
                    as_ours(&case["theme"], &package)
                );
            }
            Err(errors) => {
                assert_eq!(case["ok"], false, "{name}");
                let expected: Vec<&str> = (case["errors"].as_array().unwrap().iter())
                    .map(|error| error.as_str().unwrap())
                    .collect();
                if name == "broken json" {
                    // The parser's own words differ.
                    assert!(errors[0].starts_with("invalid pet.json: "), "{errors:?}");
                    assert_eq!(errors.len(), 1);
                } else {
                    assert_eq!(errors, expected, "{name}");
                }
            }
        }
    }
}

/// The original's theme with our pictures: PNG in place of SVG, one drag picture per side,
/// no SVG channel and our adapter version.
fn as_ours(theme: &Value, package: &codex_pet::Package) -> Value {
    let text = serde_json::to_string(theme)
        .unwrap()
        .replace(".svg\"", ".png\"");
    let mut theme: Value = serde_json::from_str(&text).unwrap();
    theme.as_object_mut().unwrap().remove("rendering");
    theme["source"]["packagePath"] = json!(package.dir.to_string_lossy());
    theme["source"]["adapterVersion"] = json!(codex_pet::ADAPTER_VERSION);
    theme["reactions"]["drag"]["fileLeft"] = json!("codex-pet-drag-left-loop.png");
    theme["reactions"]["drag"]["fileRight"] = json!("codex-pet-drag-right-loop.png");
    theme
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn sync_makes_themes_the_engine_reads_and_removes_orphans() {
    let root = temp("codex-pet-sync");
    let (pets, themes) = (root.join("pets"), root.join("themes"));
    copy(&fixtures().join("ok"), &pets.join("sprout"));
    copy(&fixtures().join("v2"), &pets.join("v2"));
    copy(&fixtures().join("dirty-cell"), &pets.join("dirty"));
    // A theme of the same name that was not made here is left alone.
    fs::create_dir_all(themes.join("codex-pet-v2")).unwrap();

    let summary = codex_pet::sync(&pets, &themes, None);
    assert_eq!(
        (summary.created, summary.invalid, summary.removed),
        (2, 1, 0)
    );
    let ids: Vec<&str> = summary.themes.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["codex-pet-sprout", "codex-pet-v2-2"]);
    for id in ids {
        let theme = theme::read(&themes.join(id)).unwrap();
        assert_eq!(
            theme.name,
            if id.contains("sprout") {
                "Sprout"
            } else {
                "v2"
            }
        );
    }

    // Each picture is a row of the sheet: as many frames, played forever or once.
    let assets = themes.join("codex-pet-sprout/assets");
    let frames = |file: &str| {
        let decoder = png::Decoder::new(std::io::BufReader::new(
            fs::File::open(assets.join(file)).unwrap(),
        ));
        let reader = decoder.read_info().unwrap();
        reader
            .info()
            .animation_control()
            .map(|a| (a.num_frames, a.num_plays))
    };
    assert_eq!(frames("codex-pet-idle-loop.png"), Some((6, 0)));
    assert_eq!(frames("codex-pet-jumping-once.png"), Some((5, 1)));
    assert_eq!(frames("codex-pet-drag-left-loop.png"), Some((8, 0)));
    assert_eq!(frames("codex-pet-idle-static.png"), None);
    let picture = fs::read(assets.join("codex-pet-review-loop.png")).unwrap();
    let clip = theme::convert_picture(&picture, |_| 1.0).unwrap();
    assert!(!clip.images.is_empty());

    let again = codex_pet::sync(&pets, &themes, None);
    assert_eq!((again.created, again.updated, again.unchanged), (0, 0, 2));

    // The package goes: its theme goes, unless it is the one in use.
    fs::remove_dir_all(pets.join("v2")).unwrap();
    fs::remove_dir_all(pets.join("sprout")).unwrap();
    let gone = codex_pet::sync(&pets, &themes, Some("codex-pet-sprout"));
    assert_eq!(
        (gone.removed, gone.kept_orphans.clone()),
        (1, vec!["codex-pet-sprout".to_string()])
    );
    assert!(themes.join("codex-pet-sprout").is_dir() && !themes.join("codex-pet-v2-2").exists());
    assert!(themes.join("codex-pet-v2").is_dir());
    fs::remove_dir_all(root).unwrap();
}

/// A zip made by hand: stored entries only.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let crc = |data: &[u8]| {
        let mut crc = 0xffff_ffffu32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    0xedb8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    };
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let offset = out.len() as u32;
        let head = |signature: u32, central: bool| {
            let mut h = signature.to_le_bytes().to_vec();
            if central {
                h.extend(20u16.to_le_bytes());
            }
            h.extend([20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            h.extend(crc(data).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((name.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            if central {
                h.extend([0; 6]);
                h.extend(0u32.to_le_bytes());
                h.extend(offset.to_le_bytes());
            }
            h.extend(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend(*data);
        central.extend(head(0x0201_4b50, true));
    }
    let start = out.len() as u32;
    let count = files.len() as u16;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0; 4]);
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend([0; 2]);
    out
}

#[test]
fn zips_install_only_checked_packages() {
    let root = temp("codex-pet-zip");
    let pets = root.join("pets");
    let sheet = fs::read(fixtures().join("ok/sheet.png")).unwrap();
    let pet = br#"{"id":"Sprout Pet","displayName":"Sprout","spritesheetPath":"sheet.png"}"#;
    let package = zip(&[
        ("sprout/pet.json", pet),
        ("sprout/sheet.png", &sheet),
        ("sprout/run.sh", b"echo hi"),
    ]);
    let installed = codex_pet::install_zip(&package, &pets, false).unwrap();
    assert_eq!(installed, pets.join("sprout-pet"));
    let mut names: Vec<String> = (fs::read_dir(&installed).unwrap().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["pet.json", "sheet.png"], "nothing else is taken");
    assert!(
        codex_pet::install_zip(&package, &pets, false)
            .unwrap_err()
            .contains("already installed")
    );
    assert!(codex_pet::install_zip(&package, &pets, true).is_ok());

    let refusals: [(Vec<u8>, &str); 4] = [
        (zip(&[("pet.json", pet)]), "missing spritesheet: sheet.png"),
        (
            zip(&[("a/pet.json", pet), ("b/pet.json", pet)]),
            "exactly one pet.json",
        ),
        (zip(&[("../pet.json", pet)]), "unsafe zip entry path"),
        (
            zip(&[
                ("pet.json", br#"{"id":"x","spritesheetPath":"sheet.png"}"#),
                ("sheet.png", b"not a png at all, just text bytes"),
            ]),
            "spritesheet PNG has an invalid header",
        ),
    ];
    for (bytes, words) in refusals {
        let error = codex_pet::install_zip(&bytes, &pets, true).unwrap_err();
        assert!(error.contains(words), "{error}");
    }
    let left: Vec<String> = (fs::read_dir(&pets).unwrap().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["sprout-pet"], "a refusal leaves nothing behind");
    fs::remove_dir_all(root).unwrap();
}
