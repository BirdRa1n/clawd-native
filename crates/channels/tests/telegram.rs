//! The Telegram runner against a fake Bot API, ported from the original's
//! `telegram-native-runner`, `telegram-elicitation`, `telegram-verification-failure` and
//! `permission-telegram-approval` tests. Only an explicit tap of the configured person decides.

mod common;

use channels::Lang;
use channels::remote::{Decision, Entry, Payload, payload};
use channels::telegram::api::ErrorClass;
use channels::telegram::format::Completion;
use channels::telegram::runner::{Config, Event, Finished, Telegram};
use common::{Fake, Reply, Seen};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const USER: &str = "123456789";
const WAIT: Duration = Duration::from_secs(5);

/// A Bot API that hands out queued updates and numbers each message it is sent.
struct Bot {
    fake: Fake,
    updates: Arc<Mutex<VecDeque<Value>>>,
    next: Arc<AtomicI64>,
}

impl Bot {
    fn start(fail: impl Fn(&str, &Seen) -> Option<Reply> + Send + Sync + 'static) -> Self {
        let updates: Arc<Mutex<VecDeque<Value>>> = Arc::default();
        let next = Arc::new(AtomicI64::new(100));
        let (queue, ids) = (updates.clone(), next.clone());
        let update_id = AtomicI64::new(1);
        let fake = Fake::start(move |seen| {
            let method = seen.path.rsplit('/').next().unwrap_or_default().to_owned();
            if let Some(reply) = fail(&method, seen) {
                return reply;
            }
            match method.as_str() {
                "getUpdates" => {
                    for _ in 0..20 {
                        let batch: Vec<Value> = queue.lock().unwrap().drain(..).collect();
                        if !batch.is_empty() {
                            let batch: Vec<Value> = (batch.into_iter())
                                .map(|mut u| {
                                    u["update_id"] =
                                        update_id.fetch_add(1, Ordering::SeqCst).into();
                                    u
                                })
                                .collect();
                            return Reply::json(200, json!({"ok": true, "result": batch}));
                        }
                        std::thread::sleep(Duration::from_millis(20));
                    }
                    Reply::json(200, json!({"ok": true, "result": []}))
                }
                "sendMessage" => Reply::json(
                    200,
                    json!({"ok": true,
                    "result": {"message_id": ids.fetch_add(1, Ordering::SeqCst)}}),
                ),
                _ => Reply::json(200, json!({"ok": true, "result": true})),
            }
        });
        Self {
            fake,
            updates,
            next,
        }
    }

    fn tap(&self, from: &str, chat: &str, data: &str, message_id: i64) {
        self.updates
            .lock()
            .unwrap()
            .push_back(json!({"callback_query": {
            "id": "cb", "from": {"id": from.parse::<i64>().unwrap()}, "data": data,
            "message": {"message_id": message_id, "chat": {"id": chat.parse::<i64>().unwrap()}}}}));
    }

    fn say(&self, from: &str, text: &str, reply_to: Option<i64>) {
        let mut message = json!({"message_id": 999, "from": {"id": from.parse::<i64>().unwrap()},
            "chat": {"id": USER.parse::<i64>().unwrap()}, "text": text});
        if let Some(id) = reply_to {
            message["reply_to_message"] = json!({"message_id": id});
        }
        self.updates
            .lock()
            .unwrap()
            .push_back(json!({"message": message}));
    }

    fn sent(&self, count: usize) -> Vec<Value> {
        let seen = self.fake.wait_for("/botTOKEN:x/sendMessage", count, WAIT);
        seen.iter().map(Seen::json).collect()
    }

    fn calls(&self, method: &str, count: usize) -> Vec<Value> {
        let seen = self
            .fake
            .wait_for(&format!("/botTOKEN:x/{method}"), count, WAIT);
        seen.iter().map(Seen::json).collect()
    }

    fn config(&self) -> Config {
        let mut config = Config::new("TOKEN:x", USER, USER, Lang::English);
        config.api = self.fake.url();
        config.poll_seconds = 0;
        config
    }
}

