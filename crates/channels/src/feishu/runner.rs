//! Runs Feishu/Lark approval: keeps the long connection open, sends a card per request, and
//! turns the approver's taps into decisions, as the original's `FeishuApprovalClient`.
//!
//! Only a tap by the configured approver, on a card still waiting, decides. A dropped connection,
//! a failed send or a malformed tap decides nothing.

use super::api::{Api, ApiError};
use super::cards::{self, Answers, Context, Ended, Pick, Questions, Source, Step};
use super::ws::{CONTROL, DATA, Frame, Parts, card_action, service_id};
use crate::Lang;
use crate::remote::{Approval, Decision, Payload};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

const TICK: Duration = Duration::from_millis(200);
const RETRY_START: Duration = Duration::from_secs(2);
const RETRY_MAX: Duration = Duration::from_secs(60);
const STACK: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// `https://open.feishu.cn`, `https://open.larksuite.com`, or a fake in tests.
    pub base: String,
    pub lark: bool,
    pub app_id: String,
    pub app_secret: String,
    /// How the approver id is written: `open_id`, `user_id` or `union_id`.
    pub id_type: String,
    pub approver: String,
    pub lang: Lang,
    pub timeout: Duration,
    pub test_timeout: Duration,
}

impl Config {
    pub fn new(ready: &super::settings::Ready, lang: Lang) -> Self {
        let lark = ready.platform == "lark";
        Self {
            base: (if lark {
                super::api::LARK
            } else {
                super::api::FEISHU
            })
            .into(),
            lark,
            app_id: ready.app_id.clone(),
            app_secret: ready.app_secret.clone(),
            id_type: ready.id_type.clone(),
            approver: ready.approver.clone(),
            lang,
            timeout: Duration::from_secs(ready.timeout_seconds),
            test_timeout: Duration::from_secs(60),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Connected,
    /// Lost or refused; trying again. Carries a code safe to show.
    Retrying(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Connection(Connection),
    /// A request settled: with the approver's decision, or with none.
    Decided {
        id: u64,
        decision: Option<Decision>,
    },
    /// Its card reached Feishu.
    Delivered {
        id: u64,
    },
    /// The Settings test card: the button pressed (allow or deny), or a code.
    Verified(Result<bool, String>),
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
    Verify,
    Tap(serde_json::Value),
    Stop,
}

pub struct Feishu {
    commands: Sender<Command>,
    stopping: Arc<AtomicBool>,
}

impl Feishu {
    pub fn start(config: Config, on_event: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let (commands, receive) = channel();
        let stopping = Arc::new(AtomicBool::new(false));
        let api = Arc::new(Api::new(
            &config.base,
            &config.app_id,
            &config.app_secret,
            config.timeout,
        ));
        let on_event: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(on_event);
        let (link_api, link_send, link_stop, link_event) = (
            api.clone(),
            commands.clone(),
            stopping.clone(),
            on_event.clone(),
        );
        let _ = std::thread::Builder::new()
            .name("feishu-link".into())
            .stack_size(STACK)
            .spawn(move || link(&link_api, &link_send, &link_stop, &*link_event));
        let worker = Worker {
            api,
            cx: Context {
                lang: config.lang,
                lark: config.lark,
            },
            config,
            on_event,
            cards: HashMap::new(),
            test: None,
        };
        let _ = std::thread::Builder::new()
            .name("feishu".into())
            .stack_size(STACK)
            .spawn(move || worker.run(&receive));
        Self { commands, stopping }
    }

    /// Sends a card for this request; its outcome comes back as [`Event::Decided`].
    pub fn approve(&self, id: u64, payload: Payload) {
        let _ = self.commands.send(Command::Ask(id, payload));
    }

    /// The request no longer waits: its card says so and stops taking taps.
    pub fn finish(&self, id: u64, why: Finished) {
        let _ = self.commands.send(Command::Finish(id, why));
    }

    /// Sends the Settings test card; [`Event::Verified`] tells how it went.
    pub fn verify(&self) {
        let _ = self.commands.send(Command::Verify);
    }
}

impl Drop for Feishu {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        let _ = self.commands.send(Command::Stop);
    }
}

/// Finds the person behind an email, for the Settings lookup button. Blocks.
pub fn lookup(config: &Config, email: &str) -> Result<String, ApiError> {
    Api::new(
        &config.base,
        &config.app_id,
        &config.app_secret,
        config.timeout,
    )
    .open_id_by_email(email)
}

fn sleep_unless(wait: Duration, stopping: &AtomicBool) {
    let until = Instant::now() + wait;
    while Instant::now() < until && !stopping.load(Ordering::SeqCst) {
        std::thread::sleep(TICK.min(until.saturating_duration_since(Instant::now())));
    }
}

fn set_timeout(socket: &WebSocket<MaybeTlsStream<TcpStream>>, wait: Duration) {
    let stream: &TcpStream = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream,
        MaybeTlsStream::NativeTls(stream) => stream.get_ref(),
        _ => return,
    };
    let _ = stream.set_read_timeout(Some(wait));
}

/// Keeps the long connection up until stopped, passing card taps to the worker.
fn link(
    api: &Api,
    commands: &Sender<Command>,
    stopping: &AtomicBool,
    on_event: &(dyn Fn(Event) + Send + Sync),
) {
    let mut delay = RETRY_START;
    while !stopping.load(Ordering::SeqCst) {
        on_event(Event::Connection(Connection::Connecting));
        let failure = match api.endpoint() {
            Err(error) => error.to_string(),
            Ok((address, ping)) => match tungstenite::connect(address.as_str()) {
                Err(_) => "ws-connect".into(),
                Ok((mut socket, _)) => {
                    on_event(Event::Connection(Connection::Connected));
                    delay = RETRY_START;
                    serve(&mut socket, service_id(&address), ping, commands, stopping);
                    let _ = socket.close(None);
                    "connection-lost".into()
                }
            },
        };
        if stopping.load(Ordering::SeqCst) {
            return;
        }
        on_event(Event::Connection(Connection::Retrying(failure)));
        sleep_unless(delay, stopping);
        delay = (delay * 2).min(RETRY_MAX);
    }
}

fn serve(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    service: i32,
    ping: Duration,
    commands: &Sender<Command>,
    stopping: &AtomicBool,
) {
    set_timeout(socket, TICK);
    let mut parts = Parts::default();
    let mut next_ping = Instant::now();
    while !stopping.load(Ordering::SeqCst) {
        if Instant::now() >= next_ping {
            if socket
                .send(Message::Binary(Frame::ping(service).encode().into()))
                .is_err()
            {
                return;
            }
            next_ping = Instant::now() + ping;
        }
        let message = match socket.read() {
            Ok(message) => message,
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue;
            }
            Err(_) => return,
        };
        let bytes = match message {
            Message::Binary(bytes) => bytes,
            Message::Close(_) => return,
            _ => continue,
        };
        let Some(frame) = Frame::decode(&bytes) else {
            continue;
        };
        if frame.method == CONTROL || frame.method != DATA {
            continue;
        }
        let started = Instant::now();
        let kind = frame.header("type").unwrap_or_default().to_owned();
        let tap = match parts.add(&frame) {
            Some(payload) if kind == "event" || kind == "card" => card_action(&payload),
            _ => None,
        };
        let ack = frame.ack(started.elapsed().as_millis());
        if socket.send(Message::Binary(ack.encode().into())).is_err() {
            return;
        }
        if let Some(tap) = tap
            && commands.send(Command::Tap(tap)).is_err()
        {
            return;
        }
    }
}

