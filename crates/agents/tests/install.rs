//! The installers against what the original's installers write (`tools/record-agent-installs.cjs`),
//! and the rules every one keeps: only our entries change, and removing gives the file back.

use agents::install::{self, Command, INTEGRATIONS, Integration, Status};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "clawd-install-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }

    fn with_agent(integration: &Integration) -> Self {
        let home = Self::new();
        fs::create_dir_all(home.0.join(integration.folder)).unwrap();
        home
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cmd(home: &Path, agent: &'static str) -> Command {
    Command {
        node: PathBuf::from("/opt/node/bin/node"),
        script: install::script_path(home),
        agent,
    }
}

/// The recording of the original's installer for an agent, and the file it wrote.
fn recorded(agent: &str) -> (String, String) {
    let (name, file) = match agent {
        "codex" => ("codex", ".codex/hooks.json"),
        "codebuddy" => ("codebuddy", ".codebuddy/settings.json"),
        "copilot-cli" => ("copilot", ".copilot/hooks/hooks.json"),
        "cursor-agent" => ("cursor", ".cursor/hooks.json"),
        "gemini-cli" => ("gemini", ".gemini/settings.json"),
        "grok-build" => ("grok", ".grok/hooks/clawd-on-desk.json"),
        "kimi-cli" => ("kimi", ".kimi/config.toml"),
        "kiro-cli" => ("kiro", ".kiro/agents/clawd.json"),
        "kiro-desktop" => ("kiro-desktop", ".kiro/hooks/clawd-on-desk.json"),
        "qoder" => ("qoder", ".qoder/settings.json"),
        "qoderwork" => ("qoderwork", ".qoderwork/settings.json"),
        "qwen-code" => ("qwen-code", ".qwen/settings.json"),
        "qwenwork" => ("qwenwork", ".QwenWorkCN/settings.json"),
        "reasonix" => ("reasonix", ".reasonix/settings.json"),
        "traecode" => ("traecode", ".trae-cn/hooks.json"),
        "workbuddy" => ("workbuddy", ".workbuddy-ai/settings.json"),
        "zcode" => ("zcode", ".zcode/cli/config.json"),
        "codewhale" => ("codewhale", ".codewhale/config.toml"),
        "antigravity-cli" => ("antigravity", ".gemini/config/hooks.json"),
        "minimax" => ("minimax", ".minimax/plugins/clawd-state/hooks/hooks.json"),
        other => panic!("no recording for {other}"),
    };
    let path = format!("{}/tests/installs/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let recording: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let text = recording["files"][file].as_str().unwrap().to_owned();
    (file.to_owned(), text)
}

/// Commands, names of ours and the app's address are the only differences allowed.
fn normalize(value: &Value) -> Value {
    match value {
        Value::String(text) => {
            let is_command = [
                "<UPSTREAM>",
                "<NODE>",
                "clawd-hooks/codex-hook",
                "/opt/node/bin/node",
            ]
            .iter()
            .any(|mark| text.contains(mark))
                || text.contains(install::SCRIPT_NAME);
            let text = match text.as_str() {
                _ if is_command => "CMD",
                "clawd" | "clawd-native" => "OURS",
                "clawd-on-desk.permission.v1" | "clawd-native.permission.v1" => "OURS-PERMISSION",
                "http://127.0.0.1:23333/permission" | install::PERMISSION_URL => "PERMISSION-URL",
                other => other,
            };
            json!(text)
        }
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(normalize).collect();
            if items.contains(&json!("CMD")) && items.iter().all(Value::is_string) {
                json!("CMD")
            } else {
                Value::Array(items)
            }
        }
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), normalize(v))).collect())
        }
        other => other.clone(),
    }
}

fn normalize_toml(text: &str) -> Vec<String> {
    let text = format!("\n{text}");
    let tables = text.split("\n[").filter(|table| table.contains("command"));
    tables
        .map(|table| {
            let lines = table.lines().map(|line| {
                if line.starts_with("command") {
                    "command = CMD"
                } else if line.starts_with("# managed by") {
                    "# managed"
                } else {
                    line
                }
            });
            lines.collect::<Vec<_>>().join("\n").trim().to_owned()
        })
        .collect()
}

