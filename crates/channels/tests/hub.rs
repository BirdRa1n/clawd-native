//! The hub's rules: which channels run for which settings and secrets, how a request travels
//! and how the first explicit decision wins, against fakes on loopback and a temporary folder.

mod common;

use channels::hub::{Channel, Hub, Note, Places, Session};
use channels::remote::{Decision, Entry, Outcome, Verdict};
use channels::secrets::{Memory, Secrets, account};
use channels::slack::client::Options as SlackOptions;
use clawd_core::permission::{Choice, Request};
use common::{Fake, Reply};
use serde_json::{Map, Value, json};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

const TOKEN: &str = "123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef";
const SEND: &str = "/bot123456:ABCDEFGHIJKLMNOPQRSTUVWXYZabcdef/sendMessage";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let mut bytes = [0u8; 6];
        getrandom::fill(&mut bytes).unwrap();
        let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let path = std::env::temp_dir().join(format!("clawd-hub-{name}"));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A Bot API and a Slack that answer every call well.
fn fakes() -> (Fake, Fake) {
    let bot = Fake::start(|seen| {
        if seen.path.ends_with("/getUpdates") {
            std::thread::sleep(Duration::from_millis(50));
            return Reply::json(200, json!({"ok": true, "result": []}));
        }
        Reply::json(200, json!({"ok": true, "result": {"message_id": 7}}))
    });
    let slack = Fake::start(|_| Reply::text(200, "ok"));
    (bot, slack)
}

fn hub(folder: &Folder, secrets: Arc<Memory>, bot: &Fake, slack: &Fake) -> (Hub, Receiver<Note>) {
    let (send, notes) = channel();
    let places = Places {
        devices: folder.0.join("mobile-devices.json"),
        phone_port: 0,
        discord_sockets: vec![folder.0.join("discord-ipc-0")],
        telegram_api: Some(bot.url()),
        feishu_base: Some("http://127.0.0.1:9".into()),
        slack: SlackOptions {
            api: slack.url(),
            hooks: slack.url(),
            ..SlackOptions::default()
        },
    };
    let hub = Hub::new(secrets, places, move |note| {
        let _ = send.send(note);
    });
    (hub, notes)
}

fn settings(pairs: &[(&str, Value)]) -> Map<String, Value> {
    let mut all = Map::new();
    for (key, value) in pairs {
        all.insert((*key).into(), value.clone());
    }
    all
}

fn telegram_on() -> Value {
    json!({"enabled": true, "allowedTgUserId": "123456789", "targetSessionKey": "123456789",
        "notifyOnComplete": true})
}

fn request(tool: &str, input: Value) -> Request {
    Request {
        tool: tool.into(),
        input,
        session: "s1".into(),
        suggestions: vec![json!({"type": "addRules", "rules": [{"toolName": "Bash"}]})],
        event: None,
        agent: None,
        exact_input: true,
        tool_use: None,
    }
}

fn ask(hub: &mut Hub, id: u64, request: &Request, remote_only: bool) -> usize {
    let entry = Entry {
        agent: "claude-code",
        tool: &request.tool,
        input: &request.input,
        suggestions: &request.suggestions,
        cwd: "/Users/me/projects/clawd",
        reminder: None,
        review: None,
    };
    hub.ask(id, &entry, request, remote_only)
}

fn statuses(notes: &Receiver<Note>) -> Vec<(Channel, String)> {
    std::thread::sleep(Duration::from_millis(100));
    notes
        .try_iter()
        .filter_map(|note| match note {
            Note::Status { channel, status } => Some((channel, status)),
            _ => None,
        })
        .collect()
}

