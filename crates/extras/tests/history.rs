//! Session history against the original (`tools/record-history.cjs`).

mod common;

use common::{assert_same, cases, temp};
use extras::history::{self, Body, Profile};
use serde_json::{Value, json};

fn body(value: &Value) -> Body<'_> {
    let s = |k: &str| value[k].as_str();
    Body {
        agent: s("agent_id").unwrap_or_default(),
        session: s("session_id").unwrap_or_default(),
        event: s("event").unwrap_or_default(),
        state: s("state").unwrap_or_default(),
        cwd: s("cwd"),
        title: s("session_title"),
        title_from_prompt: value["session_title_from_prompt"] == true,
        headless: value["headless"] == true,
        remote: value.get("wsl_distro").is_some(),
        background_tasks: value["background_tasks_count"].as_u64().unwrap_or(0) as u32,
        background_subagents: value["background_subagents_count"]
            .as_u64()
            .map(|n| n as u32),
        crons: value["session_crons_count"].as_u64().unwrap_or(0) as u32,
        stop_hook_active: value["stop_hook_active"] == true,
        final_text: s("assistant_last_output").is_some_and(|t| !t.is_empty()),
    }
}

#[test]
fn stories() {
    let cases = cases("history");
    let t = cases["T"].as_f64().unwrap();
    let uptime = cases["uptime"].as_f64().unwrap();
    for story in cases["stories"].as_array().unwrap() {
        let name = story["name"].as_str().unwrap();
        let root = temp("history");
        let dir = root.join(history::DIR_NAME);
        for (at, step) in story["steps"].as_array().unwrap().iter().enumerate() {
            let now = step["at"].as_f64().unwrap();
            let label = format!("{name}, step {at}");
            if step["load"] == true {
                let up = step["uptime"]
                    .as_f64()
                    .unwrap_or(uptime + (now - t) / 1000.0);
                let rows: Vec<Value> = history::load(&dir, now, Some((now - up * 1000.0).round()))
                    .iter()
                    .map(|row| {
                        let mut v = row.to_value();
                        v.as_object_mut().unwrap().remove("profile");
                        v["interrupted"] = row.interrupted.into();
                        v
                    })
                    .collect();
                assert_same(&Value::Array(rows), &step["rows"], &label);
                continue;
            }
            let written = history::record(
                &dir,
                &body(&step["body"]),
                &Profile::Default,
                now,
                Some(t - uptime * 1000.0),
            );
            assert_eq!(written.written, step["written"] == true, "{label}");
            assert_eq!(
                written.reason.map(Value::from).unwrap_or(Value::Null),
                step["reason"],
                "{label}"
            );
            let row = written.row.map_or(Value::Null, |r| r.to_value());
            assert_same(&row, &step["record"], &label);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn resume_command_and_project_folders() {
    let cases = cases("history");
    for case in cases["encoded"].as_array().unwrap() {
        let got = history::project_dir_name(case["cwd"].as_str().unwrap());
        assert_eq!(got.as_deref(), case["output"].as_str(), "{case}");
    }
    for case in cases["commands"].as_array().unwrap() {
        let profile = match case["profile"]["configDir"].as_str() {
            Some(dir) => Profile::Custom(dir.into()),
            None => Profile::Default,
        };
        let session = case["id"].as_str().unwrap();
        let row = history::Row {
            agent: "claude-code".into(),
            session: session.into(),
            key: history::history_key("claude-code", session, &profile),
            profile,
            cwd: case["cwd"].as_str().unwrap().into(),
            title: None,
            last_state: None,
            first_seen_at: 1.0,
            last_event_at: 1.0,
            ended_at: None,
            boot_approx_at: None,
            interrupted: false,
        };
        let got = history::resume_command("/usr/local/bin/claude", &row).unwrap();
        assert_eq!(json!(got), case["candidates"][0]["args"], "{case}");
    }
}

#[test]
fn resume_needs_a_known_key_and_a_folder_that_exists() {
    let root = temp("history-resume");
    let dir = root.join(history::DIR_NAME);
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let now = 1_750_000_000_000.0;
    let mut b = Body {
        agent: "claude-code",
        session: "abc",
        event: "UserPromptSubmit",
        state: "thinking",
        ..Default::default()
    };
    let cwd = work.to_str().unwrap().to_owned();
    b.cwd = Some(&cwd);
    let row = history::record(&dir, &b, &Profile::Default, now, Some(now))
        .row
        .unwrap();
    assert!(history::resume_target(&dir, &row.key, now, Some(now)).is_some());
    assert!(history::resume_target(&dir, "../../etc", now, Some(now)).is_none());
    std::fs::remove_dir_all(&work).unwrap();
    assert!(
        history::resume_target(&dir, &row.key, now, Some(now)).is_none(),
        "folder gone"
    );
    // A transcript lookup that finds the session in another project folder.
    let projects = root.join("projects");
    std::fs::create_dir_all(projects.join("-moved")).unwrap();
    std::fs::write(projects.join("-moved/abc.jsonl"), "{}\n").unwrap();
    assert_eq!(history::transcript_present(&projects, &row), Some(true));
    // A link in place of a row is not followed nor overwritten.
    let other = Body {
        session: "linked",
        ..b.clone()
    };
    let link = dir.join(format!(
        "session-history-v1-{}.json",
        history::history_key("claude-code", "linked", &Profile::Default)
    ));
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(root.join("elsewhere"), &link);
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(root.join("elsewhere"), &link);
    if linked.is_ok() {
        assert_eq!(
            history::record(&dir, &other, &Profile::Default, now, None).reason,
            Some("unsafe-file")
        );
        assert!(!root.join("elsewhere").exists());
    } else {
        #[cfg(unix)]
        panic!("{linked:?}");
        #[cfg(windows)]
        eprintln!("this account may not make links: that part is skipped");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_program_opens_in_the_terminal_with_its_words_whole() {
    let words = ["/usr/bin/ssh", "-i", "/k \"y'", "me@box"].map(String::from);
    let script = extras::history::terminal_script(&words);
    assert_eq!(
        script[1],
        "tell application \"Terminal\" to do script \"'/usr/bin/ssh' '-i' '/k \\\"y'\\\\''' 'me@box'\""
    );
}
