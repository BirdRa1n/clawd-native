use agents::claude::{
    Hook, HookStatus, StatusLine, Version, find_version, install, install_status_line, status,
    status_line, uninstall, uninstall_status_line, write_script,
};
use agents::node;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder that goes away with the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "clawd-agents-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn settings(&self) -> PathBuf {
        self.0.join("settings.json")
    }

    fn write(&self, text: &str) {
        fs::write(self.settings(), text).unwrap();
    }

    fn text(&self) -> String {
        fs::read_to_string(self.settings()).unwrap()
    }

    fn json(&self) -> Value {
        serde_json::from_str(&self.text()).unwrap()
    }

    fn files(&self) -> Vec<String> {
        let files = fs::read_dir(&self.0).unwrap();
        let mut names: Vec<_> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hook() -> Hook {
    Hook {
        node: "/opt/node/bin/node".into(),
        script: "/Users/someone/it's here/clawd-native-hook.js".into(),
        version: Some(Version(2, 1, 280)),
        start: None,
    }
}

/// Odd spacing on purpose.
const USERS: &str = r#"{
    "model": "opus", "env": {"B": "1", "A": "2"},
    "hooks": {
        "Stop": [ {"hooks": [{"type": "command", "command": "say done"}]} ],
        "PreToolUse": []
    }
}
"#;

const ORIGINALS: &str = r#"{
  "hooks": {
    "Stop": [
      {
        "matcher": "",
        "hooks": [
          { "type": "command", "command": "\"/node\" \"/Applications/Clawd/clawd-hook.js\" Stop", "async": true }
        ]
      }
    ],
    "PermissionRequest": [
      { "matcher": "", "hooks": [{ "type": "http", "url": "http://127.0.0.1:23333/permission/clawd-on-desk" }] }
    ]
  }
}"#;

#[test]
fn install_then_uninstall_restores_the_file() {
    for before in [USERS, ORIGINALS, "{}", "\u{feff}{\"hooks\": {}}\r\n"] {
        let folder = Folder::new();
        folder.write(before);
        assert_eq!(status(&folder.0, &hook()), HookStatus::Missing);
        install(&folder.0, &hook()).unwrap();
        assert_eq!(status(&folder.0, &hook()), HookStatus::Installed);
        uninstall(&folder.0).unwrap();
        assert_eq!(folder.text(), before);
        assert_eq!(folder.files(), ["settings.json"]);
    }
}

#[test]
fn a_file_we_created_goes_away() {
    let folder = Folder::new();
    uninstall(&folder.0).unwrap();
    install(&folder.0, &hook()).unwrap();
    install(&folder.0, &hook()).unwrap();
    uninstall(&folder.0).unwrap();
    assert!(folder.files().is_empty());
    assert!(
        install(&folder.0.join("absent"), &hook()).is_err(),
        "no Claude Code here"
    );
}

#[test]
fn later_changes_survive_uninstall() {
    let folder = Folder::new();
    folder.write(USERS);
    install(&folder.0, &hook()).unwrap();
    let mut changed = folder.json();
    changed["model"] = json!("sonnet");
    folder.write(&changed.to_string());
    uninstall(&folder.0).unwrap();
    let mut expected: Value = serde_json::from_str(USERS).unwrap();
    expected["model"] = json!("sonnet");
    // An empty list means the same as none.
    expected["hooks"]
        .as_object_mut()
        .unwrap()
        .remove("PreToolUse");
    assert_eq!(folder.json(), expected);
    assert_eq!(folder.files(), ["settings.json"]);
}

#[test]
fn writes_one_entry_per_event() {
    let folder = Folder::new();
    install(&folder.0, &hook()).unwrap();
    let json = folder.json();
    let hooks = json["hooks"].as_object().unwrap();
    assert_eq!(hooks.len(), 17);
    assert!(
        !hooks.contains_key("WorktreeCreate"),
        "it would break `claude -w`"
    );
    // The original's blocking HTTP hook, on our port.
    assert_eq!(
        hooks["PermissionRequest"],
        json!([{ "matcher": "", "hooks": [{
            "type": "http",
            "url": "http://127.0.0.1:23433/permission",
            "timeout": 600,
        }]}])
    );
    assert_eq!(
        hooks["Stop"],
        json!([{ "matcher": "", "hooks": [{
            "type": "command",
            "command": r"'/opt/node/bin/node' '/Users/someone/it'\''s here/clawd-native-hook.js' Stop",
            "async": true,
            "timeout": 5,
        }]}])
    );
}

