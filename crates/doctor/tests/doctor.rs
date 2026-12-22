//! Doctor against the original's rules (`tools/record-doctor.cjs`), in temporary folders only.

use agents::install::{self, Command};
use doctor::codex::{self, Found, Trust};
use doctor::{Check, Fix, Input, Level, Server};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

fn cases() -> Value {
    serde_json::from_str(include_str!("cases.json")).unwrap()
}

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "clawd-doctor-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(fs::canonicalize(path).unwrap())
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_verdict_follows_the_original() {
    for case in cases()["overall"].as_array().unwrap() {
        let checks: Vec<Check> = case["levels"]
            .as_array()
            .unwrap()
            .iter()
            .map(|level| Check {
                id: "x",
                level: match level.as_str() {
                    Some("info") => Level::Info,
                    Some("warning") => Level::Warning,
                    Some("critical") => Level::Critical,
                    _ => Level::Pass,
                },
                detail: String::new(),
                hint: None,
                fixes: vec![],
            })
            .collect();
        let overall = doctor::overall(&checks);
        let wanted = &case["overall"];
        let status = if overall.level == Level::Pass {
            "pass"
        } else {
            overall.level.name()
        };
        assert_eq!(status, wanted["status"], "{case}");
        assert_eq!(
            overall.issues as u64,
            wanted["issueCount"].as_u64().unwrap(),
            "{case}"
        );
    }
}

#[test]
fn reads_the_codex_feature_as_the_original() {
    for case in cases()["features"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let (found, detail) = codex::feature(text);
        let value = match found {
            Found::Enabled => "enabled",
            Found::Disabled => "disabled",
            Found::Uncertain => "uncertain",
        };
        assert_eq!(value, case["result"]["value"], "{text:?}");
        assert_eq!(
            detail,
            case["result"]["detail"].as_str().unwrap(),
            "{text:?}"
        );
    }
}

#[test]
fn hashes_hooks_as_codex() {
    let cases = cases();
    let settings = &cases["settings"];
    for case in cases["hashes"].as_array().unwrap() {
        let event = case["event"].as_str().unwrap();
        let group = &settings["hooks"][event][case["entry"].as_u64().unwrap() as usize];
        let hook = &group["hooks"][case["hook"].as_u64().unwrap() as usize];
        assert_eq!(
            codex::hook_hash(event, group, hook).as_deref(),
            case["hash"].as_str(),
            "{event}"
        );
    }
}

#[test]
fn reads_codex_trust_as_the_original() {
    let cases = cases();
    let path = cases["hooks_path"].as_str().unwrap();
    for case in cases["trust"].as_array().unwrap() {
        let settings = case.get("settings").unwrap_or(&cases["settings"]);
        let trust = codex::trust(case["text"].as_str().unwrap(), settings, path);
        let value = match &trust {
            Trust::Trusted { .. } => "trusted",
            Trust::NeedsReview { .. } => "needs-review",
            Trust::Uncertain => "uncertain",
        };
        assert_eq!(value, case["result"]["value"], "{}", case["name"]);
        assert_eq!(
            trust.detail(false),
            case["result"]["detail"].as_str().unwrap(),
            "{}",
            case["name"]
        );
    }
}

/// With `CODEX_HOME` set, Codex's folder would be the user's own: those tests are skipped.
fn codex_home_set() -> bool {
    std::env::var_os("CODEX_HOME").is_some()
}

fn input<'a>(home: &'a Home, settings: &'a Map<String, Value>, node: Option<PathBuf>) -> Input<'a> {
    Input {
        home: &home.0,
        settings,
        settings_unreadable: false,
        server: Server {
            port: Some(23433),
            runtime_port: Some(23433),
            runtime_owner_alive: true,
        },
        node,
        do_not_disturb: false,
        theme_problem: None,
        computers: Vec::new(),
        feishu: doctor::Feishu::Off,
        portuguese: false,
    }
}

