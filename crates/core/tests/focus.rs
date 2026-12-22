//! Bringing a session's terminal to the front, as the original does on macOS.
//! The cases come from `tools/record-focus.cjs`, which runs the original with a fake system.

use clawd_core::focus::{
    Command, Gate, Output, Pane, Submit, SupersetHome, Target, bundle_of, cmux_panel, cmux_tab,
    editor_tab, first_tty, ghostty_tab, herdr_pane, iterm_tab, orca_pane, raise,
    superset_workspace, tmux_client, tmux_pane, tmux_socket, tmux_socket_from_env,
};
use serde_json::{Value, json};
use std::collections::HashMap;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/focus_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn bundles_match_the_original() {
    for case in cases()["bundles"].as_array().unwrap() {
        let comm = case["comm"].as_str().unwrap();
        assert_eq!(bundle_of(comm), case["bundle"].as_str(), "{comm:?}");
    }
}

#[test]
fn ttys_match_the_original() {
    for case in cases()["ttys"].as_array().unwrap() {
        let ps = case["ps"].as_str().unwrap();
        assert_eq!(first_tty(ps), case["tty"].as_str(), "{ps:?}");
    }
}

#[test]
fn tmux_names_match_the_original() {
    let cases = cases();
    for case in cases["requests"].as_array().unwrap() {
        if let Some(socket) = case.get("tmuxSocket") {
            let got = socket.as_str().and_then(tmux_socket);
            assert_eq!(got.as_deref(), case["got"].as_str(), "{socket}");
        }
        if let Some(client) = case.get("tmuxClient") {
            let got = client.as_str().and_then(tmux_client);
            assert_eq!(got.as_deref(), case["got"].as_str(), "{client}");
        }
    }
    for case in cases["env"].as_array().unwrap() {
        let tmux = case["tmux"].as_str().unwrap();
        let got = tmux_socket_from_env(tmux);
        assert_eq!(got.as_deref(), case["socket"].as_str(), "{tmux:?}");
    }
}

/// A fake system that answers as the recorder's did, and writes down what was run.
struct Fake<'a> {
    scene: &'a Value,
    calls: Vec<Value>,
}

impl Fake<'_> {
    fn run(&mut self, command: &Command) -> Output {
        let args: Vec<&str> = command.args.iter().map(String::as_str).collect();
        self.calls.push(json!({
            "cmd": command.program,
            "args": args,
            "timeout": command.timeout_ms,
        }));
        let scene = self.scene;
        let pids = || -> Vec<String> {
            let at = args.iter().position(|arg| *arg == "-p").unwrap();
            args[at + 1].split(',').map(str::to_owned).collect()
        };
        let lookup = |table: &str, pid: &str| scene[table][pid].as_str().map(str::to_owned);
        let ok = |stdout: String| Output { ok: true, stdout };
        match (command.program.as_str(), args.as_slice()) {
            ("ps", ["-o", "pid=,comm=", ..]) => ok(pids()
                .iter()
                .filter_map(|pid| Some(format!("{pid} {}\n", lookup("comm", pid)?)))
                .collect()),
            ("ps", ["-o", "pid=,tty=", ..]) => ok(pids()
                .iter()
                .map(|pid| format!("{pid} {}\n", lookup("tty", pid).unwrap_or("??".into())))
                .collect()),
            ("ps", ["-o", "comm=", ..]) => ok(pids()
                .iter()
                .map(|pid| format!("{}\n", lookup("comm", pid).unwrap_or_default()))
                .collect()),
            ("/usr/bin/open", _) if scene["openFails"] == true => Output {
                ok: false,
                stdout: String::new(),
            },
            ("/usr/bin/tmux", [.., "list-panes", _, _, _]) => {
                ok(scene["panes"].as_str().unwrap_or_default().into())
            }
            ("osascript", _) => ok(scene["osascript"].as_str().unwrap_or_default().into()),
            _ => ok(String::new()),
        }
    }
}