#[test]
fn writes_the_originals_entries() {
    // KiroCrew's installer needs a native module to run: its entries have their own test.
    for integration in INTEGRATIONS.iter().filter(|i| i.agent != "kirocrew") {
        let home = Home::with_agent(integration);
        let cmd = cmd(&home.0, integration.agent);
        assert_eq!(
            integration.install(&home.0, &cmd).unwrap(),
            None,
            "{}",
            integration.agent
        );
        let ours = fs::read_to_string(integration.file_in(&home.0)).unwrap();
        let (_, theirs) = recorded(integration.agent);
        if integration.file.ends_with(".toml") {
            assert_eq!(
                normalize_toml(&ours),
                normalize_toml(&theirs),
                "{}",
                integration.agent
            );
            continue;
        }
        let mut theirs: Value = serde_json::from_str(&theirs).unwrap();
        if integration.agent == "antigravity-cli" {
            // A group of hooks has its owner's name.
            let group = theirs.as_object_mut().unwrap().remove("clawd").unwrap();
            theirs["clawd-native"] = group;
        }
        let ours: Value = serde_json::from_str(&ours).unwrap();
        assert_eq!(
            normalize(&ours),
            normalize(&theirs),
            "{}",
            integration.agent
        );
        assert_eq!(
            integration.status(&home.0, &cmd),
            Status::Installed,
            "{}",
            integration.agent
        );
    }
}

#[test]
fn an_agent_that_is_not_installed_is_left_alone() {
    for integration in INTEGRATIONS {
        let home = Home::new();
        let cmd = cmd(&home.0, integration.agent);
        assert_eq!(integration.status(&home.0, &cmd), Status::NoAgent);
        assert!(integration.install(&home.0, &cmd).is_err());
        assert_eq!(
            fs::read_dir(&home.0).unwrap().count(),
            0,
            "{}",
            integration.agent
        );
    }
}

/// The commands for Windows are written, known again and removed as the others.
#[test]
fn every_agent_works_with_the_paths_of_windows() {
    for node in [r"C:\Program Files\nodejs\node.exe", r"D:\node\node.exe"] {
        for integration in INTEGRATIONS {
            let home = Home::with_agent(integration);
            let cmd = Command {
                node: node.into(),
                script: format!(
                    r"C:\Users\it's me\.clawd-native\hooks\{}",
                    install::SCRIPT_NAME
                )
                .into(),
                agent: integration.agent,
            };
            let name = integration.agent;
            assert_eq!(integration.status(&home.0, &cmd), Status::Missing, "{name}");
            integration.install(&home.0, &cmd).unwrap();
            assert_eq!(
                integration.status(&home.0, &cmd),
                Status::Installed,
                "{name}"
            );
            integration.install(&home.0, &cmd).unwrap();
            assert_eq!(
                integration.status(&home.0, &cmd),
                Status::Installed,
                "{name}"
            );
            integration.uninstall(&home.0).unwrap();
            assert_eq!(integration.status(&home.0, &cmd), Status::Missing, "{name}");
        }
    }
}

