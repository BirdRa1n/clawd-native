//! The official theme catalog against the original's recorded verdicts
//! (`tools/record-catalog.cjs`), and installs from archives made here.

mod common;

use common::{cases, temp, zip};
use extras::catalog::{self, Fetched, Fetcher, Installed};
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn documents_get_the_original_verdicts() {
    for case in cases("catalog")["documents"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let checked = match case.get("text") {
            Some(text) => catalog::parse_text(text.as_str().unwrap()),
            None => catalog::check_document(&case["input"]),
        };
        let output = &case["output"];
        if name == "broken json" {
            assert!(checked.errors[0].starts_with("catalog is not valid JSON: "));
            continue;
        }
        assert_eq!(checked.ok(), output["ok"], "{name}");
        let expected: Vec<&str> = (output["errors"].as_array().unwrap().iter())
            .map(|error| error.as_str().unwrap())
            .collect();
        assert_eq!(checked.errors, expected, "{name}");
        assert_eq!(
            checked.catalog.unwrap_or(Value::Null),
            output["catalog"],
            "{name}"
        );
    }
    let snapshot = catalog::snapshot().unwrap();
    assert_eq!(snapshot["themes"].as_array().unwrap().len(), 5);
    assert!(!catalog::regression(13, Some(13)) && catalog::regression(12, Some(13)));
    assert!(!catalog::regression(1, None));
}

#[test]
fn versions_states_redirects_entries_and_markers_match() {
    let recorded = cases("catalog");
    for case in recorded["versions"].as_array().unwrap() {
        let (a, b) = (case["a"].as_str().unwrap(), case["b"].as_str().unwrap());
        let ours = catalog::compare_versions(a, b).map(|order| match order {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        });
        assert_eq!(
            ours.map_or(Value::Null, Value::from),
            case["output"],
            "{a} {b}"
        );
    }
    let snapshot = catalog::snapshot().unwrap();
    for case in recorded["states"].as_array().unwrap() {
        let input = &case["input"];
        let entry = (snapshot["themes"].as_array().unwrap().iter())
            .find(|theme| Some(theme["id"].as_str().unwrap()) == input["entry"].as_str());
        let installed = input["installed"].as_object().map(|installed| Installed {
            version: installed["version"].as_str().unwrap().into(),
            repair_required: installed.get("repairRequired") == Some(&json!(true)),
        });
        let state = catalog::state(
            entry,
            installed.as_ref(),
            input["appVersion"].as_str().unwrap(),
        );
        assert_eq!(state, case["output"], "{input}");
    }
    for case in recorded["redirects"].as_array().unwrap() {
        let url = case["url"].as_str().unwrap();
        match catalog::check_redirect(url) {
            Ok(_) => assert_eq!(case["ok"], true, "{url}"),
            Err(error) => assert_eq!(json!([error]), case["errors"], "{url}"),
        }
    }
    for case in recorded["entries"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let output = &case["output"];
        match catalog::entry_path(name, "hash-sage") {
            Ok(place) => {
                assert_eq!(output["ok"], true, "{name}");
                assert_eq!(place.directory, output["isDirectoryEntry"], "{name}");
                assert_eq!(place.relative, output["relativePath"], "{name}");
                assert_eq!(place.top, output["isTopLevel"], "{name}");
            }
            Err(reason) => assert_eq!(reason, output["reason"], "{name}"),
        }
    }
    for case in recorded["markers"].as_array().unwrap() {
        let ours = catalog::normalize_marker(&case["input"]).unwrap_or(Value::Null);
        assert_eq!(ours, case["output"], "{}", case["input"]);
    }
}

#[test]
fn the_saved_copy_is_trusted_only_whole() {
    let data = temp("catalog-cache");
    assert!(catalog::read_cache(&data).is_none());
    let snapshot = catalog::snapshot().unwrap();
    assert!(catalog::write_cache(
        &data,
        &snapshot,
        "2026-12-21T10:00:00.000Z"
    ));
    let read = catalog::read_cache(&data).unwrap();
    assert_eq!(read["themes"], snapshot["themes"]);
    assert_eq!(read["cachedAt"], "2026-12-21T10:00:00.000Z");

    let path = data.join("official-theme/catalog-v1.json");
    let mut altered: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    altered["catalogVersion"] = json!(99);
    fs::write(&path, altered.to_string()).unwrap();
    assert!(catalog::read_cache(&data).is_none());
    assert!(!path.exists(), "an altered copy is deleted");
    fs::remove_dir_all(data).unwrap();
}

