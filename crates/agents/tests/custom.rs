//! Registered custom applications against the original's rules (`tools/record-custom-apps.cjs`).

use agents::custom;
use serde_json::Value;
use std::fs;

fn cases() -> Value {
    serde_json::from_str(include_str!("custom_cases.json")).unwrap()
}

#[test]
fn names_and_ids_as_the_original() {
    for case in cases()["ids"].as_array().unwrap() {
        let path = case["path"].as_str().unwrap();
        let name = custom::name_of(path);
        assert_eq!(name, case["name"].as_str().unwrap(), "{path}");
        let id = custom::id_of(path, &name);
        assert_eq!(id, case["id"].as_str().unwrap(), "{path}");
        assert!(custom::is_id(&id));
    }
}

#[test]
fn tells_an_id_as_the_original() {
    for pair in cases()["is_id"].as_array().unwrap() {
        let text = pair[0].as_str().unwrap();
        assert_eq!(custom::is_id(text), pair[1].as_bool().unwrap(), "{text}");
    }
}

#[test]
fn keeps_the_saved_entries_the_original_keeps() {
    let cases = cases();
    let kept: Vec<Value> = custom::from_settings(&cases["saved"])
        .iter()
        .map(|app| app.to_value())
        .collect();
    let wanted: Vec<Value> = cases["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|app| {
            let mut app = app.clone();
            if app.get("category").is_none() {
                app["category"] = "code".into();
            }
            app
        })
        .collect();
    assert_eq!(kept, wanted);
    assert_eq!(kept.len(), custom::MAX);
}

#[cfg(windows)]
#[test]
fn on_windows_the_ending_says_what_a_program_is() {
    let root = std::env::temp_dir().join(format!("clawd-custom-exe-{}", std::process::id()));
    let folder = root.join("My Tool");
    fs::create_dir_all(&folder).unwrap();
    for file in ["my tool.txt", "Uninstall My Tool.exe", "My Tool.exe"] {
        fs::write(folder.join(file), "").unwrap();
    }
    let found = custom::identify(&folder.to_string_lossy()).unwrap();
    assert_eq!(found.process_name, "My Tool.exe");
    assert_eq!(found.name, "My Tool");
    // Capitals do not make another program.
    let path = found.executable_path;
    assert_eq!(
        custom::id_of(&path, "x"),
        custom::id_of(&path.to_uppercase(), "x")
    );
    let text = folder.join("my tool.txt");
    assert_eq!(custom::identify(&text.to_string_lossy()), None);
    fs::remove_dir_all(root).unwrap();
}

/// The recorded folders are of a Mac.
#[cfg(unix)]
#[test]
fn finds_the_program_a_folder_stands_for() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    let root = std::env::temp_dir().join(format!("clawd-custom-{}", std::process::id()));
    for (name, tree) in cases()["trees"].as_object().unwrap() {
        let folder: PathBuf = root.join(name);
        for file in tree["files"].as_array().unwrap() {
            let path = folder.join(file[0].as_str().unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "#!/bin/sh\n").unwrap();
            let mode = if file[1].as_bool().unwrap() {
                0o755
            } else {
                0o644
            };
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        }
        let found = custom::identify(&folder.to_string_lossy());
        let picked = found.as_ref().map(|app| {
            PathBuf::from(&app.executable_path)
                .strip_prefix(&folder)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        });
        assert_eq!(picked.as_deref(), tree["picked"].as_str(), "{name}");
        assert_eq!(
            found.as_ref().map(|app| app.name.as_str()),
            tree["name"].as_str(),
            "{name}"
        );
        assert_eq!(
            found.as_ref().map(|app| app.process_name.as_str()),
            tree["process_name"].as_str(),
            "{name}"
        );
    }
    // A file that is not a program is not one.
    let text = root.join("nothing/notes.txt");
    assert_eq!(custom::identify(&text.to_string_lossy()), None);
    assert_eq!(custom::identify(""), None);
    let _ = fs::remove_dir_all(root);
}