/// Runs what the installers wrote, with a script in a folder with a space and a quote.
#[cfg(windows)]
#[test]
fn the_commands_run_in_the_shells_of_windows() {
    use std::os::windows::process::CommandExt;
    use std::process::Command as Run;

    let folder = Home::new();
    let scripts = folder.0.join("it's me");
    fs::create_dir_all(&scripts).unwrap();
    let plain = scripts.to_string_lossy().replace(r"\\?\", "");
    let script = PathBuf::from(plain).join(install::SCRIPT_NAME);
    let echo = "process.stdout.write(JSON.stringify(process.argv.slice(2)))";
    fs::write(&script, echo).unwrap();
    let asked = Run::new("node").args(["-p", "process.execPath"]).output();
    let node = String::from_utf8(asked.unwrap().stdout).unwrap();
    let said = |run: &mut Run| {
        let output = run.output().unwrap();
        let errors = String::from_utf8_lossy(&output.stderr).into_owned();
        (
            String::from_utf8(output.stdout).unwrap().trim().to_owned(),
            errors,
        )
    };
    let in_cmd = |line: &str| said(Run::new("cmd").raw_arg(format!("/d /s /c \"{line}\"")));
    let in_powershell =
        |line: &str| said(Run::new("powershell").args(["-NoProfile", "-Command", line]));
    let command = |agent, node: &str| {
        let (node, script) = (node.into(), script.clone());
        Command {
            node,
            script,
            agent,
        }
    };
    for agent in ["codex", "kirocrew", "kimi-cli", "qoder", "qwen-code"] {
        let line = command(agent, node.trim()).shell("Stop");
        let wanted = json!([agent, "Stop"]).to_string();
        if agent != "codex" {
            assert_eq!(
                in_cmd(&line).0,
                wanted,
                "{agent}: {line} {}",
                in_cmd(&line).1
            );
        }
        // `"node" "script"` is no command there, and KiroCrew has no shell.
        if !["kimi-cli", "kirocrew"].contains(&agent) {
            assert_eq!(in_powershell(&line).0, wanted, "{agent}: {line}");
        }
    }

    // Antigravity waits for an answer, also when Node.js is gone.
    let antigravity = INTEGRATIONS
        .iter()
        .find(|it| it.agent == "antigravity-cli")
        .unwrap();
    for (node, missing) in [(node.trim(), false), (r"C:\gone\node.exe", true)] {
        let home = Home::with_agent(antigravity);
        antigravity
            .install(&home.0, &command("antigravity-cli", node))
            .unwrap();
        let file = home.0.join(recorded("antigravity-cli").0);
        let text = fs::read_to_string(file).unwrap();
        let hooks: Value = serde_json::from_str(&text).unwrap();
        let mut lines = Vec::new();
        commands(&hooks, &mut lines);
        assert!(!lines.is_empty());
        lines.sort();
        lines.dedup();
        for line in lines {
            let answer: Value = serde_json::from_str(&in_cmd(&line).0).unwrap();
            assert_eq!(answer.is_object(), missing, "{answer}");
        }
    }
}

#[cfg(windows)]
fn commands(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            found.extend(map.get("command").and_then(Value::as_str).map(String::from));
            map.values().for_each(|value| commands(value, found));
        }
        Value::Array(list) => list.iter().for_each(|value| commands(value, found)),
        _ => {}
    }
}

#[test]
fn removing_gives_back_a_file_we_made() {
    for integration in INTEGRATIONS.iter().filter(|i| i.agent != "codex") {
        let home = Home::with_agent(integration);
        let cmd = cmd(&home.0, integration.agent);
        integration.install(&home.0, &cmd).unwrap();
        integration.uninstall(&home.0).unwrap();
        assert!(
            !integration.file_in(&home.0).exists(),
            "{}",
            integration.agent
        );
        assert_eq!(
            integration.status(&home.0, &cmd),
            Status::Missing,
            "{}",
            integration.agent
        );
        // Twice is fine.
        integration.uninstall(&home.0).unwrap();
    }
}

