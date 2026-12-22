//! The plugins of Pi, Oh My Pi, OpenCode and MiMo Code: written where the agent loads them,
//! listed in its configuration, and taken away leaving the user's things as they were.

use agents::install::Status;
use agents::plugins::{self, Plugin};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Home(PathBuf);

impl Home {
    fn with(plugin: &Plugin) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "clawd-plugins-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(path.join(plugin.folder)).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn plugin(agent: &str) -> &'static Plugin {
    plugins::find(agent).unwrap()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn an_agent_that_is_not_installed_is_left_alone() {
    for agent in ["pi", "omp", "opencode", "mimocode"] {
        let home = Home::with(plugin("pi"));
        if agent == "pi" {
            fs::remove_dir_all(home.0.join(".pi")).unwrap();
        }
        let plugin = plugin(agent);
        assert_eq!(plugin.status(&home.0), Status::NoAgent, "{agent}");
        assert!(plugin.install(&home.0).is_err(), "{agent}");
        assert!(!home.0.join(".clawd-native").exists(), "{agent}");
    }
}

#[test]
fn pi_and_omp_get_a_folder_of_their_own_and_lose_it() {
    for (agent, extensions) in [
        ("pi", ".pi/agent/extensions"),
        ("omp", ".omp/agent/extensions"),
    ] {
        let plugin = plugin(agent);
        let home = Home::with(plugin);
        let theirs = home.0.join(extensions).join("their-extension/index.ts");
        fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        fs::write(&theirs, "export default () => {}\n").unwrap();
        assert_eq!(plugin.status(&home.0), Status::Missing);

        plugin.install(&home.0).unwrap();
        assert_eq!(plugin.status(&home.0), Status::Installed);
        let ours = home.0.join(extensions).join("clawd-native");
        let entry = fs::read_to_string(ours.join("index.ts")).unwrap();
        assert!(
            entry.contains(&format!("attach(api, \"{agent}\")")),
            "{entry}"
        );
        assert_eq!(
            fs::read_to_string(ours.join("clawd-native-pi.js")).unwrap(),
            include_str!("../../../hooks/clawd-native-pi.js")
        );

        // A changed core is repaired.
        fs::write(ours.join("clawd-native-pi.js"), "old").unwrap();
        assert_eq!(plugin.status(&home.0), Status::Partial);
        plugin.install(&home.0).unwrap();
        assert_eq!(plugin.status(&home.0), Status::Installed);

        plugin.uninstall(&home.0).unwrap();
        assert!(!ours.exists());
        assert!(theirs.exists());
        assert_eq!(plugin.status(&home.0), Status::Missing);
    }
}

#[test]
fn a_folder_that_is_not_ours_is_never_taken() {
    let plugin = plugin("pi");
    let home = Home::with(plugin);
    let folder = home.0.join(".pi/agent/extensions/clawd-native");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("index.ts"), "mine").unwrap();
    assert!(plugin.install(&home.0).is_err());
    plugin.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(folder.join("index.ts")).unwrap(), "mine");
}

#[test]
fn what_the_user_put_in_our_folder_stays() {
    let plugin = plugin("omp");
    let home = Home::with(plugin);
    plugin.install(&home.0).unwrap();
    let note = home.0.join(".omp/agent/extensions/clawd-native/notes.txt");
    fs::write(&note, "mine").unwrap();
    assert!(plugin.uninstall(&home.0).is_err());
    assert!(note.exists());
}

#[test]
fn opencode_lists_our_folder_and_gives_the_file_back() {
    let plugin = plugin("opencode");
    let home = Home::with(plugin);
    let config = home.0.join(".config/opencode/opencode.json");
    let original = "{\n  \"$schema\": \"https://opencode.ai/config.json\",\n  \"plugin\": [\"opencode-wakatime\"],\n  \"theme\": \"dark\"\n}\n";
    fs::write(&config, original).unwrap();
    assert_eq!(plugin.status(&home.0), Status::Missing);

    plugin.install(&home.0).unwrap();
    assert_eq!(plugin.status(&home.0), Status::Installed);
    let folder = plugin.listed_folder(&home.0);
    assert_eq!(
        read_json(&config)["plugin"],
        json!(["opencode-wakatime", folder.to_string_lossy()])
    );
    assert_eq!(read_json(&config)["theme"], "dark");
    assert!(folder.join("index.mjs").is_file());
    assert!(folder.join("package.json").is_file());
    // Again changes nothing.
    let after = fs::read(&config).unwrap();
    plugin.install(&home.0).unwrap();
    assert_eq!(fs::read(&config).unwrap(), after);

    plugin.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), original);
    assert!(!home.0.join(".clawd-native/plugins").exists());
    assert_eq!(plugin.status(&home.0), Status::Missing);
}

#[test]
fn a_file_we_made_is_removed() {
    for (agent, file) in [
        ("opencode", ".config/opencode/opencode.json"),
        ("mimocode", ".config/mimocode/mimocode.jsonc"),
    ] {
        let plugin = plugin(agent);
        let home = Home::with(plugin);
        plugin.install(&home.0).unwrap();
        let config = home.0.join(file);
        assert_eq!(
            read_json(&config),
            json!({ "plugin": [plugin.listed_folder(&home.0).to_string_lossy()] })
        );
        plugin.uninstall(&home.0).unwrap();
        assert!(!config.exists(), "{agent}");
    }
}

