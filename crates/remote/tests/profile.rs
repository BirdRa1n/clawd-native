//! Profiles and `ssh`'s errors against the original (`tools/record-remote.cjs`).

use remote::profile::{Profile, list};
use remote::ssh::{self, Reason};
use serde_json::{Value, json};

fn cases() -> Value {
    serde_json::from_str(include_str!("remote_cases.json")).unwrap()
}

#[test]
fn accepts_and_refuses_what_the_original_does() {
    for case in cases()["profiles"].as_array().unwrap() {
        let mut profile = case["profile"].clone();
        // Our ports are not the original's.
        if let Some(port) = profile["remoteForwardPort"].as_u64() {
            profile["remoteForwardPort"] = json!(port + 100);
        }
        assert_eq!(Profile::parse(&profile).is_ok(), case["ok"], "{case}");
    }
}

#[test]
fn a_profile_is_saved_and_read_back() {
    let full = json!({ "id": "a", "label": "Work", "host": "me@box", "port": 2222,
        "identityFile": "/k/id", "remoteForwardPort": 23434, "connectOnLaunch": true });
    let read = Profile::parse(&full).unwrap();
    assert_eq!(read.to_value(), full);
    let bad = json!({ "id": "b", "label": "x", "host": "-oProxyCommand=evil" });
    let setting = json!({ "profiles": [full, bad, full, 3] });
    assert_eq!(list(&setting), [read]);
    assert!(list(&json!(null)).is_empty());
}

#[test]
fn reads_the_errors_as_the_original() {
    for case in cases()["errors"].as_array().unwrap() {
        let ours = ssh::reason(case["text"].as_str().unwrap());
        let theirs = match case["reason"].as_str() {
            Some("auth_denied") => Reason::Refused,
            Some("host_key") => Reason::HostKey,
            Some("forward_failed") => Reason::PortTaken,
            Some("bad_config") => Reason::Configuration,
            Some("identity_missing") => Reason::KeyFile,
            Some("dns") => Reason::UnknownHost,
            Some(_) => Reason::Network,
            None => Reason::Other,
        };
        assert_eq!(ours, theirs, "{case}");
        assert_eq!(ours.is_final(), case["kind"] == "permanent", "{case}");
    }
    let waits: Vec<_> = (0..7).map(|n| ssh::wait(n).as_millis() as u64).collect();
    assert_eq!(json!(waits), cases()["waits"]);
}

#[test]
fn nothing_can_be_asked_or_left_open() {
    let profile =
        json!({ "id": "a", "label": "x", "host": "box", "port": 2222, "identityFile": "/k y" });
    let arguments = ssh::tunnel_arguments(&Profile::parse(&profile).unwrap(), 5000);
    let text = arguments.join("\n");
    for part in [
        "BatchMode=yes",
        "ExitOnForwardFailure=yes",
        "ForwardAgent=no",
        "ControlPath=none",
    ] {
        assert!(text.contains(part), "{part}");
    }
    assert!(text.contains("-i\n/k y\n-p\n2222\n"));
    assert!(text.contains("-R\n127.0.0.1:23433:127.0.0.1:5000\nbox\nexec sh -c "));
    assert!(text.ends_with("clawd-native-relay.sh\" 0; fi; echo clawd-native-ready; exec cat'"));

    // Where forwarding is forbidden, it is not asked for.
    let mut other = profile.clone();
    other["tunnelMode"] = "stdio".into();
    other["runtimeMode"] = "profile-isolated".into();
    let other = Profile::parse(&other).unwrap();
    assert_eq!(Profile::parse(&other.to_value()), Ok(other.clone()));
    let text = ssh::tunnel_arguments(&other, 5000).join("\n");
    assert!(!text.contains("-R\n"));
    assert!(text.contains(
        "$HOME/.clawd-native/profiles/a/.clawd-native/hooks/clawd-native-relay.sh\" 23433;"
    ));
    let mut wrong = profile;
    wrong["tunnelMode"] = "x".into();
    assert!(Profile::parse(&wrong).is_err());
}

/// In the owner's Terminal it may ask: for a password, or about a new computer.
#[test]
fn the_terminal_may_ask() {
    let profile =
        json!({ "id": "a", "label": "x", "host": "me@box", "port": 2222, "identityFile": "/k y" });
    let arguments = ssh::terminal_arguments(&Profile::parse(&profile).unwrap());
    assert_eq!(
        arguments,
        ["-o", "BatchMode=no", "-i", "/k y", "-p", "2222", "me@box"]
    );
}