const IDLE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect x="12" y="10" width="40" height="48" fill="#f00"/></svg>"##;
const THEME: &str = r#"{
    "schemaVersion": 1, "name": "Sage", "version": "1",
    "viewBox": {"x": 0, "y": 0, "width": 64, "height": 64},
    "layout": {"contentBox": {"x": 12, "y": 10, "width": 40, "height": 48}},
    "states": {"idle": ["idle.svg"], "working": ["idle.svg"], "thinking": ["idle.svg"], "sleeping": ["idle.svg"]},
    "sleepSequence": {"mode": "direct"}
}"#;
const DIR: u16 = 0o040_755;
const FILE: u16 = 0o100_644;
const LINK: u16 = 0o120_777;

fn good_archive() -> Vec<u8> {
    zip(&[
        ("hash-sage/", b"", DIR),
        ("hash-sage/theme.json", THEME.as_bytes(), FILE),
        ("hash-sage/assets/", b"", DIR),
        ("hash-sage/assets/idle.svg", IDLE.as_bytes(), FILE),
    ])
}

/// The snapshot's first theme, pointed at an archive made here.
fn entry_for(bytes: &[u8]) -> Value {
    let mut entry = catalog::snapshot().unwrap()["themes"][0].clone();
    assert_eq!(entry["id"], "hash-sage");
    entry["archive"]["bytes"] = json!(bytes.len());
    entry["archive"]["unpackedBytes"] = json!(1024 * 1024);
    entry["archive"]["sha256"] = json!(sha(bytes));
    entry
}