#[test]
fn nothing_runs_without_settings_and_secrets() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let secrets = Arc::new(Memory::default());
    let (mut hub, notes) = hub(&folder, secrets, &bot, &slack);
    hub.configure(&settings(&[]), channels::Lang::English);
    let bash = request(
        "Bash",
        json!({"command": "rm -rf build", "description": "Clean"}),
    );
    assert_eq!(ask(&mut hub, 1, &bash, false), 0);
    assert_eq!(hub.settle(1, Some(Decision::Allow)), Verdict::Wait);
    assert!(hub.phone().is_none());
    assert!(statuses(&notes).is_empty());
    assert!(bot.seen().is_empty() && slack.seen().is_empty());

    // Enabled without a token: it says so and does not start.
    hub.configure(
        &settings(&[("tgApproval", telegram_on())]),
        channels::Lang::English,
    );
    assert_eq!(
        statuses(&notes),
        [(Channel::Telegram, "missing-token".into())]
    );
    assert_eq!(ask(&mut hub, 2, &bash, false), 0);
}

#[test]
fn the_first_decision_that_applies_wins() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let secrets = Arc::new(Memory::default());
    secrets.set(account::TELEGRAM_TOKEN, TOKEN).unwrap();
    let (mut hub, notes) = hub(&folder, secrets, &bot, &slack);
    hub.configure(
        &settings(&[("tgApproval", telegram_on())]),
        channels::Lang::English,
    );
    assert!(statuses(&notes).contains(&(Channel::Telegram, "running".into())));
    // The same settings again do not restart it.
    hub.configure(
        &settings(&[("tgApproval", telegram_on())]),
        channels::Lang::English,
    );
    assert!(statuses(&notes).is_empty());

    let bash = request(
        "Bash",
        json!({"command": "rm -rf build", "description": "Clean"}),
    );
    assert_eq!(ask(&mut hub, 1, &bash, false), 1);
    let card = bot.wait_for(SEND, 1, Duration::from_secs(5));
    assert!(card[0].body.contains("Clean"));
    assert!(!card[0].body.contains("rm -rf"), "the command never leaves");
    assert!(hub.is_waiting(1));
    // An index that does not exist is no decision.
    assert_eq!(hub.settle(1, Some(Decision::Suggestion(9))), Verdict::Wait);
    assert_eq!(hub.settle(1, None), Verdict::Wait, "a bubble still waits");
    assert_eq!(
        hub.settle(1, Some(Decision::Suggestion(0))),
        Verdict::Apply(Outcome::Choose(Choice::Suggestion(
            bash.suggestions[0].clone()
        )))
    );
    assert!(!hub.is_waiting(1));
    assert_eq!(
        hub.settle(1, Some(Decision::Deny)),
        Verdict::Wait,
        "already decided"
    );

    // Answers to a tool are no decision; terminal is.
    assert_eq!(ask(&mut hub, 2, &bash, false), 1);
    assert_eq!(
        hub.settle(2, Some(Decision::Answers(vec!["x".into()]))),
        Verdict::Wait
    );
    assert_eq!(
        hub.settle(2, Some(Decision::Terminal)),
        Verdict::Apply(Outcome::Terminal)
    );

    // With no bubble, every channel settling without a decision leaves it to the agent.
    assert_eq!(ask(&mut hub, 3, &bash, true), 1);
    assert_eq!(hub.settle(3, None), Verdict::Leave);

    // Decided at the desk: the card closes and later notes change nothing.
    assert_eq!(ask(&mut hub, 4, &bash, false), 1);
    hub.finish(4, true);
    assert_eq!(hub.settle(4, Some(Decision::Allow)), Verdict::Wait);

    // Turned off: nothing is asked any more.
    hub.configure(&settings(&[]), channels::Lang::English);
    assert_eq!(ask(&mut hub, 5, &bash, false), 0);
}

fn session(id: &str, badge: &str, event: &str, at: u64) -> Session {
    Session {
        id: id.into(),
        agent: "claude-code".into(),
        agent_name: "Claude Code".into(),
        state: "idle".into(),
        title: "Fix the build".into(),
        folder: "/Users/me/projects/clawd".into(),
        badge: badge.into(),
        event: event.into(),
        event_at: at,
        updated_at: at,
        ..Session::default()
    }
}