fn target(scene: &Value) -> Option<Target> {
    let source = u32::try_from(scene["source"].as_u64()?).ok()?;
    let chain = scene["chain"].as_array().unwrap();
    let chain = chain
        .iter()
        .filter_map(|pid| u32::try_from(pid.as_i64()?).ok());
    Some(Target::new(
        source,
        chain.collect(),
        scene["tmuxSocket"].as_str().and_then(tmux_socket),
        scene["tmuxClient"].as_str().and_then(tmux_client),
    ))
}

/// Which of the original's three parts made a call: the raise, the iTerm tab or the tmux pane.
fn part(call: &Value) -> &'static str {
    let args = call["args"].to_string();
    match call["cmd"].as_str().unwrap() {
        "/usr/bin/open" => "raise",
        "/usr/bin/tmux" => "tmux",
        "osascript" if args.contains("System Events") => "raise",
        "osascript" => "iterm",
        _ if args.contains("tty=") => "iterm",
        _ if call["timeout"] == 1000 => "raise",
        _ => "tmux",
    }
}

#[test]
fn scenes_match_the_original() {
    let cases = cases();
    let mut checked = 0;
    for case in cases["scenes"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let scene = &case["scene"];
        let Some(target) = target(scene) else {
            assert_eq!(case["reason"], "no-source-pid", "{name}");
            continue;
        };
        let mut fake = Fake {
            scene,
            calls: Vec::new(),
        };
        raise(&target, &mut |command| fake.run(command));
        iterm_tab(&target, &mut |command| fake.run(command));
        tmux_pane(&target, "/usr/bin/tmux", &mut |command| fake.run(command));
        // Not compared: the original's one-column `ps` that asks whether the source is iTerm2.
        let ours: Vec<&Value> = fake
            .calls
            .iter()
            .filter(|call| call["args"][1] != "comm=")
            .collect();
        for which in ["raise", "iterm", "tmux"] {
            let want: Vec<&Value> = case["calls"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|call| part(call) == which)
                .collect();
            let mut got: Vec<&Value> = ours.iter().copied().filter(|c| part(c) == which).collect();
            if name == "iterm with quotes in tty" && which == "iterm" {
                // Different on purpose: the original puts any tty into its script; this refuses
                // one that is not a plain device name.
                assert!(got.iter().all(|call| call["cmd"] != "osascript"), "{name}");
                got.retain(|call| call["cmd"] != "osascript");
                let want: Vec<&Value> = want
                    .into_iter()
                    .filter(|c| c["cmd"] != "osascript")
                    .collect();
                assert_eq!(got, want, "{name} {which}");
                continue;
            }
            assert_eq!(got, want, "{name} {which}");
        }
        checked += 1;
    }
    assert_eq!(checked, 18);
}