#[test]
fn the_users_entries_stay_and_the_file_comes_back() {
    let users = json!({
        "theme": "dark",
        "hooks": {
            "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "my-check" }] }],
        },
    });
    for agent in [
        "gemini-cli",
        "qwen-code",
        "codebuddy",
        "reasonix",
        "cursor-agent",
        "zcode",
    ] {
        let integration = install::find(agent).unwrap();
        let home = Home::with_agent(integration);
        let cmd = cmd(&home.0, agent);
        let path = integration.file_in(&home.0);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut original = users.clone();
        if agent == "zcode" {
            original = json!({ "theme": "dark", "hooks": { "events": users["hooks"].clone() } });
        }
        let text = format!("{}\n", serde_json::to_string_pretty(&original).unwrap());
        fs::write(&path, &text).unwrap();
        integration.install(&home.0, &cmd).unwrap();
        let installed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(installed["theme"], "dark");
        let events = if agent == "zcode" {
            &installed["hooks"]["events"]
        } else {
            &installed["hooks"]
        };
        let first = &events["PreToolUse"][0];
        assert_eq!(
            first["hooks"][0]["command"], "my-check",
            "{agent}: the user's entry first"
        );
        // Installing again changes nothing.
        let before = fs::read(&path).unwrap();
        integration.install(&home.0, &cmd).unwrap();
        assert_eq!(fs::read(&path).unwrap(), before, "{agent}");
        integration.uninstall(&home.0).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text,
            "{agent}: as it was"
        );
    }
}

#[test]
fn a_file_changed_since_is_kept_with_the_change() {
    let integration = install::find("gemini-cli").unwrap();
    let home = Home::with_agent(integration);
    let cmd = cmd(&home.0, "gemini-cli");
    let path = integration.file_in(&home.0);
    fs::write(&path, "{\"theme\": \"dark\"}\n").unwrap();
    integration.install(&home.0, &cmd).unwrap();
    let mut changed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    changed["theme"] = json!("light");
    fs::write(&path, changed.to_string()).unwrap();
    integration.uninstall(&home.0).unwrap();
    let after: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(after, json!({ "theme": "light" }));
    assert!(
        !path
            .with_file_name("settings.json.clawd-native-backup")
            .exists()
    );
}