#[test]
fn completions_go_out_once_and_never_for_old_ones() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let secrets = Arc::new(Memory::default());
    secrets.set(account::TELEGRAM_TOKEN, TOKEN).unwrap();
    secrets
        .set(
            account::SLACK_WEBHOOK,
            "https://hooks.slack.com/services/T0/B0/xyz",
        )
        .unwrap();
    let (mut hub, _notes) = hub(&folder, secrets, &bot, &slack);
    hub.sessions(vec![session("old", "done", "Stop", 1)]);
    hub.configure(
        &settings(&[
            ("tgApproval", telegram_on()),
            ("slackNotify", json!({"enabled": true})),
        ]),
        channels::Lang::English,
    );
    hub.sessions(vec![
        session("old", "done", "Stop", 1),
        session("new", "running", "", 2),
    ]);
    hub.sessions(vec![
        session("old", "done", "Stop", 1),
        session("new", "done", "Stop", 3),
    ]);
    hub.sessions(vec![
        session("old", "done", "Stop", 1),
        session("new", "done", "Stop", 3),
    ]);
    bot.wait_for(SEND, 1, Duration::from_secs(5));
    std::thread::sleep(Duration::from_millis(300));
    let sent: Vec<_> = bot.seen_at(SEND);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].body.contains("Fix the build"));
    let posted = slack.wait_for("/services", 1, Duration::from_secs(5));
    assert_eq!(posted.len(), 1);
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn next(socket: &mut Socket) -> Value {
    loop {
        if let Message::Text(text) = socket.read().unwrap() {
            return serde_json::from_str(&text).unwrap();
        }
    }
}

#[test]
fn the_phone_sees_a_redacted_card_that_closes_when_decided() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let (mut hub, _notes) = hub(&folder, Arc::new(Memory::default()), &bot, &slack);
    hub.configure(
        &settings(&[
            ("mobilePreviewEnabled", json!(true)),
            ("mobilePermissionPreviewEnabled", json!(true)),
        ]),
        channels::Lang::English,
    );
    hub.sessions(vec![session("s1", "running", "PreToolUse", 5)]);
    let phone = hub.phone().unwrap();
    let port = phone.port();
    let code = phone.info().pair_code;
    let cid = "c_AAAAAAAAAAAAAAAAAAAAAA";
    let url = |query: String| format!("ws://127.0.0.1:{port}/ws?{query}");
    let (mut pairing, _) =
        tungstenite::connect(url(format!("pair={code}&proto=2&cid={cid}"))).unwrap();
    let token = next(&mut pairing)["newToken"].as_str().unwrap().to_owned();
    let (mut data, _) =
        tungstenite::connect(url(format!("token={token}&proto=2&cid={cid}"))).unwrap();
    let snapshot = next(&mut data);
    assert_eq!(snapshot["sessions"]["s1"]["basename"], "clawd");
    assert!(
        !snapshot.to_string().contains("/Users/me"),
        "only the folder's name"
    );
    assert_eq!(next(&mut data)["type"], "permission_snapshot");

    let secret = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";
    let bash = request(
        "Bash",
        json!({"command": "ls", "description": format!("Use token {secret}")}),
    );
    // No approval channel: the phone only watches, so nothing may decide.
    assert_eq!(ask(&mut hub, 1, &bash, false), 0);
    let card = next(&mut data);
    assert_eq!(card["type"], "permission_request");
    assert_eq!(card["permission"]["toolName"], "Bash");
    assert_eq!(card["permission"]["folder"], "clawd");
    assert!(!card.to_string().contains(secret), "{card}");
    hub.finish(1, true);
    let gone = next(&mut data);
    assert_eq!(gone["type"], "permission_dismissed");
    assert_eq!(gone["reason"], "resolved");

    hub.configure(&settings(&[]), channels::Lang::English);
    assert!(hub.phone().is_none());
}

#[test]
fn secrets_are_saved_and_removed_through_the_hub() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let secrets = Arc::new(Memory::default());
    let (hub, _notes) = hub(&folder, secrets.clone(), &bot, &slack);
    assert!(!hub.has_secret(account::SLACK_TOKEN));
    hub.save_secret(account::SLACK_TOKEN, "  xoxb-1-2-3  ")
        .unwrap();
    assert_eq!(
        secrets.get(account::SLACK_TOKEN).as_deref(),
        Some("xoxb-1-2-3")
    );
    assert!(hub.has_secret(account::SLACK_TOKEN));
    hub.save_secret(account::SLACK_TOKEN, "").unwrap();
    assert!(!hub.has_secret(account::SLACK_TOKEN));
    // Nothing of it in the folder.
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 0);
}