enum Waiting {
    Approval(Approval),
    Question {
        questions: Questions,
        position: usize,
        answers: Answers,
    },
}

enum Next {
    Show(usize),
    Decide(Decision, Ended),
}

struct Card {
    id: u64,
    message: Arc<Mutex<String>>,
    waiting: Waiting,
}

struct Test {
    request: String,
    approval: Approval,
    message: String,
    deadline: Instant,
}

struct Worker {
    api: Arc<Api>,
    config: Config,
    cx: Context,
    on_event: Arc<dyn Fn(Event) + Send + Sync>,
    /// By request id.
    cards: HashMap<String, Card>,
    test: Option<Test>,
}

fn request_id(prefix: &str) -> String {
    let mut bytes = [0u8; 12];
    if getrandom::fill(&mut bytes).is_err() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        bytes.copy_from_slice(&nanos.to_le_bytes()[..12]);
    }
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{prefix}_{hex}")
}

impl Worker {
    fn run(mut self, commands: &Receiver<Command>) {
        loop {
            match commands.recv_timeout(TICK) {
                Ok(Command::Ask(id, payload)) => self.ask(id, payload),
                Ok(Command::Finish(id, why)) => self.finish(id, why),
                Ok(Command::Verify) => self.verify(),
                Ok(Command::Tap(event)) => self.tap(&event),
                Ok(Command::Stop) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    self.stop();
                    return;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            if let Some(test) = &self.test
                && Instant::now() >= test.deadline
            {
                let test = self.test.take().expect("checked");
                self.update(
                    &test.message,
                    &cards::approval_status(&test.approval, &Ended::Cancelled, None, None, self.cx),
                );
                (self.on_event)(Event::Verified(Err("no-button-response".into())));
            }
        }
    }

    fn emit(&self, event: Event) {
        (self.on_event)(event);
    }

    fn update(&self, message: &str, card: &serde_json::Value) {
        if !message.is_empty() {
            // Best effort: the decision already stands.
            let _ = self.api.update_card(message, card);
        }
    }

    fn ask(&mut self, id: u64, payload: Payload) {
        let (request, card, waiting) = match payload {
            Payload::Approval(approval) => {
                let request = request_id("fs");
                let Some(card) = cards::approval(&approval, &request, self.cx) else {
                    self.emit(Event::Decided { id, decision: None });
                    return;
                };
                (request, card, Waiting::Approval(approval))
            }
            Payload::Question(elicitation) => {
                let request = request_id("fsq");
                let Some(questions) = Questions::new(&elicitation) else {
                    self.emit(Event::Decided { id, decision: None });
                    return;
                };
                let card = cards::questions(&questions, &request, 0, &Answers::new(), self.cx);
                let waiting = Waiting::Question {
                    questions,
                    position: 0,
                    answers: Answers::new(),
                };
                (request, card, waiting)
            }
        };
        match (self.api).send_card(&self.config.id_type, &self.config.approver, &card) {
            Ok(message) => {
                self.cards.insert(
                    request,
                    Card {
                        id,
                        message: Arc::new(Mutex::new(message)),
                        waiting,
                    },
                );
                self.emit(Event::Delivered { id });
            }
            Err(_) => self.emit(Event::Decided { id, decision: None }),
        }
    }

    fn closing(&self, card: &Card, ended: &Ended, source: Option<Source>) {
        let message = card.message.lock().unwrap().clone();
        let closed = match &card.waiting {
            Waiting::Approval(approval) => {
                cards::approval_status(approval, ended, source, None, self.cx)
            }
            Waiting::Question { questions, .. } => {
                cards::questions_status(questions, ended, source, self.cx)
            }
        };
        self.update(&message, &closed);
    }

    fn finish(&mut self, id: u64, why: Finished) {
        let Some(request) = (self.cards.iter())
            .find(|(_, card)| card.id == id)
            .map(|(request, _)| request.clone())
        else {
            return;
        };
        let card = self.cards.remove(&request).expect("found");
        let source = (why == Finished::Elsewhere).then_some(Source::Desktop);
        self.closing(&card, &Ended::Cancelled, source);
    }

    fn stop(&mut self) {
        for (_, card) in std::mem::take(&mut self.cards) {
            self.closing(&card, &Ended::Cancelled, None);
            self.emit(Event::Decided {
                id: card.id,
                decision: None,
            });
        }
    }

    fn verify(&mut self) {
        let approval = Approval {
            title: crate::word(self.config.lang, "feishuCardTestTitle").into(),
            detail: crate::word(self.config.lang, "feishuCardTestDetail").into(),
            fields: Vec::new(),
            suggestions: Vec::new(),
            agent: String::new(),
            tool: String::new(),
            folder: String::new(),
            summary: String::new(),
        };
        let request = request_id("fs");
        let card = cards::approval(&approval, &request, self.cx).expect("a title");
        match (self.api).send_card(&self.config.id_type, &self.config.approver, &card) {
            Ok(message) => {
                self.test = Some(Test {
                    request,
                    approval,
                    message,
                    deadline: Instant::now() + self.config.test_timeout,
                });
            }
            Err(error) => self.emit(Event::Verified(Err(format!("card-send-failed: {error}")))),
        }
    }

    fn tap(&mut self, event: &serde_json::Value) {
        let request = cards::tap_request(event);
        if let Some(test) = &self.test
            && test.request == request
        {
            let Some(tap) = cards::approval_tap(event, &self.config.id_type) else {
                return;
            };
            if tap.operator != self.config.approver {
                return;
            }
            let allowed = match tap.what {
                Pick::Allow => true,
                Pick::Deny => false,
                _ => return,
            };
            let test = self.test.take().expect("checked");
            let ended = if allowed { Ended::Allow } else { Ended::Deny };
            self.update(
                &test.message,
                &cards::approval_status(
                    &test.approval,
                    &ended,
                    Some(Source::Feishu),
                    None,
                    self.cx,
                ),
            );
            self.emit(Event::Verified(Ok(allowed)));
            return;
        }
        let approver = self.config.approver.clone();
        let id_type = self.config.id_type.clone();
        let Some(card) = self.cards.get_mut(&request) else {
            return;
        };
        let next = match &mut card.waiting {
            Waiting::Approval(_) => {
                let Some(tap) = cards::approval_tap(event, &id_type) else {
                    return;
                };
                if tap.operator != approver {
                    return;
                }
                match tap.what {
                    Pick::Allow => Next::Decide(Decision::Allow, Ended::Allow),
                    Pick::Deny => Next::Decide(Decision::Deny, Ended::Deny),
                    Pick::Terminal => Next::Decide(Decision::Terminal, Ended::Terminal),
                    Pick::Suggestion(index) => {
                        Next::Decide(Decision::Suggestion(index), Ended::Suggestion)
                    }
                }
            }
            Waiting::Question {
                questions,
                position,
                answers,
            } => {
                let Some(tap) = cards::question_tap(event, &questions.asked, &id_type) else {
                    return;
                };
                if tap.operator != approver {
                    return;
                }
                let last = questions.asked.len() - 1;
                match tap.what {
                    Step::Terminal => Next::Decide(Decision::Terminal, Ended::Terminal),
                    Step::Back(at) => Next::Show(usize::try_from(at - 1).unwrap_or(0).min(last)),
                    Step::Answer {
                        position: at,
                        last: is_last,
                        answers: given,
                    } => {
                        answers.extend(given);
                        let missing = (questions.asked.iter())
                            .position(|q| answers.get(&q.index).is_none_or(String::is_empty));
                        if !is_last {
                            Next::Show(usize::try_from(at + 1).unwrap_or(*position + 1).min(last))
                        } else if let Some(missing) = missing {
                            Next::Show(missing)
                        } else {
                            let all = (questions.asked.iter())
                                .map(|q| answers[&q.index].clone())
                                .collect();
                            Next::Decide(Decision::Answers(all), Ended::Submitted)
                        }
                    }
                }
            }
        };
        match next {
            Next::Show(at) => {
                let Waiting::Question {
                    questions,
                    position,
                    answers,
                } = &mut card.waiting
                else {
                    return;
                };
                *position = at;
                let shown = cards::questions(questions, &request, at, answers, self.cx);
                let message = card.message.lock().unwrap().clone();
                self.update(&message, &shown);
            }
            Next::Decide(decision, ended) => {
                let card = self.cards.remove(&request).expect("found");
                self.emit(Event::Decided {
                    id: card.id,
                    decision: Some(decision),
                });
                self.closing(&card, &ended, Some(Source::Feishu));
            }
        }
    }
}