#[test]
fn a_problem_of_codex_is_told_once() {
    let told = |problem, before, may| doctor::tell_once(problem, before, may);
    assert_eq!(
        told(Some("needs-review"), "", true),
        (true, "needs-review".into())
    );
    assert!(!told(Some("needs-review"), "needs-review", true).0);
    assert!(told(Some("broken-path"), "needs-review", true).0);
    // Turned off, it is kept for later.
    assert_eq!(
        told(Some("needs-review"), "", false),
        (false, String::new())
    );
    assert_eq!(told(None, "needs-review", false), (false, String::new()));
}

#[test]
fn the_connection_test_says_what_came() {
    use doctor::connection::{Heard, codex_wrote, evaluate};
    let heard = |agent: &str, followed| Heard {
        agent: agent.into(),
        followed,
    };
    let status = |heard: &[Heard], wrote, problem| evaluate(heard, wrote, problem, false).status;
    let both = [heard("codex", false), heard("claude-code", true)];
    let outcome = evaluate(&both, true, None, false);
    assert!(outcome.is_well && outcome.detail.contains("1 accepted event: claude-code"));
    assert_eq!(status(&both[..1], true, None), "http-dropped");
    let review = Some("needs-review-optional");
    assert_eq!(status(&[], true, review), "hooks-need-review");
    assert_eq!(status(&[], true, Some("broken-path")), "http-blocked");
    assert_eq!(status(&[], false, review), "no-activity");

    let home = Home::new();
    let folder = home.0.join(".codex/sessions/2026/12/22");
    fs::create_dir_all(&folder).unwrap();
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
    assert!(!codex_wrote(&home.0, before));
    fs::write(folder.join("rollout-a.jsonl"), "{}").unwrap();
    assert!(codex_wrote(&home.0, before));
    assert!(!codex_wrote(
        &home.0,
        before + std::time::Duration::from_secs(60)
    ));
}

#[test]
fn all_well_is_a_pass() {
    if codex_home_set() {
        return;
    }
    let home = Home::new();
    let settings = Map::new();
    let report = doctor::run(&input(&home, &settings, None));
    assert_eq!(report.overall().level, Level::Pass, "{}", report.text());
    assert!(report.text().contains("No agent is connected"));
}

#[test]
fn finds_a_broken_agent_and_offers_its_repair() {
    if codex_home_set() {
        return;
    }
    let home = Home::new();
    let node = home.0.join("node");
    fs::write(&node, "").unwrap();
    let gemini = install::find("gemini-cli").unwrap();
    fs::create_dir_all(home.0.join(gemini.folder)).unwrap();
    let cmd = Command {
        node: node.clone(),
        script: install::script_path(&home.0),
        agent: "gemini-cli",
    };
    gemini.install(&home.0, &cmd).unwrap();
    let settings = Map::new();
    let report = doctor::run(&input(&home, &settings, Some(node.clone())));
    assert_eq!(report.overall().level, Level::Pass, "{}", report.text());

    // An entry from an older place.
    let file = gemini.file_in(&home.0);
    // As JSON writes them: a path of Windows has `\\`.
    let written = |path: &std::path::Path| {
        let text = Value::from(path.to_string_lossy()).to_string();
        text.trim_matches('"').to_owned()
    };
    let (path, old) = (written(&node), written(&home.0.join("old-node")));
    let text = fs::read_to_string(&file).unwrap().replacen(&path, &old, 1);
    fs::write(&file, text).unwrap();
    let report = doctor::run(&input(&home, &settings, Some(node.clone())));
    let check = &report.checks[2];
    assert_eq!(check.level, Level::Warning, "{}", report.text());
    assert_eq!(check.fixes, [Fix::Repair("gemini-cli".into())]);

    // Without Node.js no hook runs.
    let report = doctor::run(&input(&home, &settings, None));
    assert_eq!(report.overall().level, Level::Critical);
}