/// Counts every read, to show a run with channels off never touches the Keychain.
#[derive(Default)]
struct Counting(Memory, std::sync::atomic::AtomicUsize);

impl Secrets for Counting {
    fn get(&self, account: &str) -> Option<String> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.0.get(account)
    }
    fn set(&self, account: &str, secret: &str) -> Result<(), channels::secrets::StoreError> {
        self.0.set(account, secret)
    }
    fn delete(&self, account: &str) -> Result<(), channels::secrets::StoreError> {
        self.0.delete(account)
    }
}

#[test]
fn channels_that_are_off_read_no_secret() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let secrets = Arc::new(Counting::default());
    let (send, _notes) = channel();
    let places = Places {
        devices: folder.0.join("mobile-devices.json"),
        phone_port: 0,
        discord_sockets: vec![],
        telegram_api: Some(bot.url()),
        feishu_base: None,
        slack: SlackOptions {
            api: slack.url(),
            hooks: slack.url(),
            ..SlackOptions::default()
        },
    };
    let mut hub = Hub::new(secrets.clone(), places, move |note| {
        let _ = send.send(note);
    });
    hub.configure(&settings(&[]), channels::Lang::English);
    hub.configure(
        &settings(&[(
            "tgApproval",
            json!({"enabled": false, "allowedTgUserId": "123456789"}),
        )]),
        channels::Lang::English,
    );
    assert_eq!(secrets.1.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn a_hand_typed_feishu_approver_is_bound_to_the_saved_app() {
    let folder = Folder::new();
    let (bot, slack) = fakes();
    let secrets = Arc::new(Memory::default());
    let (mut hub, notes) = hub(&folder, secrets.clone(), &bot, &slack);
    let typed = json!({"enabled": true, "platform": "lark", "approverId": " ou_abc "});
    hub.configure(
        &settings(&[("feishuApproval", typed.clone())]),
        channels::Lang::English,
    );
    assert_eq!(
        statuses(&notes),
        [(Channel::Feishu, "missing-credentials".into())]
    );

    hub.save_feishu_credentials("cli_a1b2c3d4e5f6", "secret-value", "lark")
        .unwrap();
    assert_eq!(
        secrets.get(account::FEISHU_PLATFORM).as_deref(),
        Some("lark")
    );
    let unbound = settings(&[("feishuApproval", typed.clone())]);
    hub.configure(&unbound, channels::Lang::English);
    assert_eq!(
        statuses(&notes),
        [(Channel::Feishu, "approver-provenance-unknown".into())]
    );

    let app = hub.feishu_lookup(&typed).unwrap();
    assert!(app.lark && app.app_id == "cli_a1b2c3d4e5f6");
    let other = json!({"enabled": true, "platform": "feishu"});
    let refused = hub.feishu_lookup(&other).unwrap_err();
    assert_eq!(refused, "credential-platform-mismatch");
    let found = hub.bind_feishu_approver(&typed, true);
    assert_eq!(found["approverSource"], "lookup");

    let bound = hub.bind_feishu_approver(&typed, false);
    assert_eq!(bound["approverId"], "ou_abc");
    assert_eq!(bound["approverSource"], "manual");
    assert_eq!(bound["approverBoundPlatform"], "lark");
    assert_eq!(bound["approverBoundAppId"], "cli_a1b2c3d4e5f6");
    assert!(!bound.to_string().contains("secret-value"));
    hub.configure(
        &settings(&[("feishuApproval", bound)]),
        channels::Lang::English,
    );
    // Ready: it starts and tries the (unreachable) open platform.
    let after = statuses(&notes);
    assert!(
        after
            .iter()
            .all(|(_, s)| !s.starts_with("approver") && !s.starts_with("missing")),
        "{after:?}"
    );
}