fn start(config: Config) -> (Telegram, Receiver<Event>) {
    let (send, receive) = channel();
    let telegram = Telegram::start(config, move |event| {
        let _ = send.send(event);
    });
    (telegram, receive)
}

fn bash() -> Payload {
    let input = json!({"description": "Run tests", "command": "npm test"});
    let suggestions = vec![json!({"type": "setMode", "mode": "acceptEdits"})];
    payload(
        &Entry {
            agent: "claude-code",
            tool: "Bash",
            input: &input,
            suggestions: &suggestions,
            cwd: "/p/app",
            reminder: None,
            review: None,
        },
        Lang::English,
    )
    .unwrap()
}

fn button_data(message: &Value) -> Vec<String> {
    (message["reply_markup"]["inline_keyboard"]
        .as_array()
        .into_iter()
        .flatten())
    .flat_map(|row| row.as_array().unwrap().iter())
    .map(|b| b["callback_data"].as_str().unwrap().to_owned())
    .collect()
}

fn decided(events: &Receiver<Event>) -> (u64, Option<Decision>) {
    loop {
        match events.recv_timeout(WAIT).expect("an event") {
            Event::Decided { id, decision } => return (id, decision),
            _ => continue,
        }
    }
}

/// No decision within a moment.
fn undecided(events: &Receiver<Event>) -> bool {
    std::thread::sleep(Duration::from_millis(300));
    !events
        .try_iter()
        .any(|e| matches!(e, Event::Decided { .. }))
}

#[test]
fn an_approval_card_is_sent_and_an_allowed_tap_decides() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.approve(1, bash());
    let card = &bot.sent(1)[0];
    assert_eq!(card["chat_id"], USER);
    assert_eq!(card["parse_mode"], "HTML");
    assert!(card["text"].as_str().unwrap().contains("Run tests"));
    assert!(!card["text"].as_str().unwrap().contains("npm test"));
    let data = button_data(card);
    assert_eq!(data.len(), 3);
    assert!(data[0].starts_with("cp:") && data[0].ends_with(":a"));
    assert!(data[1].ends_with(":d") && data[2].ends_with(":s0"));

    bot.tap(USER, USER, &data[2], 100);
    assert_eq!(decided(&events), (1, Some(Decision::Suggestion(0))));
    let edits = bot.calls("editMessageText", 1);
    assert!(
        edits[0]["text"].as_str().unwrap().contains("Applied"),
        "{}",
        edits[0]
    );
    assert_eq!(bot.calls("answerCallbackQuery", 1).len(), 1);
}

#[test]
fn only_the_configured_person_in_the_configured_chat_decides_and_only_once() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.approve(7, bash());
    let data = button_data(&bot.sent(1)[0]);
    bot.tap("555555555", USER, &data[0], 100);
    bot.tap(USER, "555555555", &data[0], 100);
    bot.tap(USER, USER, "cp:forged:a", 100);
    let toasts = bot.calls("answerCallbackQuery", 3);
    assert_eq!(toasts.len(), 3);
    assert!(undecided(&events), "decided by a stranger");
    bot.tap(USER, USER, &data[1], 100);
    assert_eq!(decided(&events), (7, Some(Decision::Deny)));
    bot.tap(USER, USER, &data[0], 100);
    bot.calls("answerCallbackQuery", 5);
    assert!(undecided(&events), "decided twice");
}

#[test]
fn a_timeout_decides_nothing_and_says_so_on_the_card() {
    let bot = Bot::start(|_, _| None);
    let mut config = bot.config();
    config.approval_timeout = Duration::from_millis(300);
    let (telegram, events) = start(config);
    telegram.approve(2, bash());
    assert_eq!(decided(&events), (2, None));
    let edits = bot.calls("editMessageText", 1);
    assert!(
        edits[0]["text"].as_str().unwrap().contains("Timed out"),
        "{}",
        edits[0]
    );
}

