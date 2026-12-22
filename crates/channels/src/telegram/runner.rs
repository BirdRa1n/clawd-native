//! The Telegram runner, as the original's `telegram-native-runner.js`: one poller thread reads
//! updates, one worker thread sends cards and handles taps, replies and deadlines.
//!
//! Only a tap of the configured person, in the configured chat, on the card of a request that
//! still waits, becomes a decision. A failed send, a timeout or a stop settles the request with
//! no decision, and the desktop bubble or the agent's terminal decides.

use super::api::{Api, ApiError, ErrorClass};
use super::format::{self, Completion, Message, append_status, approval_message};
use crate::remote::{Decision, Elicitation, Payload};
use crate::text::cut;
use crate::{Lang, fill, random_id, word};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

const MAX_BUTTON: usize = 32;
const MAX_REPLY_TARGETS: usize = 1000;
const REPLY_TARGET_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const TICK: Duration = Duration::from_millis(100);
const RETRY_START: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);
const STACK: usize = 256 * 1024;

static APPROVAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^cp:([a-z0-9]+):(a|d|s([0-9]+))$").unwrap());
static QUESTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^cq:([a-z0-9]+):(o([0-9]+)_([0-9]+)|x([0-9]+)|z([0-9]+)|c([0-9]+)|b([0-9]+)|t)$")
        .unwrap()
});

#[derive(Clone, Debug)]
pub struct Config {
    /// The Bot API's address; a test points it at a fake.
    pub api: String,
    pub token: String,
    /// The only person whose taps count.
    pub user: String,
    /// The only chat cards go to and taps count in.
    pub chat: String,
    pub lang: Lang,
    /// Replies to completion notifications are passed on.
    pub replies: bool,
    pub approval_timeout: Duration,
    pub question_timeout: Duration,
    pub test_timeout: Duration,
    /// `getUpdates`' long-poll seconds.
    pub poll_seconds: u64,
}

impl Config {
    pub fn new(token: &str, user: &str, chat: &str, lang: Lang) -> Self {
        Self {
            api: super::api::API.into(),
            token: token.into(),
            user: user.into(),
            chat: chat.into(),
            lang,
            replies: false,
            approval_timeout: Duration::from_secs(90),
            question_timeout: Duration::from_secs(300),
            test_timeout: Duration::from_secs(60),
            poll_seconds: 25,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A request settled: with the person's decision, or with none.
    Decided {
        id: u64,
        decision: Option<Decision>,
    },
    /// Its card reached Telegram.
    Delivered {
        id: u64,
    },
    Verified(Result<(), ErrorClass>),
    /// A reply to a completion notification of this session.
    Reply {
        session: String,
        text: String,
    },
    /// Polling stopped for a reason only the owner can fix.
    Stopped(ErrorClass),
}

/// Why a card closes without a tap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finished {
    /// Answered at the desk or in another channel, or withdrawn.
    Elsewhere,
    Stopped,
}

enum Command {
    Ask(u64, Payload),
    Finish(u64, Finished),
    Notify(Completion),
    /// What became of a reply. `done`: the session's notifications take no other.
    Answer {
        session: String,
        text: String,
        done: bool,
    },
    Verify,
    Updates(Vec<Value>),
    PollFailed(ErrorClass),
    Stop,
}

/// Runs until dropped.
pub struct Telegram {
    commands: Sender<Command>,
    stopping: Arc<AtomicBool>,
}

impl Telegram {
    pub fn start(config: Config, on_event: impl Fn(Event) + Send + 'static) -> Self {
        let (commands, receive) = channel();
        let stopping = Arc::new(AtomicBool::new(false));
        let api = Api::new(&config.api, &config.token);
        let (poll_api, poll_send, poll_stop) = (api.clone(), commands.clone(), stopping.clone());
        let seconds = config.poll_seconds;
        let _ = std::thread::Builder::new()
            .name("telegram-poll".into())
            .stack_size(STACK)
            .spawn(move || poll(&poll_api, seconds, &poll_send, &poll_stop));
        let worker = Worker {
            api,
            config,
            on_event: Box::new(on_event),
            cards: HashMap::new(),
            test: None,
            targets: VecDeque::new(),
        };
        let _ = std::thread::Builder::new()
            .name("telegram".into())
            .stack_size(STACK)
            .spawn(move || worker.run(&receive));
        Self { commands, stopping }
    }