#[test]
fn old_versions_only_get_events_they_know() {
    let events = |version| {
        let folder = Folder::new();
        install(&folder.0, &Hook { version, ..hook() }).unwrap();
        let json = folder.json();
        json["hooks"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(events(None).len(), 12);
    assert_eq!(events(Some(Version(2, 1, 75))).len(), 12);
    assert_eq!(events(Some(Version(2, 1, 78))).len(), 15);
    assert_eq!(events(Some(Version(2, 1, 264))).len(), 15);
    let older = events(Some(Version(2, 1, 279)));
    assert!(!older.contains(&"PostToolBatch".to_owned()));
    assert_eq!(events(Some(Version(3, 0, 0))).len(), 17);
}

#[test]
fn install_twice_changes_nothing() {
    let folder = Folder::new();
    folder.write(USERS);
    install(&folder.0, &hook()).unwrap();
    let (text, time) = (
        folder.text(),
        fs::metadata(folder.settings()).unwrap().modified().unwrap(),
    );
    install(&folder.0, &hook()).unwrap();
    assert_eq!(folder.text(), text);
    assert_eq!(
        fs::metadata(folder.settings()).unwrap().modified().unwrap(),
        time
    );
}

#[test]
fn keeps_the_users_hooks() {
    let folder = Folder::new();
    folder.write(USERS);
    install(&folder.0, &hook()).unwrap();
    let json = folder.json();
    assert_eq!(json["hooks"]["Stop"][0]["hooks"][0]["command"], "say done");
    assert_eq!(json["hooks"]["Stop"].as_array().unwrap().len(), 2);
    let keys: Vec<_> = json.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["model", "env", "hooks"], "same order");
}

#[test]
fn keeps_a_users_hook_that_shares_our_group() {
    let folder = Folder::new();
    install(&folder.0, &hook()).unwrap();
    let mut json = folder.json();
    let group = json["hooks"]["Stop"][0]["hooks"].as_array_mut().unwrap();
    group.push(json!({ "type": "command", "command": "say done" }));
    folder.write(&json.to_string());
    uninstall(&folder.0).unwrap();
    let expected = json!({ "hooks": { "Stop": [
        { "matcher": "", "hooks": [{ "type": "command", "command": "say done" }] }
    ]}});
    assert_eq!(folder.json(), expected);
}

#[test]
fn keeps_the_originals_hooks() {
    let folder = Folder::new();
    folder.write(ORIGINALS);
    install(&folder.0, &hook()).unwrap();
    let before: Value = serde_json::from_str(ORIGINALS).unwrap();
    let after = folder.json();
    assert_eq!(after["hooks"]["Stop"][0], before["hooks"]["Stop"][0]);
    // Theirs stays first, ours is added beside it; removing ours leaves theirs.
    let groups = after["hooks"]["PermissionRequest"].as_array().unwrap();
    assert_eq!(groups[0], before["hooks"]["PermissionRequest"][0]);
    assert_eq!(groups.len(), 2);
    uninstall(&folder.0).unwrap();
    assert_eq!(folder.json(), before);
}

#[test]
fn unreadable_settings_are_untouched() {
    let cases = [
        "{ \"model\": ",
        "{\n  // a comment\n  \"model\": \"opus\"\n}",
        "[]",
        r#"{ "hooks": [] }"#,
        r#"{ "hooks": { "Stop": "say done" } }"#,
    ];
    for text in cases {
        let folder = Folder::new();
        folder.write(text);
        let HookStatus::Unreadable(reason) = status(&folder.0, &hook()) else {
            panic!("{text} was accepted");
        };
        assert!(!reason.is_empty());
        assert!(install(&folder.0, &hook()).is_err());
        assert!(uninstall(&folder.0).is_err());
        assert_eq!(folder.text(), text);
        assert_eq!(folder.files(), ["settings.json"]);
    }
}

#[test]
fn repairs_a_moved_hook_path() {
    let folder = Folder::new();
    folder.write(USERS);
    install(&folder.0, &hook()).unwrap();
    let expected = folder.json();
    folder.write(&folder.text().replace("/opt/node", "/old/node"));
    assert_eq!(status(&folder.0, &hook()), HookStatus::Partial);
    install(&folder.0, &hook()).unwrap();
    assert_eq!(folder.json(), expected);

    let mut missing = folder.json();
    missing["hooks"]
        .as_object_mut()
        .unwrap()
        .remove("SessionEnd");
    folder.write(&missing.to_string());
    assert_eq!(status(&folder.0, &hook()), HookStatus::Partial);
    install(&folder.0, &hook()).unwrap();
    assert_eq!(status(&folder.0, &hook()), HookStatus::Installed);

    let older = Hook {
        version: Some(Version(2, 1, 100)),
        ..hook()
    };
    assert_eq!(
        status(&folder.0, &older),
        HookStatus::Partial,
        "one event too many"
    );
    install(&folder.0, &older).unwrap();
    assert!(folder.json()["hooks"].get("PostToolBatch").is_none());
    // An unknown version proves nothing about what is already there.
    install(&folder.0, &hook()).unwrap();
    let unknown = Hook {
        version: None,
        ..hook()
    };
    assert_eq!(status(&folder.0, &unknown), HookStatus::Installed);

    uninstall(&folder.0).unwrap();
    assert_eq!(folder.text(), USERS);
}

#[cfg(unix)]
#[test]
fn keeps_a_link_and_the_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (folder, elsewhere) = (Folder::new(), Folder::new());
    let real = elsewhere.0.join("dotfile.json");
    fs::write(&real, USERS).unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
    symlink(&real, folder.settings()).unwrap();
    install(&folder.0, &hook()).unwrap();
    assert!(
        fs::symlink_metadata(folder.settings())
            .unwrap()
            .is_symlink()
    );
    assert!(
        fs::read_to_string(&real)
            .unwrap()
            .contains("clawd-native-hook.js")
    );
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
    uninstall(&folder.0).unwrap();
    assert_eq!(fs::read_to_string(&real).unwrap(), USERS);
    assert_eq!(elsewhere.files(), ["dotfile.json"]);
}