#[test]
fn a_failed_send_decides_nothing() {
    let bot = Bot::start(|method, _| {
        (method == "sendMessage").then(|| Reply::json(500, json!({"ok": false})))
    });
    let (telegram, events) = start(bot.config());
    telegram.approve(3, bash());
    assert_eq!(decided(&events), (3, None));
}

#[test]
fn a_dropped_connection_decides_nothing() {
    let bot = Bot::start(|method, _| (method == "sendMessage").then(Reply::dropped));
    let (telegram, events) = start(bot.config());
    telegram.approve(3, bash());
    assert_eq!(decided(&events), (3, None));
}

#[test]
fn an_answer_at_the_desk_closes_the_card_and_later_taps_do_nothing() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.approve(4, bash());
    let data = button_data(&bot.sent(1)[0]);
    telegram.finish(4, Finished::Elsewhere);
    let edits = bot.calls("editMessageText", 1);
    assert!(
        edits[0]["text"]
            .as_str()
            .unwrap()
            .contains("outside Telegram"),
        "{}",
        edits[0]
    );
    bot.tap(USER, USER, &data[0], 100);
    bot.calls("answerCallbackQuery", 1);
    assert!(undecided(&events));
}

#[test]
fn html_refused_by_telegram_is_sent_again_as_plain_text() {
    let refused = Arc::new(AtomicI64::new(0));
    let count = refused.clone();
    let bot = Bot::start(move |method, seen| {
        (method == "sendMessage"
            && seen.json()["parse_mode"] == "HTML"
            && count.fetch_add(1, Ordering::SeqCst) == 0)
            .then(|| {
                Reply::json(
                    400,
                    json!({"ok": false, "error_code": 400,
                "description": "Bad Request: can't parse entities: x"}),
                )
            })
    });
    let (telegram, _events) = start(bot.config());
    telegram.approve(5, bash());
    let sent = bot.sent(2);
    assert_eq!(sent[1].get("parse_mode"), None);
    assert!(sent[1]["text"].as_str().unwrap().contains("Run tests"));
}

fn question(count: usize, multi: bool) -> Payload {
    let questions: Vec<Value> = (0..count)
        .map(|i| {
            json!({"question": format!("Q{i}?"), "header": "H", "multiSelect": multi,
            "options": [{"label": "A"}, {"label": "B"}]})
        })
        .collect();
    let input = json!({"questions": questions});
    payload(
        &Entry {
            agent: "claude-code",
            tool: "AskUserQuestion",
            input: &input,
            suggestions: &[],
            cwd: "",
            reminder: None,
            review: None,
        },
        Lang::English,
    )
    .unwrap()
}

#[test]
fn questions_are_answered_one_by_one() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.approve(9, question(2, false));
    let card = &bot.sent(1)[0];
    assert!(
        card["text"].as_str().unwrap().contains("Question 1/2"),
        "{card}"
    );
    let data = button_data(card);
    let base = data[0].rsplit_once(':').unwrap().0.to_owned();
    assert!(base.starts_with("cq:"));
    bot.tap(USER, USER, &format!("{base}:o0_1"), 100);
    let edits = bot.calls("editMessageText", 1);
    assert!(edits[0]["text"].as_str().unwrap().contains("Question 2/2"));
    // The second question by a free answer, replied to the card.
    bot.tap(USER, USER, &format!("{base}:x1"), 100);
    bot.calls("editMessageText", 2);
    bot.say(USER, "my own words", Some(100));
    assert_eq!(
        decided(&events),
        (
            9,
            Some(Decision::Answers(vec!["B".into(), "my own words".into()]))
        )
    );
}

#[test]
fn several_options_are_confirmed_together() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.approve(10, question(1, true));
    let data = button_data(&bot.sent(1)[0]);
    let base = data[0].rsplit_once(':').unwrap().0.to_owned();
    bot.tap(USER, USER, &format!("{base}:c0"), 100);
    bot.calls("answerCallbackQuery", 1);
    bot.tap(USER, USER, &format!("{base}:o0_0"), 100);
    bot.tap(USER, USER, &format!("{base}:o0_1"), 100);
    bot.calls("editMessageText", 2);
    bot.tap(USER, USER, &format!("{base}:c0"), 100);
    assert_eq!(
        decided(&events),
        (10, Some(Decision::Answers(vec!["A, B".into()])))
    );
}