#[test]
fn the_file_the_agent_reads_first_is_the_one_changed() {
    let plugin = plugin("opencode");
    let home = Home::with(plugin);
    let folder = home.0.join(".config/opencode");
    fs::write(folder.join("opencode.json"), "{}\n").unwrap();
    fs::write(folder.join("opencode.jsonc"), "{\"plugin\": []}\n").unwrap();
    plugin.install(&home.0).unwrap();
    assert_eq!(
        fs::read_to_string(folder.join("opencode.json")).unwrap(),
        "{}\n"
    );
    assert_eq!(
        read_json(&folder.join("opencode.jsonc"))["plugin"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn an_old_place_is_moved_and_packages_are_not_ours() {
    let plugin = plugin("opencode");
    let home = Home::with(plugin);
    let config = home.0.join(".config/opencode/opencode.json");
    fs::write(
        &config,
        r#"{"plugin": ["@vendor/clawd-native-opencode", "/Applications/Old.app/plugins/clawd-native-opencode"]}"#,
    )
    .unwrap();
    assert_eq!(plugin.status(&home.0), Status::Partial);
    plugin.install(&home.0).unwrap();
    assert_eq!(
        read_json(&config)["plugin"],
        json!([
            "@vendor/clawd-native-opencode",
            plugin.listed_folder(&home.0).to_string_lossy()
        ])
    );
    plugin.uninstall(&home.0).unwrap();
    assert_eq!(
        read_json(&config)["plugin"],
        json!(["@vendor/clawd-native-opencode"])
    );
}

#[test]
fn a_file_with_comments_is_left_alone() {
    let plugin = plugin("mimocode");
    let home = Home::with(plugin);
    let config = home.0.join(".config/mimocode/mimocode.jsonc");
    let text = "{\n  // mine\n  \"plugin\": []\n}\n";
    fs::write(&config, text).unwrap();
    assert!(matches!(plugin.status(&home.0), Status::Unreadable(_)));
    assert!(plugin.install(&home.0).is_err());
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    assert!(!home.0.join(".clawd-native").exists());
}

#[test]
fn two_agents_share_the_core_until_both_are_gone() {
    let opencode = plugin("opencode");
    let home = Home::with(opencode);
    let mimocode = plugin("mimocode");
    fs::create_dir_all(home.0.join(mimocode.folder)).unwrap();
    opencode.install(&home.0).unwrap();
    mimocode.install(&home.0).unwrap();
    let core = plugins::plugins_folder(&home.0).join("clawd-native-opencode.mjs");
    opencode.uninstall(&home.0).unwrap();
    assert!(core.is_file());
    assert_eq!(mimocode.status(&home.0), Status::Installed);
    mimocode.uninstall(&home.0).unwrap();
    assert!(!core.exists());
}

/// The written plugin loads in Node and has one export only, a function.
#[test]
fn the_opencode_plugin_loads() {
    let plugin = plugin("opencode");
    let home = Home::with(plugin);
    plugin.install(&home.0).unwrap();
    let entry = plugin.listed_folder(&home.0).join("index.mjs");
    let script = "import(process.argv[1]).then((m) => { const keys = Object.keys(m); \
         if (keys.join() !== 'default' || typeof m.default !== 'function') process.exit(1); \
         return m.default({ directory: '/x' }, () => {}).event({ event: { type: 'session.idle', properties: {} } }); })\
         .catch(() => process.exit(2))";
    let Ok(status) = Command::new("node")
        .args(["-e", script, &entry.to_string_lossy()])
        .env("HOME", &home.0)
        .status()
    else {
        eprintln!("node is missing: skipped");
        return;
    };
    assert!(status.success(), "{status}");
}

#[test]
fn openclaw_gets_a_path_and_an_entry_and_gives_the_file_back() {
    let claw = plugin("openclaw");
    let home = Home::with(claw);
    let file = home.0.join(".openclaw/openclaw.json");
    assert!(claw.install(&home.0).is_err(), "never set up");
    assert!(!file.exists());

    let text =
        "{\"agents\": {\"list\": []}, \"plugins\": {\"load\": {\"paths\": [\"/mine/plugin\"]}}}";
    fs::write(&file, text).unwrap();
    assert_eq!(claw.status(&home.0), Status::Missing);
    claw.install(&home.0).unwrap();
    assert_eq!(claw.status(&home.0), Status::Installed);
    let folder = home.0.join(".clawd-native/plugins/clawd-native-openclaw");
    assert_eq!(
        read_json(&file)["plugins"],
        json!({
            "load": { "paths": ["/mine/plugin", folder] },
            "entries": { "clawd-native": {
                "enabled": true, "hooks": { "allowConversationAccess": false },
            } },
        })
    );

    // Turned off by hand: it needs a repair, which keeps the rest of the entry.
    let mut root = read_json(&file);
    root["plugins"]["entries"]["clawd-native"]["enabled"] = json!(false);
    fs::write(&file, root.to_string()).unwrap();
    assert_eq!(claw.status(&home.0), Status::Partial);
    claw.install(&home.0).unwrap();
    assert_eq!(claw.status(&home.0), Status::Installed);

    claw.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    assert!(!folder.exists());
    claw.uninstall(&home.0).unwrap();
}

#[test]
fn an_openclaw_file_we_do_not_understand_is_left_alone() {
    let claw = plugin("openclaw");
    let home = Home::with(claw);
    let file = home.0.join(".openclaw/openclaw.json");
    for text in [
        "{ // a comment\n}",
        "{\"$include\": \"./more.json\"}",
        "{\"plugins\": {\"load\": \"x\"}}",
        "{\"plugins\": []}",
    ] {
        fs::write(&file, text).unwrap();
        assert!(claw.install(&home.0).is_err(), "{text}");
        assert_ne!(claw.status(&home.0), Status::Installed, "{text}");
        let _ = claw.uninstall(&home.0);
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
        assert!(!home.0.join(".clawd-native").exists(), "{text}");
    }
}