    /// Sends a card for this request; its outcome comes back as [`Event::Decided`].
    pub fn approve(&self, id: u64, payload: Payload) {
        let _ = self.commands.send(Command::Ask(id, payload));
    }

    /// The request no longer waits: its card says why and stops taking taps.
    pub fn finish(&self, id: u64, why: Finished) {
        let _ = self.commands.send(Command::Finish(id, why));
    }

    pub fn notify(&self, completion: Completion) {
        let _ = self.commands.send(Command::Notify(completion));
    }

    /// Tells the person what became of their reply to a notification of this session.
    pub fn answer(&self, session: String, text: String, done: bool) {
        let _ = self.commands.send(Command::Answer {
            session,
            text,
            done,
        });
    }

    /// Sends the verification card; [`Event::Verified`] tells how it went.
    pub fn verify(&self) {
        let _ = self.commands.send(Command::Verify);
    }
}

impl Drop for Telegram {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        let _ = self.commands.send(Command::Stop);
    }
}

fn poll(api: &Api, seconds: u64, commands: &Sender<Command>, stopping: &AtomicBool) {
    let mut offset: i64 = 0;
    let mut delay = RETRY_START;
    let timeout = Duration::from_secs(seconds + 10);
    while !stopping.load(Ordering::SeqCst) {
        let body = json!({"offset": offset, "timeout": seconds,
            "allowed_updates": ["message", "callback_query"]});
        match api.call_within("getUpdates", &body, timeout) {
            Ok(Value::Array(updates)) => {
                delay = RETRY_START;
                if let Some(last) = updates.last().and_then(|u| u["update_id"].as_i64()) {
                    offset = offset.max(last + 1);
                }
                if stopping.load(Ordering::SeqCst) {
                    return;
                }
                if !updates.is_empty() && commands.send(Command::Updates(updates)).is_err() {
                    return;
                }
            }
            Ok(_) => {}
            Err(error) if error.class.fatal() => {
                let _ = commands.send(Command::PollFailed(error.class));
                return;
            }
            Err(error) => {
                let wait = error.retry_after.map_or(delay, Duration::from_secs);
                sleep_unless(wait.min(RETRY_MAX), stopping);
                delay = (delay * 2).min(RETRY_MAX);
            }
        }
    }
}

fn sleep_unless(wait: Duration, stopping: &AtomicBool) {
    let until = Instant::now() + wait;
    while Instant::now() < until && !stopping.load(Ordering::SeqCst) {
        std::thread::sleep(TICK);
    }
}

struct Question {
    asked: Elicitation,
    current: usize,
    answers: Vec<Option<String>>,
    selected: BTreeSet<usize>,
    /// Waiting for a typed answer to this question.
    other: Option<usize>,
}

enum Kind {
    Approval,
    Question(Box<Question>),
}

struct Card {
    id: u64,
    message_id: i64,
    deadline: Instant,
    /// The card's text without a status.
    message: Message,
    kind: Kind,
}

struct Test {
    nonce: String,
    message_id: i64,
    deadline: Instant,
}

struct Worker {
    api: Api,
    config: Config,
    on_event: Box<dyn Fn(Event) + Send>,
    /// By nonce.
    cards: HashMap<String, Card>,
    test: Option<Test>,
    /// Completion notifications a reply may answer: message id, session, when sent.
    targets: VecDeque<(i64, String, Instant)>,
}