#[test]
fn an_unreadable_file_is_left_alone() {
    for agent in ["gemini-cli", "kimi-cli"] {
        let integration = install::find(agent).unwrap();
        let home = Home::with_agent(integration);
        let cmd = cmd(&home.0, agent);
        let path = integration.file_in(&home.0);
        let broken: &[u8] = if agent == "kimi-cli" {
            b"\xff\xfe not text"
        } else {
            b"{ not json"
        };
        fs::write(&path, broken).unwrap();
        assert!(
            matches!(integration.status(&home.0, &cmd), Status::Unreadable(_)),
            "{agent}"
        );
        assert!(integration.install(&home.0, &cmd).is_err());
        assert!(integration.uninstall(&home.0).is_err());
        assert_eq!(fs::read(&path).unwrap(), broken);
    }
    let integration = install::find("qoder").unwrap();
    let home = Home::with_agent(integration);
    let path = integration.file_in(&home.0);
    fs::write(&path, r#"{"hooks": {"Stop": "not a list"}}"#).unwrap();
    let cmd = cmd(&home.0, "qoder");
    assert!(matches!(
        integration.status(&home.0, &cmd),
        Status::Unreadable(_)
    ));
    assert!(integration.install(&home.0, &cmd).is_err());
}

#[test]
fn an_old_entry_is_repaired() {
    let integration = install::find("qwen-code").unwrap();
    let home = Home::with_agent(integration);
    let old = Command {
        node: PathBuf::from("/old/node"),
        ..cmd(&home.0, "qwen-code")
    };
    integration.install(&home.0, &old).unwrap();
    let cmd = cmd(&home.0, "qwen-code");
    assert_eq!(integration.status(&home.0, &cmd), Status::Partial);
    integration.install(&home.0, &cmd).unwrap();
    assert_eq!(integration.status(&home.0, &cmd), Status::Installed);
    let text = fs::read_to_string(integration.file_in(&home.0)).unwrap();
    assert!(!text.contains("/old/node"));
}

#[test]
fn toml_keeps_the_users_comments_and_tables() {
    let integration = install::find("kimi-cli").unwrap();
    let home = Home::with_agent(integration);
    let cmd = cmd(&home.0, "kimi-cli");
    let path = integration.file_in(&home.0);
    let text = "# my settings\ndefault_model = \"k2\" # fast\n\n[[hooks]]\nevent = \"Stop\"\ncommand = \"say done\"\n";
    fs::write(&path, text).unwrap();
    integration.install(&home.0, &cmd).unwrap();
    let installed = fs::read_to_string(&path).unwrap();
    assert!(installed.starts_with(text), "{installed}");
    assert_eq!(installed.matches("[[hooks]]").count(), 14);
    assert_eq!(integration.status(&home.0, &cmd), Status::Installed);
    integration.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn kimi_code_has_its_own_folder_and_tells_permissions() {
    let integration = install::find("kimi-cli").unwrap();
    let home = Home::with_agent(integration);
    let cmd = cmd(&home.0, "kimi-cli");
    integration.install(&home.0, &cmd).unwrap();
    assert_eq!(integration.status(&home.0, &cmd), Status::Installed);
    // The new one came after.
    let new = home.0.join(".kimi-code");
    fs::create_dir(&new).unwrap();
    assert_eq!(integration.status(&home.0, &cmd), Status::Partial);
    let text = "[providers]\nname = \"mine\"\n";
    fs::write(new.join("config.toml"), text).unwrap();
    integration.install(&home.0, &cmd).unwrap();
    assert_eq!(integration.status(&home.0, &cmd), Status::Installed);
    let installed = fs::read_to_string(new.join("config.toml")).unwrap();
    assert!(installed.starts_with(text));
    assert_eq!(installed.matches("[[hooks]]").count(), 16);
    for line in installed.split("[[hooks]]").skip(1).flat_map(str::lines) {
        let key = line.split(" = ").next().unwrap();
        assert!(
            ["", "event", "matcher", "command", "timeout"].contains(&key),
            "{line}"
        );
    }
    // Only the new one is left.
    fs::remove_dir_all(home.0.join(".kimi")).unwrap();
    assert!(integration.is_here(&home.0));
    assert_eq!(integration.status(&home.0, &cmd), Status::Installed);
    integration.install(&home.0, &cmd).unwrap();
    integration.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(new.join("config.toml")).unwrap(), text);
}

#[test]
fn codex_turns_its_hooks_feature_on_and_back_off() {
    let integration = install::find("codex").unwrap();
    let home = Home::with_agent(integration);
    let cmd = cmd(&home.0, "codex");
    let config = home.0.join(".codex/config.toml");
    let text = "# keep me\nmodel = \"gpt-5\"\n\n[features]\nweb = true\n";
    fs::write(&config, text).unwrap();
    integration.install(&home.0, &cmd).unwrap();
    assert_eq!(
        fs::read_to_string(&config).unwrap(),
        "# keep me\nmodel = \"gpt-5\"\n\n[features]\nhooks = true\nweb = true\n"
    );
    assert_eq!(integration.status(&home.0, &cmd), Status::Installed);
    integration.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    assert!(!home.0.join(".codex/hooks.json").exists());
}

#[test]
fn codex_asks_before_turning_on_what_the_user_turned_off() {
    let integration = install::find("codex").unwrap();
    let home = Home::with_agent(integration);
    let cmd = cmd(&home.0, "codex");
    let config = home.0.join(".codex/config.toml");
    let text = "[features]\nhooks = false\n";
    fs::write(&config, text).unwrap();
    let warning = integration.install(&home.0, &cmd).unwrap();
    assert!(warning.unwrap().contains("hooks = false"));
    assert_eq!(fs::read_to_string(&config).unwrap(), text);
    assert_eq!(integration.status(&home.0, &cmd), Status::Partial);
}

#[test]
fn codex_feature_rules() {
    use agents::codex::with_feature;
    assert_eq!(with_feature("").unwrap(), "[features]\nhooks = true\n");
    assert_eq!(
        with_feature("a = 1\n").unwrap(),
        "a = 1\n\n[features]\nhooks = true\n"
    );
    assert_eq!(
        with_feature("[features]\ncodex_hooks = true\n").unwrap(),
        "[features]\nhooks = true\n"
    );
    assert!(with_feature("[features]\ncodex_hooks = false\n").is_err());
    assert!(with_feature("[features]\nhooks = \"yes\"\n").is_err());
    // A key of another table is not the feature.
    assert_eq!(
        with_feature("[other]\nhooks = false\n").unwrap(),
        "[other]\nhooks = false\n\n[features]\nhooks = true\n"
    );
    assert_eq!(
        with_feature("[features]\r\nx = 1\r\n").unwrap(),
        "[features]\r\nhooks = true\r\nx = 1\r\n"
    );
    let elsewhere = if cfg!(windows) {
        "D:/codex"
    } else {
        "/elsewhere/codex"
    };
    let codex_home = agents::codex::folder(Some(elsewhere.into()), Path::new("/home/u"));
    assert_eq!(codex_home, PathBuf::from(elsewhere));
    let relative = agents::codex::folder(Some("codex".into()), Path::new("/home/u"));
    assert_eq!(relative, PathBuf::from("/home/u/.codex"));
}

#[test]
fn every_installed_event_is_one_the_hook_knows() {
    let hook = include_str!("../../../hooks/clawd-native-agent-hook.js");
    for integration in INTEGRATIONS {
        let home = Home::with_agent(integration);
        let cmd = cmd(&home.0, integration.agent);
        integration.install(&home.0, &cmd).unwrap();
        let text = fs::read_to_string(integration.file_in(&home.0)).unwrap();
        // Every command ends with `'<agent>' '<event>'`.
        let quoted_agent = format!("'{}' '", integration.agent);
        for piece in text.split(&quoted_agent).skip(1) {
            let event = piece.split('\'').next().unwrap();
            assert!(
                hook.contains(&format!("{event}:")) || hook.contains(&format!("\"{event}\":")),
                "{} {event}",
                integration.agent
            );
        }
    }
}

#[test]
fn a_minimax_plugin_folder_that_is_not_ours_stays() {
    let minimax = install::find("minimax").unwrap();
    let home = Home::with_agent(minimax);
    let cmd = cmd(&home.0, "minimax");
    let plugin = home.0.join(".minimax/plugins/clawd-native");
    fs::create_dir_all(&plugin).unwrap();
    fs::write(plugin.join("mine.txt"), "mine").unwrap();
    assert!(minimax.install(&home.0, &cmd).is_err());
    minimax.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_dir(&plugin).unwrap().count(), 1);
    fs::remove_file(plugin.join("mine.txt")).unwrap();

    // An empty one is nobody's.
    minimax.install(&home.0, &cmd).unwrap();
    fs::write(plugin.join("hooks/hooks.json"), "{}").unwrap();
    assert_eq!(minimax.status(&home.0, &cmd), Status::Partial);
    minimax.install(&home.0, &cmd).unwrap();
    assert_eq!(minimax.status(&home.0, &cmd), Status::Installed);
    minimax.uninstall(&home.0).unwrap();
    assert!(!plugin.exists());
}