#[test]
fn tabs_and_panes_match_the_original() {
    let cases = cases();
    let panes = cases["panes"].as_array().unwrap();
    for case in panes {
        let name = case["name"].as_str().unwrap();
        let scene = &case["scene"];
        let text = |key: &str| scene[key].as_str();
        let mut target = target(scene).unwrap();
        target.cwd = text("cwd").map(str::to_owned);
        target.pane = (text("orca").and_then(Pane::orca))
            .or_else(|| Pane::herdr(text("herdr")?, text("socket")))
            .or_else(|| Pane::cmux(text("terminal")?, text("socket")));
        let folders: Vec<String> = target.cwd.iter().cloned().collect();
        let homes: Vec<SupersetHome> = (scene["superset"].as_array().into_iter().flatten())
            .map(|folder| SupersetHome {
                folder: folder.as_str().unwrap().into(),
                database: format!("~/{}/local.db", folder.as_str().unwrap()),
            })
            .collect();
        let session = json!({ "windows": [{}, { "tabManager": { "workspaces": [
            { "workspaceId": "W1", "panels": [{ "ttyName": "ttys001", "id": "P1" }] },
            { "workspaceId": "W2", "panels": [{ "ttyName": "ttys003", "id": "P\"2" }] },
        ] } }] });
        let mut calls = Vec::new();
        let mut run = |command: &Command| {
            let line = format!("{} {}", command.program, command.args.join(" "));
            let mut fake = Fake {
                scene,
                calls: Vec::new(),
            };
            let out = fake.run(command);
            let mut call = fake.calls.remove(0);
            if !command.env.is_empty() {
                let env = command.env.iter().cloned().map(|(k, v)| (k, json!(v)));
                call["env"] = Value::Object(env.collect());
            }
            if command.program != "ps" {
                calls.push(call);
            }
            let said =
                |list: &Value| -> Vec<Value> { list.as_array().cloned().unwrap_or_default() };
            if said(&scene["fails"])
                .iter()
                .any(|words| line.contains(words.as_str().unwrap()))
            {
                return Output::default();
            }
            let replies = said(&scene["replies"]);
            let reply = replies
                .iter()
                .find(|reply| line.contains(reply[0].as_str().unwrap()));
            reply.map_or(out, |reply| Output {
                ok: true,
                stdout: reply[1].as_str().unwrap().into(),
            })
        };
        ghostty_tab(&target, &folders, &mut run);
        cmux_tab(
            &target,
            &mut |tty| cmux_panel(&session.to_string(), tty),
            &mut run,
        );
        orca_pane(
            &target,
            "orca",
            &["/Applications/Orca.app".into()],
            &mut run,
        );
        herdr_pane(&target, "herdr", &mut run);
        superset_workspace(&target, &folders, &homes, &mut run);
        let mut want = case["calls"].as_array().unwrap().clone();
        for call in &mut want {
            if let Some(env) = call.get_mut("env").and_then(Value::as_object_mut) {
                // Left by the terminal the recorder ran in; only cmux's program must not see it.
                env.remove("CMUX_LEFT");
            }
        }
        assert_eq!(json!(calls), json!(want), "{name}");
    }
    assert_eq!(panes.len(), 19);
}

#[test]
fn panes_are_checked() {
    assert_eq!(Pane::orca(" t-1:l_2 "), Some(Pane::Orca("t-1:l_2".into())));
    for bad in ["", "a", ":", "a:", "a:b:c", "a b:c", "a:b;rm"] {
        assert_eq!(Pane::orca(bad), None, "{bad:?}");
    }
    assert_eq!(Pane::herdr("-w5:p4", None), None);
    let herdr = Pane::herdr("w5:p4", Some("relative.sock"));
    assert_eq!(
        herdr,
        Some(Pane::Herdr {
            id: "w5:p4".into(),
            socket: None
        })
    );
    let terminal = format!("term_{}", "0f".repeat(16));
    assert!(Pane::cmux(&terminal, None).is_some());
    assert_eq!(Pane::cmux(&terminal.to_uppercase(), None), None);
    assert_eq!(Pane::cmux("term_12", None), None);
}