#[test]
fn the_script_is_written_once() {
    let home = Folder::new();
    let path = write_script(&home.0).unwrap();
    assert_eq!(
        path,
        home.0.join(".clawd-native/hooks/clawd-native-hook.js")
    );
    let time = fs::metadata(&path).unwrap().modified().unwrap();
    write_script(&home.0).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), time);
    fs::write(&path, "old").unwrap();
    write_script(&home.0).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("use strict"));
}

#[cfg(unix)]
fn program(path: &Path, output: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\necho '{output}'\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// npm leaves a script for other systems beside its own, and `PATH` says neither's ending.
#[cfg(windows)]
#[test]
fn finds_the_programs_of_windows() {
    let home = Folder::new();
    let write = |path: PathBuf, version: &str| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, format!("@echo {version}\r\n")).unwrap();
    };
    let bin = home.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for name in ["claude", "node"] {
        fs::write(bin.join(name), "#!/bin/sh\n").unwrap();
    }
    let folders = std::slice::from_ref(&bin);
    assert_eq!(find_version(&home.0, folders), None);
    assert_eq!(node::find(&home.0, folders), None);

    write(bin.join("claude.cmd"), "2.1.250 (Claude Code)");
    assert_eq!(find_version(&home.0, folders), Some(Version(2, 1, 250)));
    let app = home.0.join("AppData/Roaming/Claude/claude-code/2.1.200");
    fs::create_dir_all(app).unwrap();
    assert_eq!(find_version(&home.0, folders), Some(Version(2, 1, 200)));

    let shims = home.0.join("scoop/shims");
    write(shims.join("node.cmd"), "v22.1.0");
    assert_eq!(node::find(&home.0, &[shims]), None, "starts another one");
    write(bin.join("node.cmd"), "v22.1.0");
    assert_eq!(node::find(&home.0, folders), Some(bin.join("node.cmd")));
}