#[test]
fn a_question_sent_to_the_terminal() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.approve(11, question(1, false));
    let data = button_data(&bot.sent(1)[0]);
    let base = data[0].rsplit_once(':').unwrap().0.to_owned();
    bot.tap(USER, USER, &format!("{base}:t"), 100);
    assert_eq!(decided(&events), (11, Some(Decision::Terminal)));
}

fn verified(events: &Receiver<Event>) -> Result<(), ErrorClass> {
    loop {
        if let Event::Verified(result) = events.recv_timeout(WAIT).expect("verified") {
            return result;
        }
    }
}

#[test]
fn verification_needs_the_configured_tap() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.verify();
    let card = &bot.sent(1)[0];
    let data = button_data(card);
    assert!(data[0].starts_with("clawd-test:"));
    bot.tap("555555555", USER, &data[0], 100);
    bot.calls("answerCallbackQuery", 1);
    bot.tap(USER, USER, &data[0], 100);
    assert_eq!(verified(&events), Ok(()));
}

#[test]
fn verification_failures_carry_their_class() {
    let bot = Bot::start(|method, _| {
        (method == "sendMessage").then(|| {
            Reply::json(
                401,
                json!({"ok": false, "error_code": 401, "description": "Unauthorized"}),
            )
        })
    });
    let (telegram, events) = start(bot.config());
    telegram.verify();
    assert_eq!(verified(&events), Err(ErrorClass::Unauthorized));

    let bot = Bot::start(|_, _| None);
    let mut config = bot.config();
    config.test_timeout = Duration::from_millis(300);
    let (telegram, events) = start(config);
    telegram.verify();
    assert_eq!(verified(&events), Err(ErrorClass::Timeout));
}

#[test]
fn completions_are_sent_and_their_replies_find_the_session() {
    let bot = Bot::start(|_, _| None);
    let mut config = bot.config();
    config.replies = true;
    let (telegram, events) = start(config);
    telegram.notify(Completion {
        session: "s-1".into(),
        title: Some("Fix".into()),
        agent: "claude-code".into(),
        folder: None,
        host: None,
        interrupted: false,
    });
    let sent = &bot.sent(1)[0];
    assert!(sent["text"].as_str().unwrap().contains("Fix"));
    bot.say("555555555", "not you", Some(100));
    bot.say(USER, "not a reply", None);
    bot.say(USER, "carry on", Some(100));
    loop {
        match events.recv_timeout(WAIT).expect("a reply") {
            Event::Reply { session, text } => {
                assert_eq!((session.as_str(), text.as_str()), ("s-1", "carry on"));
                break;
            }
            _ => continue,
        }
    }
    assert!(events.recv_timeout(Duration::from_millis(300)).is_err());
    // Once it was handed over, the notification takes no other reply.
    telegram.answer("s-1".into(), "Queued <ok>".into(), true);
    assert_eq!(bot.sent(2)[1]["text"], "Queued &lt;ok&gt;");
    bot.say(USER, "again", Some(100));
    let refused = bot.sent(3)[2]["text"].as_str().unwrap().to_owned();
    assert!(refused.contains("newly delivered"), "{refused}");
    assert!(events.recv_timeout(Duration::from_millis(300)).is_err());
    let _ = &bot.next;
}

#[test]
fn replies_do_nothing_while_turned_off() {
    let bot = Bot::start(|_, _| None);
    let (telegram, events) = start(bot.config());
    telegram.notify(Completion {
        session: "s-1".into(),
        title: None,
        agent: String::new(),
        folder: None,
        host: None,
        interrupted: true,
    });
    bot.sent(1);
    bot.say(USER, "carry on", Some(100));
    std::thread::sleep(Duration::from_millis(300));
    assert!(!events.try_iter().any(|e| matches!(e, Event::Reply { .. })));
}