#[test]
fn kirocrew_keeps_the_owners_list_and_waits_for_its_gateway() {
    let crew = install::find("kirocrew").unwrap();
    let home = Home::with_agent(crew);
    let cmd = cmd(&home.0, "kirocrew");
    let (file, lock) = (
        crew.file_in(&home.0),
        home.0.join(".kiro/crew/gateway.lock"),
    );
    let text = "{\"hooks\": [{\"id\": \"1\", \"event\": \"Stop\", \"command\": \"say done\"}], \"other\": 1}";
    fs::write(&file, text).unwrap();

    fs::write(&lock, std::process::id().to_string()).unwrap();
    assert!(
        crew.install(&home.0, &cmd).is_err(),
        "it would be written over"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), text);

    // A gateway that ended leaves its number there.
    fs::write(&lock, "2147483646").unwrap();
    crew.install(&home.0, &cmd).unwrap();
    assert_eq!(fs::read_to_string(&lock).unwrap(), "2147483646");
    let mut root: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(root["hooks"].as_array().unwrap().len(), 5);
    // As `makeHookEntry` of the original.
    let mut entry = root["hooks"][1].clone();
    let own = ["id", "name", "command"].map(|key| entry.as_object_mut().unwrap().remove(key));
    assert!(own.iter().all(Option::is_some));
    assert_eq!(
        entry,
        json!({ "event": "AgentSpawn", "matcher": "", "matcher_mode": "glob", "skills": [], "timeout": 5, "enabled": true })
    );

    // One turned off stays off when it is repaired.
    root["hooks"][2]["enabled"] = json!(false);
    root["hooks"][2]["command"] = json!(format!("'/old/node' '{}'", install::SCRIPT_NAME));
    fs::write(&file, root.to_string()).unwrap();
    assert_eq!(crew.status(&home.0, &cmd), Status::Partial);
    crew.install(&home.0, &cmd).unwrap();
    assert_eq!(crew.status(&home.0, &cmd), Status::Installed);
    let root: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(root["hooks"][2]["enabled"], false);

    crew.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn copilot_does_not_answer_beside_a_permission_hook_of_the_users() {
    let integration = install::find("copilot-cli").unwrap();
    let theirs =
        json!({ "hooks": { "permissionRequest": [{ "type": "command", "bash": "audit" }] } });
    for file in ["hooks/audit.json", "settings.json", "hooks/hooks.json"] {
        let home = Home::with_agent(integration);
        let cmd = cmd(&home.0, "copilot-cli");
        integration.install(&home.0, &cmd).unwrap();
        let hooks = integration.file_in(&home.0);
        let asks = || -> Vec<Value> {
            let root: Value = serde_json::from_str(&fs::read_to_string(&hooks).unwrap()).unwrap();
            let list = root["hooks"]["permissionRequest"].as_array().cloned();
            list.unwrap_or_default()
        };
        assert_eq!(asks().len(), 1);
        let path = home.0.join(".copilot").join(file);
        if path == hooks {
            let mut root: Value =
                serde_json::from_str(&fs::read_to_string(&hooks).unwrap()).unwrap();
            let list = root["hooks"]["permissionRequest"].as_array_mut().unwrap();
            list.push(theirs["hooks"]["permissionRequest"][0].clone());
            fs::write(&path, root.to_string()).unwrap();
        } else {
            fs::write(&path, theirs.to_string()).unwrap();
        }
        assert_eq!(integration.status(&home.0, &cmd), Status::Partial, "{file}");
        integration.install(&home.0, &cmd).unwrap();
        assert_eq!(
            integration.status(&home.0, &cmd),
            Status::Installed,
            "{file}"
        );
        assert!(asks().iter().all(|hook| hook["bash"] == "audit"), "{file}");
    }
}