#[cfg(unix)]
#[test]
fn finds_the_oldest_claude_in_use() {
    let home = Folder::new();
    assert_eq!(find_version(&home.0, &[]), None);
    let app = home
        .0
        .join("Library/Application Support/Claude/claude-code");
    fs::create_dir_all(app.join("2.1.200")).unwrap();
    fs::create_dir_all(app.join("2.1.290")).unwrap();
    fs::create_dir_all(app.join("tmp")).unwrap();
    assert_eq!(
        find_version(&home.0, &[]),
        Some(Version(2, 1, 290)),
        "the app uses its newest"
    );
    let bin = home.0.join("bin");
    program(&bin.join("claude"), "2.1.250 (Claude Code)");
    assert_eq!(
        find_version(&home.0, &[bin]),
        Some(Version(2, 1, 250)),
        "both read the settings"
    );
}

#[cfg(unix)]
#[test]
fn finds_node() {
    let home = Folder::new();
    let (good, bad) = (home.0.join("good"), home.0.join("bad"));
    program(&good.join("node"), "v22.1.0");
    program(&bad.join("node"), "v12.0.0");
    assert_eq!(
        node::find(&home.0, &[bad.clone(), good.clone()]),
        Some(good.join("node"))
    );
    assert_eq!(node::find(&home.0, &[bad]), None, "too old for the hook");
    program(
        &home.0.join(".nvm/versions/node/v20.9.0/bin/node"),
        "v20.9.0",
    );
    program(&home.0.join(".nvm/versions/node/v9.0.0/bin/node"), "v9.0.0");
    assert_eq!(
        node::find(&home.0, &[]),
        Some(home.0.join(".nvm/versions/node/v20.9.0/bin/node"))
    );
}

#[cfg(unix)]
#[test]
fn skips_a_node_that_only_lives_as_long_as_its_terminal() {
    let home = Folder::new();
    let shell = home.0.join("fnm_multishells/123_456/bin");
    let lasting = home
        .0
        .join(".local/share/fnm/node-versions/v22.1.0/installation/bin/node");
    program(&shell.join("node"), "v22.1.0");
    program(&lasting, "v22.1.0");
    assert_eq!(node::find(&home.0, &[shell]), Some(lasting));
}

#[test]
fn a_session_opens_the_app_only_when_asked() {
    let folder = Folder::new();
    fs::write(folder.0.join("settings.json"), USERS).unwrap();
    let opens = Hook {
        start: Some("/Applications/The Pet".into()),
        ..hook()
    };
    let starts = |folder: &Folder| -> Vec<String> {
        let json = folder.json();
        let groups = json["hooks"]["SessionStart"].as_array().unwrap().clone();
        let entries = groups
            .iter()
            .map(|group| group["hooks"][0]["command"].as_str().unwrap());
        entries.map(str::to_owned).collect()
    };
    install(&folder.0, &hook()).unwrap();
    assert_eq!(starts(&folder).len(), 1);
    assert_eq!(status(&folder.0, &opens), HookStatus::Partial);

    install(&folder.0, &opens).unwrap();
    let commands = starts(&folder);
    assert_eq!(commands.len(), 2);
    assert!(
        commands
            .iter()
            .any(|command| command.ends_with("clawd-native-start.js' '/Applications/The Pet'")),
        "{commands:?}"
    );
    assert_eq!(status(&folder.0, &opens), HookStatus::Installed);
    let before = fs::read(folder.0.join("settings.json")).unwrap();
    install(&folder.0, &opens).unwrap();
    assert_eq!(fs::read(folder.0.join("settings.json")).unwrap(), before);

    // The app moved, then the owner turned it off.
    let moved = Hook {
        start: Some("/Applications/Elsewhere".into()),
        ..hook()
    };
    assert_eq!(status(&folder.0, &moved), HookStatus::Partial);
    install(&folder.0, &moved).unwrap();
    assert_eq!(starts(&folder).len(), 2);
    install(&folder.0, &hook()).unwrap();
    assert_eq!(starts(&folder).len(), 1);
    assert_eq!(status(&folder.0, &hook()), HookStatus::Installed);

    install(&folder.0, &opens).unwrap();
    uninstall(&folder.0).unwrap();
    assert_eq!(
        fs::read_to_string(folder.0.join("settings.json")).unwrap(),
        USERS
    );
}