/// As it is safe to paste or to hand to a program.
fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let clean = |c: char| {
        if c.is_ascii_control() && c != '\n' && c != '\t' {
            ' '
        } else {
            c
        }
    };
    text.chars()
        .map(clean)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Who tapped or wrote, and in which chat.
struct From {
    user: String,
    chat: String,
}

impl Worker {
    fn run(mut self, commands: &Receiver<Command>) {
        loop {
            match commands.recv_timeout(TICK) {
                Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(command) => self.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.expire();
        }
        let nonces: Vec<String> = self.cards.keys().cloned().collect();
        for nonce in nonces {
            self.close(
                &nonce,
                word(self.config.lang, "telegramApprovalStatusSessionEnded"),
            );
        }
    }

    fn word(&self, key: &'static str) -> &'static str {
        word(self.config.lang, key)
    }

    fn emit(&self, event: Event) {
        (self.on_event)(event);
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Ask(id, payload) => self.ask(id, payload),
            Command::Finish(id, why) => {
                let found = (self.cards.iter())
                    .find(|(_, card)| card.id == id)
                    .map(|(nonce, _)| nonce.clone());
                if let Some(nonce) = found {
                    let status = match why {
                        Finished::Elsewhere => "telegramApprovalStatusResolvedElsewhere",
                        Finished::Stopped => "telegramApprovalStatusSessionEnded",
                    };
                    self.close(&nonce, self.word(status));
                }
            }
            Command::Notify(completion) => self.notify(&completion),
            Command::Answer {
                session,
                text,
                done,
            } => {
                if done {
                    self.targets.retain(|(_, of, _)| *of != session);
                }
                let _ = self.send(&format::plain(&text, format::MAX), None);
            }
            Command::Verify => self.verify(),
            Command::Updates(updates) => {
                for update in updates {
                    if let Some(callback) = update.get("callback_query") {
                        self.callback(callback);
                    } else if let Some(message) = update.get("message") {
                        self.message(message);
                    }
                }
            }
            Command::PollFailed(class) => {
                if self.test.take().is_some() {
                    self.emit(Event::Verified(Err(class)));
                }
                self.emit(Event::Stopped(class));
            }
            Command::Stop => {}
        }
    }

    /// Sends HTML, and the plain twin when Telegram cannot parse the HTML.
    fn send(&self, message: &Message, keyboard: Option<Value>) -> Result<i64, ApiError> {
        let mut body = json!({"chat_id": self.config.chat, "text": message.html,
            "parse_mode": "HTML", "disable_web_page_preview": true});
        if let Some(keyboard) = keyboard {
            body["reply_markup"] = json!({"inline_keyboard": keyboard});
        }
        let result = match self.api.call("sendMessage", &body) {
            Err(error) if error.html_parse() => {
                body["text"] = message.plain.clone().into();
                body.as_object_mut().map(|b| b.remove("parse_mode"));
                self.api.call("sendMessage", &body)
            }
            other => other,
        }?;
        result["message_id"].as_i64().ok_or(ApiError {
            class: ErrorClass::Unknown,
            description: String::new(),
            retry_after: None,
        })
    }

    fn edit(&self, message_id: i64, message: &Message, keyboard: Option<Value>) {
        let mut body = json!({"chat_id": self.config.chat, "message_id": message_id,
            "text": message.html, "parse_mode": "HTML", "disable_web_page_preview": true});
        if let Some(keyboard) = keyboard {
            body["reply_markup"] = json!({"inline_keyboard": keyboard});
        }
        if let Err(error) = self.api.call("editMessageText", &body)
            && error.html_parse()
        {
            body["text"] = message.plain.clone().into();
            body.as_object_mut().map(|b| b.remove("parse_mode"));
            let _ = self.api.call("editMessageText", &body);
        }
    }

    fn toast(&self, callback: &Value, text: Option<&str>) {
        let mut body = json!({"callback_query_id": callback["id"]});
        if let Some(text) = text {
            body["text"] = text.into();
        }
        let _ = self.api.call("answerCallbackQuery", &body);
    }

    fn ask(&mut self, id: u64, payload: Payload) {
        let nonce = random_id();
        let (message, keyboard, kind, timeout) = match payload {
            Payload::Approval(approval) => {
                let base = format!("cp:{nonce}");
                let mut rows = vec![json!([
                    {"text": self.word("telegramApprovalButtonAllowOnce"), "callback_data": format!("{base}:a")},
                    {"text": self.word("telegramApprovalButtonDeny"), "callback_data": format!("{base}:d")},
                ])];
                for (index, label) in &approval.suggestions {
                    rows.push(json!([{"text": cut(label, MAX_BUTTON),
                        "callback_data": format!("{base}:s{index}")}]));
                }
                let message = approval_message(&approval);
                (message, rows, Kind::Approval, self.config.approval_timeout)
            }
            Payload::Question(asked) => {
                let count = asked.questions.len();
                let question = Question {
                    asked,
                    current: 0,
                    answers: vec![None; count],
                    selected: BTreeSet::new(),
                    other: None,
                };
                let message = self.question_text(&question, false);
                let keyboard = self.question_keyboard(&nonce, &question);
                let timeout = self.config.question_timeout;
                (
                    message,
                    keyboard,
                    Kind::Question(Box::new(question)),
                    timeout,
                )
            }
        };
        match self.send(&message, Some(Value::Array(keyboard))) {
            Ok(message_id) => {
                let card = Card {
                    id,
                    message_id,
                    deadline: Instant::now() + timeout,
                    message,
                    kind,
                };
                self.cards.insert(nonce, card);
                self.emit(Event::Delivered { id });
            }
            Err(_) => self.emit(Event::Decided { id, decision: None }),
        }
    }

    fn question_text(&self, question: &Question, other: bool) -> Message {
        let asked = &question.asked;
        let shown = &asked.questions[question.current];
        let progress = fill(
            &fill(
                self.word("telegramElicitationProgress"),
                "{current}",
                &(question.current + 1).to_string(),
            ),
            "{total}",
            &asked.questions.len().to_string(),
        );
        let mut lines = vec![crate::text::redact(&asked.title)];
        if !asked.detail.is_empty() {
            lines.push(crate::text::redact(&asked.detail));
        }
        let mut body = vec![progress];
        if !shown.header.is_empty() {
            body.push(crate::text::redact(&shown.header));
        }
        body.push(crate::text::redact(&shown.question));
        lines.push(body.join("\n"));
        if other {
            lines.push(self.word("telegramElicitationOtherPrompt").into());
        }
        format::plain(&lines.join("\n\n"), format::MAX)
    }

    fn question_keyboard(&self, nonce: &str, question: &Question) -> Vec<Value> {
        let base = format!("cq:{nonce}");
        let at = question.current;
        let shown = &question.asked.questions[at];
        let mut rows: Vec<Value> = (shown.options.iter().enumerate())
            .map(|(index, option)| {
                let label = crate::text::redact(&option.label);
                let label = match (shown.multi, question.selected.contains(&index)) {
                    (false, _) => label,
                    (true, true) => format!("☑ {label}"),
                    (true, false) => format!("☐ {label}"),
                };
                json!([{"text": cut(&label, MAX_BUTTON), "callback_data": format!("{base}:o{at}_{index}")}])
            })
            .collect();
        rows.push(json!([{"text": self.word("telegramElicitationOtherButton"),
            "callback_data": format!("{base}:x{at}")}]));
        if shown.multi {
            rows.push(
                json!([{"text": self.word("telegramElicitationConfirmButton"),
                "callback_data": format!("{base}:c{at}")}]),
            );
        }
        let mut nav = Vec::new();
        if at > 0 {
            nav.push(json!({"text": self.word("telegramElicitationBackButton"),
                "callback_data": format!("{base}:b{at}")}));
        }
        nav.push(
            json!({"text": self.word("telegramElicitationTerminalButton"),
            "callback_data": format!("{base}:t")}),
        );
        rows.push(Value::Array(nav));
        rows
    }

    /// Closes a card with a status line; it takes no more taps.
    fn close(&mut self, nonce: &str, status: &str) {
        if let Some(card) = self.cards.remove(nonce) {
            let message = append_status(&card.message, status, format::MAX);
            self.edit(card.message_id, &message, None);
        }
    }

    fn decide(&mut self, nonce: &str, decision: Decision, status: &str) {
        if let Some(id) = self.cards.get(nonce).map(|card| card.id) {
            self.close(nonce, status);
            self.emit(Event::Decided {
                id,
                decision: Some(decision),
            });
        }
    }

    fn expire(&mut self) {
        let now = Instant::now();
        let late: Vec<String> = (self.cards.iter())
            .filter(|(_, card)| card.deadline <= now)
            .map(|(nonce, _)| nonce.clone())
            .collect();
        for nonce in late {
            if let Some(id) = self.cards.get(&nonce).map(|card| card.id) {
                self.close(&nonce, self.word("telegramApprovalStatusTimedOut"));
                self.emit(Event::Decided { id, decision: None });
            }
        }
        if self.test.as_ref().is_some_and(|test| test.deadline <= now) {
            self.test = None;
            self.emit(Event::Verified(Err(ErrorClass::Timeout)));
        }
    }

    fn from(&self, value: &Value, chat: &Value) -> Option<From> {
        let user = id_text(&value["from"]["id"])?;
        let chat = id_text(&chat["id"])?;
        Some(From { user, chat })
    }

    /// Fail closed: a blank recipient authorizes nobody.
    fn allowed(&self, from: &From) -> bool {
        !self.config.user.is_empty()
            && !self.config.chat.is_empty()
            && from.user == self.config.user
            && from.chat == self.config.chat
    }

    fn callback(&mut self, callback: &Value) {
        let data = callback["data"].as_str().unwrap_or_default();
        let from = self.from(callback, &callback["message"]["chat"]);
        let allowed = from.as_ref().is_some_and(|from| self.allowed(from));
        let message_id = callback["message"]["message_id"].as_i64();
        if let Some(nonce) = data.strip_prefix("clawd-test:") {
            return self.test_tap(callback, nonce, allowed);
        }
        let parsed = APPROVAL
            .captures(data)
            .map(|c| (c[1].to_owned(), true))
            .or_else(|| QUESTION.captures(data).map(|c| (c[1].to_owned(), false)));
        let Some((nonce, _)) = parsed else {
            return self.toast(callback, None);
        };
        let matches = (self.cards.get(&nonce))
            .is_some_and(|card| message_id.is_none_or(|m| m == card.message_id));
        if !matches {
            return self.toast(callback, Some(self.word("telegramApprovalToastExpired")));
        }
        if !allowed {
            return self.toast(callback, Some(self.word("telegramApprovalToastNotAllowed")));
        }
        if let Some(c) = APPROVAL.captures(data) {
            let (decision, toast, status) = match &c[2] {
                "a" => (
                    Decision::Allow,
                    "telegramApprovalToastAllowed",
                    "telegramApprovalStatusAllowed",
                ),
                "d" => (
                    Decision::Deny,
                    "telegramApprovalToastDenied",
                    "telegramApprovalStatusDenied",
                ),
                _ => {
                    let Some(index) = c.get(3).and_then(|i| i.as_str().parse().ok()) else {
                        return self.toast(callback, None);
                    };
                    (
                        Decision::Suggestion(index),
                        "telegramApprovalToastApplied",
                        "telegramApprovalStatusApplied",
                    )
                }
            };
            self.toast(callback, Some(self.word(toast)));
            return self.decide(&nonce, decision, self.word(status));
        }
        let Some(c) = QUESTION.captures(data) else {
            return;
        };
        let number = |at: usize| c.get(at).and_then(|m| m.as_str().parse::<usize>().ok());
        let step = if let (Some(q), Some(o)) = (number(3), number(4)) {
            Step::Option(q, o)
        } else if let Some(q) = number(5) {
            Step::Other(q)
        } else if let Some(q) = number(6) {
            Step::CancelOther(q)
        } else if let Some(q) = number(7) {
            Step::Confirm(q)
        } else if let Some(q) = number(8) {
            Step::Back(q)
        } else {
            Step::Terminal
        };
        self.question_step(callback, &nonce, step);
    }

    fn question_step(&mut self, callback: &Value, nonce: &str, step: Step) {
        let lang = self.config.lang;
        let Some(card) = self.cards.get_mut(nonce) else {
            return;
        };
        let Kind::Question(question) = &mut card.kind else {
            return self.toast(
                callback,
                Some(word(lang, "telegramElicitationToastUnavailable")),
            );
        };
        let current = question.current;
        let stale = |q: usize| q != current;
        let mut toast = None;
        match step {
            Step::Terminal => {
                self.toast(
                    callback,
                    Some(word(lang, "telegramElicitationToastTerminal")),
                );
                let status = word(lang, "telegramElicitationTerminalStatus");
                return self.decide(nonce, Decision::Terminal, status);
            }
            Step::Option(q, _) | Step::Other(q) | Step::CancelOther(q) | Step::Confirm(q)
                if stale(q) =>
            {
                return self.toast(
                    callback,
                    Some(word(lang, "telegramElicitationToastExpired")),
                );
            }
            Step::Option(q, o) => {
                let shown = &question.asked.questions[q];
                let Some(option) = shown.options.get(o) else {
                    return self.toast(callback, None);
                };
                if shown.multi {
                    if !question.selected.remove(&o) {
                        question.selected.insert(o);
                    }
                } else {
                    question.answers[q] = Some(option.label.clone());
                    toast = Some(word(lang, "telegramElicitationToastAnswered"));
                    question.advance();
                }
            }
            Step::Confirm(q) => {
                if question.selected.is_empty() {
                    return self.toast(
                        callback,
                        Some(word(lang, "telegramElicitationToastPickAtLeastOne")),
                    );
                }
                let shown = &question.asked.questions[q];
                let labels: Vec<&str> = (question.selected.iter())
                    .filter_map(|o| shown.options.get(*o))
                    .map(|o| o.label.as_str())
                    .collect();
                question.answers[q] = Some(labels.join(", "));
                toast = Some(word(lang, "telegramElicitationToastAnswered"));
                question.advance();
            }
            Step::Other(q) => question.other = Some(q),
            Step::CancelOther(_) => question.other = None,
            Step::Back(q) => {
                if q == 0 || q != current {
                    return self.toast(
                        callback,
                        Some(word(lang, "telegramElicitationToastExpired")),
                    );
                }
                question.current = q - 1;
                question.answers[q - 1] = None;
                question.selected.clear();
                question.other = None;
            }
        }
        self.toast(callback, toast);
        self.after_step(nonce);
    }

    /// Submits the answers once all are there, or shows where the question is now.
    fn after_step(&mut self, nonce: &str) {
        let Some(Card {
            kind: Kind::Question(question),
            message_id,
            ..
        }) = self.cards.get(nonce)
        else {
            return;
        };
        if let Some(answers) = (question.answers.iter().cloned()).collect::<Option<Vec<String>>>() {
            let status = self.word("telegramElicitationSubmittedStatus");
            return self.decide(nonce, Decision::Answers(answers), status);
        }
        let message_id = *message_id;
        let (message, keyboard) = match question.other {
            Some(q) => (
                self.question_text(question, true),
                vec![
                    json!([{"text": self.word("telegramElicitationCancelOtherButton"),
                        "callback_data": format!("cq:{nonce}:z{q}")}]),
                    json!([{"text": self.word("telegramElicitationTerminalButton"),
                        "callback_data": format!("cq:{nonce}:t")}]),
                ],
            ),
            None => (
                self.question_text(question, false),
                self.question_keyboard(nonce, question),
            ),
        };
        self.edit(message_id, &message, Some(Value::Array(keyboard)));
        if let Some(card) = self.cards.get_mut(nonce) {
            card.message = message;
        }
    }

    fn message(&mut self, message: &Value) {
        let text = message["text"].as_str().unwrap_or_default();
        let Some(reply_to) = message["reply_to_message"]["message_id"].as_i64() else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        let Some(from) = self.from(message, &message["chat"]) else {
            return;
        };
        if !self.allowed(&from) {
            return;
        }
        // A typed answer to a question that waits for one.
        let waiting = (self.cards.iter_mut()).find(|(_, card)| {
            card.message_id == reply_to
                && matches!(&card.kind, Kind::Question(q) if q.other.is_some())
        });
        if let Some((nonce, card)) = waiting {
            let nonce = nonce.clone();
            if let Kind::Question(question) = &mut card.kind
                && let Some(q) = question.other.take()
            {
                question.answers[q] = Some(text.trim().to_owned());
                question.advance();
            }
            return self.after_step(&nonce);
        }
        if !self.config.replies {
            return;
        }
        let now = Instant::now();
        self.targets
            .retain(|(_, _, sent)| now.duration_since(*sent) < REPLY_TARGET_AGE);
        let session = (self.targets.iter())
            .find(|(id, ..)| *id == reply_to)
            .map(|(_, session, _)| session.clone());
        if let Some(session) = session {
            self.emit(Event::Reply {
                session,
                text: clean(text),
            });
        } else {
            let unknown = format::plain(self.word("directSendUnmapped"), format::MAX);
            let _ = self.send(&unknown, None);
        }
    }

    fn notify(&mut self, completion: &Completion) {
        let message = format::completion_message(completion, self.config.lang);
        if let Ok(message_id) = self.send(&message, None) {
            self.targets
                .push_back((message_id, completion.session.clone(), Instant::now()));
            while self.targets.len() > MAX_REPLY_TARGETS {
                self.targets.pop_front();
            }
        }
    }

    fn verify(&mut self) {
        if self.test.is_some() {
            return;
        }
        let nonce = random_id();
        let message = format::plain(self.word("telegramTestMessage"), format::MAX);
        let keyboard = json!([[{"text": self.word("telegramTestConfirmButton"),
            "callback_data": format!("clawd-test:{nonce}")}]]);
        match self.send(&message, Some(keyboard)) {
            Ok(message_id) => {
                self.test = Some(Test {
                    nonce,
                    message_id,
                    deadline: Instant::now() + self.config.test_timeout,
                })
            }
            Err(error) => self.emit(Event::Verified(Err(error.class))),
        }
    }

    fn test_tap(&mut self, callback: &Value, nonce: &str, allowed: bool) {
        let matches = self.test.as_ref().is_some_and(|test| test.nonce == nonce);
        if !matches || !allowed {
            let toast = if matches {
                "telegramApprovalToastNotAllowed"
            } else {
                "telegramApprovalToastExpired"
            };
            return self.toast(callback, Some(self.word(toast)));
        }
        self.toast(callback, Some(self.word("telegramApprovalToastAck")));
        if let Some(test) = self.test.take() {
            let body = json!({"chat_id": self.config.chat, "message_id": test.message_id,
                "reply_markup": {"inline_keyboard": []}});
            let _ = self.api.call("editMessageReplyMarkup", &body);
        }
        self.emit(Event::Verified(Ok(())));
    }
}

enum Step {
    Option(usize, usize),
    Other(usize),
    CancelOther(usize),
    Confirm(usize),
    Back(usize),
    Terminal,
}

impl Question {
    /// To the first question without an answer.
    fn advance(&mut self) {
        self.selected.clear();
        self.other = None;
        if let Some(next) = self.answers.iter().position(Option::is_none) {
            self.current = next;
        }
    }
}

fn id_text(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}