#[test]
fn antigravitys_status_line_takes_only_an_empty_place() {
    let home = Home::new();
    let integration = (INTEGRATIONS.iter())
        .find(|i| i.agent == "antigravity-cli")
        .unwrap();
    let cmd = cmd(&home.0, "antigravity-cli");
    fs::create_dir_all(home.0.join(".gemini/config")).unwrap();
    let settings = agents::antigravity::settings_path(&home.0);
    let line = || -> Value {
        let text = fs::read_to_string(&settings).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["statusLine"].clone()
    };
    // Not made where Antigravity has none.
    integration.install(&home.0, &cmd).unwrap();
    assert!(!settings.exists());

    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let before = "{ \"theme\": \"dark\" }";
    fs::write(&settings, before).unwrap();
    integration.install(&home.0, &cmd).unwrap();
    let ours = line()["command"].as_str().unwrap().to_owned();
    assert!(ours.contains("clawd-native-antigravity-line.js"));
    integration.install(&home.0, &cmd).unwrap();
    integration.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&settings).unwrap(), before);

    let own = r#"{"statusLine":{"type":"","command":"mine"}}"#;
    fs::write(&settings, own).unwrap();
    integration.install(&home.0, &cmd).unwrap();
    integration.uninstall(&home.0).unwrap();
    assert_eq!(fs::read_to_string(&settings).unwrap(), own);
}