#[test]
fn our_status_line_keeps_the_owners_and_gives_it_back() {
    let (claude, home) = (Folder::new(), Folder::new());
    let node = Path::new("/opt/node/bin/node");
    let text = "{\n  \"model\": \"opus\",\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"my-line --color 'a b'\",\n    \"padding\": 2\n  }\n}\n";
    claude.write(text);
    assert_eq!(status_line(&claude.0).unwrap(), StatusLine::Other);
    install_status_line(&claude.0, &home.0, node).unwrap();
    assert_eq!(status_line(&claude.0).unwrap(), StatusLine::Ours);
    let line = claude.json()["statusLine"].clone();
    assert_eq!(
        (&line["type"], &line["padding"]),
        (&json!("command"), &json!(2))
    );

    // Again, with Node.js somewhere else: what was kept stays the owner's.
    install_status_line(&claude.0, &home.0, Path::new("/other/node")).unwrap();
    assert!(
        claude.json()["statusLine"]["command"]
            .as_str()
            .unwrap()
            .starts_with("'/other/node'")
    );
    uninstall_status_line(&claude.0, &home.0).unwrap();
    assert_eq!(claude.text(), text);
    let left = fs::read_dir(home.0.join(".clawd-native/hooks")).unwrap();
    assert_eq!(left.count(), 1, "only the script");
}

#[test]
fn a_status_line_that_replaced_ours_stays() {
    let (claude, home) = (Folder::new(), Folder::new());
    assert_eq!(status_line(&claude.0).unwrap(), StatusLine::Missing);
    claude.write("{\"model\":\"opus\"}");
    install_status_line(&claude.0, &home.0, Path::new("/node")).unwrap();
    uninstall_status_line(&claude.0, &home.0).unwrap();
    assert_eq!(claude.json(), json!({ "model": "opus" }));

    install_status_line(&claude.0, &home.0, Path::new("/node")).unwrap();
    let newer = r#"{"statusLine":{"type":"command","command":"newer"}}"#;
    claude.write(newer);
    uninstall_status_line(&claude.0, &home.0).unwrap();
    assert_eq!(claude.text(), newer);

    claude.write("{ not json");
    assert!(install_status_line(&claude.0, &home.0, Path::new("/node")).is_err());
    assert_eq!(claude.text(), "{ not json");
}

#[test]
fn on_windows_node_starts_without_a_shell_or_with_powershell() {
    let folder = Folder::new();
    // Grok reads the hooks in the folder above, so one of its own.
    let claude = folder.0.join("home/.claude");
    fs::create_dir_all(&claude).unwrap();
    let read = || -> Value {
        let text = fs::read_to_string(claude.join("settings.json")).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["hooks"]["Stop"][0]["hooks"][0].clone()
    };
    let (node, script) = (
        r"C:\Program Files\nodejs\node.exe",
        r"C:\it's me\clawd-native-hook.js",
    );
    let new = Hook {
        node: node.into(),
        script: script.into(),
        version: Some(Version(2, 1, 280)),
        start: Some(r"C:\it's me\clawd-native.exe".into()),
    };
    install(&claude, &new).unwrap();
    assert_eq!(status(&claude, &new), HookStatus::Installed);
    let direct = serde_json::json!({
        "type": "command", "command": node, "args": [script, "Stop"], "async": true, "timeout": 5,
    });
    assert_eq!(read(), direct);
    // What works stays when the version cannot be told.
    let unknown = Hook {
        version: None,
        ..new.clone()
    };
    assert_eq!(status(&claude, &unknown), HookStatus::Installed);

    let shell = serde_json::json!({
        "type": "command", "shell": "powershell", "async": true, "timeout": 5,
        "command": r"& 'C:\Program Files\nodejs\node.exe' 'C:\it''s me\clawd-native-hook.js' 'Stop'",
    });
    let old = Hook {
        version: Some(Version(2, 1, 100)),
        ..new.clone()
    };
    assert_eq!(status(&claude, &old), HookStatus::Partial);
    install(&claude, &old).unwrap();
    assert_eq!(read(), shell);
    // Grok would run Node.js without its arguments.
    fs::create_dir_all(folder.0.join("home/.grok")).unwrap();
    assert_eq!(status(&claude, &new), HookStatus::Partial);
    uninstall(&claude).unwrap();
    assert_eq!(status(&claude, &new), HookStatus::Missing);
}