fn sha(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = (fs::read_dir(dir).unwrap().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn archives_install_only_when_they_are_the_catalogs() {
    let root = temp("catalog-install");
    let themes = root.join("themes");
    let archive = root.join("hash-sage.zip");
    let bytes = good_archive();
    fs::write(&archive, &bytes).unwrap();
    let entry = entry_for(&bytes);
    let now = "2026-12-21T10:00:00.000Z";

    // A wrong hash, a wrong size, a link, a `..` path, a second top folder, no mode.
    let mut wrong_hash = entry.clone();
    wrong_hash["archive"]["sha256"] = json!("0".repeat(64));
    let mut wrong_size = entry.clone();
    wrong_size["archive"]["bytes"] = json!(bytes.len() + 1);
    let bad_archives: Vec<(Vec<u8>, &str)> = vec![
        (
            zip(&[
                ("hash-sage/theme.json", THEME.as_bytes(), FILE),
                ("hash-sage/assets/idle.svg", b"/etc/passwd", LINK),
            ]),
            "is not a regular file",
        ),
        (
            zip(&[("hash-sage/../theme.json", THEME.as_bytes(), FILE)]),
            "unsafe zip entry path",
        ),
        (
            zip(&[
                ("hash-sage/theme.json", THEME.as_bytes(), FILE),
                ("other/x.svg", IDLE.as_bytes(), FILE),
            ]),
            "outside the top-level",
        ),
        (
            zip(&[("hash-sage/theme.json", THEME.as_bytes(), 0)]),
            "no explicit Unix file mode",
        ),
        (
            zip(&[("hash-sage/theme.json", THEME.as_bytes(), FILE)]),
            "staged theme failed validation",
        ),
        (
            zip(&[
                ("hash-sage/theme.json", THEME.as_bytes(), FILE),
                ("hash-sage/.clawd-official-theme.json", b"{}", FILE),
            ]),
            "must not carry its own marker",
        ),
    ];
    assert!(
        catalog::install(&archive, &wrong_hash, &themes, now)
            .unwrap_err()
            .contains("SHA-256")
    );
    assert!(
        catalog::install(&archive, &wrong_size, &themes, now)
            .unwrap_err()
            .contains("bytes")
    );
    for (bad, words) in bad_archives {
        let path = root.join("bad.zip");
        fs::write(&path, &bad).unwrap();
        let error = catalog::install(&path, &entry_for(&bad), &themes, now).unwrap_err();
        assert!(error.contains(words), "{words}: {error}");
        assert!(
            listing(&themes).is_empty(),
            "{words}: a refusal leaves nothing behind"
        );
    }

    // A folder of the same name that is not an official theme is not replaced.
    fs::create_dir_all(themes.join("hash-sage")).unwrap();
    assert!(
        catalog::install(&archive, &entry, &themes, now)
            .unwrap_err()
            .contains("not an official theme")
    );
    assert!(catalog::uninstall(&themes, "hash-sage").is_err());
    fs::remove_dir(themes.join("hash-sage")).unwrap();

    catalog::install(&archive, &entry, &themes, now).unwrap();
    assert_eq!(listing(&themes), ["hash-sage"]);
    assert_eq!(theme::read(&themes.join("hash-sage")).unwrap().name, "Sage");
    let installed = catalog::installed(&themes);
    assert_eq!(
        installed,
        [(
            "hash-sage".to_string(),
            Installed {
                version: "1.0.0".into(),
                repair_required: false
            }
        )]
    );
    let state = catalog::state(Some(&entry), Some(&installed[0].1), "1.0.0");
    assert_eq!(state["state"], "installed");

    // An update replaces it; uninstalling removes it.
    catalog::install(&archive, &entry, &themes, "2026-12-22T10:00:00Z").unwrap();
    assert_eq!(listing(&themes), ["hash-sage"]);
    catalog::uninstall(&themes, "hash-sage").unwrap();
    assert!(listing(&themes).is_empty());
    fs::remove_dir_all(root).unwrap();
}

/// Files in place of the network: each address gives a file or a redirect.
struct Files(Vec<(String, Result<Fetched, String>, Option<PathBuf>)>);

impl Fetcher for Files {
    fn get(&mut self, url: &str, max_bytes: u64, out: &Path) -> Result<Fetched, String> {
        let (_, answer, body) = (self.0.iter())
            .find(|(address, _, _)| address == url)
            .ok_or_else(|| format!("no route to {url}"))?;
        if let Some(body) = body {
            if fs::metadata(body).unwrap().len() > max_bytes {
                return Err("too large".into());
            }
            fs::copy(body, out).unwrap();
        }
        answer.clone()
    }
}

#[test]
fn downloads_follow_only_githubs_redirects_and_keep_only_the_named_archive() {
    let root = temp("catalog-download");
    let source = root.join("source.zip");
    let bytes = good_archive();
    fs::write(&source, &bytes).unwrap();
    let entry = entry_for(&bytes);
    let first = entry["archive"]["url"].as_str().unwrap().to_string();
    let cdn = "https://objects.githubusercontent.com/archive?sig=1".to_string();
    let parts = root.join("downloads");

    let mut fine = Files(vec![
        (first.clone(), Ok(Fetched::Redirect(cdn.clone())), None),
        (cdn.clone(), Ok(Fetched::Body), Some(source.clone())),
    ]);
    let part = catalog::download(&mut fine, &entry, &parts).unwrap();
    assert_eq!(fs::read(&part).unwrap(), bytes);
    fs::remove_file(part).unwrap();

    let mut elsewhere = Files(vec![(
        first.clone(),
        Ok(Fetched::Redirect("https://evil.example/x".into())),
        None,
    )]);
    let error = catalog::download(&mut elsewhere, &entry, &parts).unwrap_err();
    assert_eq!(error, "unsupported download host evil.example");

    let mut wrong = entry.clone();
    wrong["archive"]["sha256"] = json!("f".repeat(64));
    let mut direct = Files(vec![(
        first.clone(),
        Ok(Fetched::Body),
        Some(source.clone()),
    )]);
    assert!(
        catalog::download(&mut direct, &wrong, &parts)
            .unwrap_err()
            .contains("SHA-256")
    );

    let mut looping = Files(vec![
        (first.clone(), Ok(Fetched::Redirect(cdn.clone())), None),
        (cdn.clone(), Ok(Fetched::Redirect(cdn.clone())), None),
    ]);
    assert!(
        catalog::download(&mut looping, &entry, &parts)
            .unwrap_err()
            .contains("redirects")
    );
    assert!(listing(&parts).is_empty(), "no part file is left behind");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_theme_licensed_only_for_the_original_app_is_not_offered() {
    let snapshot = catalog::snapshot().unwrap();
    let refused: Vec<&str> = (snapshot["themes"].as_array().unwrap().iter())
        .filter(|theme| !catalog::may_be_used_here(theme))
        .map(|theme| theme["id"].as_str().unwrap())
        .collect();
    assert_eq!(refused, ["hash-sage"]);
    assert!(!catalog::may_be_used_here(&json!({})));
    assert_eq!(
        extras::recap_time::iso(1_767_323_045_006),
        "2026-01-02T03:04:05.006Z"
    );
}