#[test]
fn codex_hooks_that_codex_does_not_trust_need_review() {
    if codex_home_set() {
        return;
    }
    let home = Home::new();
    let node = home.0.join("node");
    fs::write(&node, "").unwrap();
    fs::create_dir_all(home.0.join(".codex")).unwrap();
    let codex = install::find("codex").unwrap();
    let cmd = Command {
        node: node.clone(),
        script: install::script_path(&home.0),
        agent: "codex",
    };
    codex.install(&home.0, &cmd).unwrap();
    let settings = Map::new();
    let report = doctor::run(&input(&home, &settings, Some(node)));
    let check = &report.checks[2];
    assert_eq!(check.level, Level::Warning, "{}", report.text());
    assert!(
        check.detail.contains("need Codex /hooks review"),
        "{}",
        check.detail
    );
}

#[test]
fn the_address_and_the_bubbles() {
    if codex_home_set() {
        return;
    }
    let home = Home::new();
    let mut settings = Map::new();
    let mut gone = input(&home, &settings, None);
    gone.server.port = None;
    let report = doctor::run(&gone);
    assert_eq!(report.checks[1].level, Level::Critical);
    assert_eq!(report.checks[1].fixes, [Fix::RestartApp]);

    let mut stale = input(&home, &settings, None);
    stale.server.runtime_owner_alive = false;
    assert_eq!(doctor::run(&stale).checks[1].level, Level::Warning);

    let mut quiet = input(&home, &settings, None);
    quiet.do_not_disturb = true;
    assert_eq!(doctor::run(&quiet).checks[3].level, Level::Info);

    settings.insert("permissionBubblesEnabled".into(), json!(false));
    let report = doctor::run(&input(&home, &settings, None));
    assert_eq!(report.checks[3].level, Level::Warning);
    assert_eq!(report.checks[3].fixes, [Fix::TurnOnPermissionBubbles]);
}

#[test]
fn the_theme_and_the_computers_are_checked() {
    let home = Home::new();
    let settings = Map::new();
    let mut input = input(&home, &settings, None);
    let level = |input: &Input, id: &str| {
        let report = doctor::run(input);
        let found = report.checks.into_iter().find(|check| check.id == id);
        found.map(|check| check.level)
    };
    assert_eq!(level(&input, "theme-health"), Some(Level::Pass));
    assert_eq!(level(&input, "remote-ssh"), None);
    input.theme_problem = Some("gone".into());
    input.computers = vec![("Work".into(), "Connected".into(), false)];
    assert_eq!(level(&input, "theme-health"), Some(Level::Warning));
    assert_eq!(level(&input, "remote-ssh"), Some(Level::Pass));
    input
        .computers
        .push(("Lab".into(), "No answer".into(), true));
    assert_eq!(level(&input, "remote-ssh"), Some(Level::Warning));
}

/// Every sentence has its Portuguese: none of the English ones is left.
#[test]
fn it_speaks_portuguese() {
    let home = Home::new();
    let mut settings = Map::new();
    settings.insert("hideBubbles".into(), true.into());
    let texts = |portuguese| {
        let mut texts = Vec::new();
        for broken in [false, true] {
            let mut input = input(&home, &settings, None);
            input.portuguese = portuguese;
            input.do_not_disturb = true;
            input.computers = vec![("box".into(), "?".into(), true)];
            if broken {
                input.settings_unreadable = true;
                input.server.runtime_port = None;
                input.server.runtime_owner_alive = false;
                input.theme_problem = Some("?".into());
                input.feishu = doctor::Feishu::Broken("?".into());
            }
            for check in doctor::run(&input).checks {
                texts.push((check.id, check.detail));
                texts.extend(check.hint.map(|hint| (check.id, hint)));
            }
        }
        texts
    };
    let (english, other) = (texts(false), texts(true));
    assert_eq!(english.len(), other.len());
    // What the caller gives is already in the owner's language.
    let given = ["?", "box: ?"];
    for (a, b) in english.iter().zip(&other) {
        assert!(a.1 != b.1 || given.contains(&a.1.as_str()), "{a:?}");
    }
}