#[test]
fn an_editor_is_asked_for_its_tab_only_when_it_is_the_terminal() {
    let asked = |program: &str| {
        let scene = json!({ "comm": { "9": program } });
        let mut fake = Fake {
            scene: &scene,
            calls: Vec::new(),
        };
        let target = Target::new(9, vec![1, 5, 9], None, None);
        editor_tab(&target, &mut |command| fake.run(command));
        fake.calls.pop().filter(|call| call["cmd"] != "ps")
    };
    let code = "/Applications/Visual Studio Code.app/Contents/MacOS/Electron";
    let call = asked(code).unwrap();
    let args = call["args"].to_string();
    assert!(args.contains(r#"{\"pids\":[1,5,9]}"#), "{args}");
    assert!(args.contains("http://127.0.0.1:[23456-23460]/focus-tab"));
    assert!(asked("/Applications/Cursor.app/Contents/MacOS/Cursor").is_some());
    assert!(asked("/Applications/iTerm.app/Contents/MacOS/iTerm2").is_none());
}

#[test]
fn scripts_wait_for_their_tab() {
    let scene = json!({
        "source": 4242, "chain": [30713, 4242],
        "comm": { "4242": "/Applications/iTerm.app/Contents/MacOS/iTerm2" },
        "tty": { "30713": "ttys003" },
    });
    let target = target(&scene).unwrap();
    let mut delays = Vec::new();
    iterm_tab(&target, &mut |command| {
        delays.push((command.program.clone(), command.delay_ms));
        Fake {
            scene: &scene,
            calls: Vec::new(),
        }
        .run(command)
    });
    // The original waits 400 ms before switching the tab, so that the raise lands first.
    assert_eq!(delays.last(), Some(&("osascript".into(), 400)));
}

#[test]
fn throttle_matches_the_original() {
    for case in cases()["throttles"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let mut gate = Gate::default();
        let mut started: Vec<(u64, String)> = Vec::new();
        let start = |at: u64, item: Option<String>, started: &mut Vec<(u64, String)>| {
            if let Some(item) = item {
                started.push((at, item));
            }
        };
        for step in case["steps"].as_array().unwrap() {
            let at = step["at"].as_u64().unwrap();
            // The original's cooldown timer, had it fired before this step.
            if let Some(wake) = gate.wake_at().filter(|wake| *wake <= at) {
                start(wake, gate.due(wake), &mut started);
            }
            if step["finish"] == true {
                start(at, gate.finished(at), &mut started);
                continue;
            }
            let session = step["session"].as_str().unwrap();
            let key = format!("claude-code|{session}");
            let got = match gate.request(&key, session.to_owned(), at) {
                Submit::Run(item) => {
                    start(at, Some(item), &mut started);
                    "submitted"
                }
                Submit::Queued => "queued",
                Submit::Dropped => "dropped-duplicate",
            };
            assert_eq!(got, step["reason"], "{name} at {at}");
        }
        let opened: Vec<u64> = case["opened"]
            .as_array()
            .unwrap()
            .iter()
            .map(|open| open["at"].as_u64().unwrap())
            .collect();
        let ours: Vec<u64> = started.iter().map(|(at, _)| *at).collect();
        assert_eq!(ours, opened, "{name}");
    }
}

#[test]
fn queued_request_runs_after_the_cooldown() {
    let mut gate = Gate::default();
    assert!(matches!(gate.request("a", 1, 0), Submit::Run(1)));
    assert_eq!(gate.finished(10), None);
    assert!(matches!(gate.request("b", 2, 500), Submit::Queued));
    assert!(matches!(gate.request("c", 3, 600), Submit::Queued));
    // Only the newest waits, and only until the cooldown ends.
    assert_eq!(gate.wake_at(), Some(1500));
    assert_eq!(gate.due(1499), None);
    assert_eq!(gate.due(1500), Some(3));
    assert_eq!(gate.wake_at(), None);
    assert!(matches!(gate.request("c", 4, 1600), Submit::Dropped));
}

#[test]
fn chains_are_cleaned() {
    let target = Target::new(5, vec![0, 1, 2, 2, 5, 3], None, None);
    assert_eq!(target.chain(), [1, 2, 5, 3]);
    let mut seen = HashMap::new();
    raise(&target, &mut |command| {
        seen.insert(command.program.clone(), command.args.clone());
        Output {
            ok: true,
            stdout: String::new(),
        }
    });
    // The source first, then the next two in the chain.
    assert_eq!(seen["ps"], ["-o", "pid=,comm=", "-p", "5,1,2"]);
}

#[test]
fn tmux_clients_are_read() {
    use clawd_core::focus::tmux_clients;
    let out = "4321\t/dev/ttys004\n1\t/dev/ttys001\nx\t/dev/ttys002\n77\t-bad\n88\n";
    assert_eq!(
        tmux_clients(out),
        [(4321, Some("/dev/ttys004".into())), (77, None), (88, None)]
    );
}
