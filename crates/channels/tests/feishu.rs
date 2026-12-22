//! The Feishu/Lark runner against a fake open platform (HTTP) and a fake long connection
//! (WebSocket), ported from the original's `feishu-approval-client` tests. Only the approver's
//! tap on a waiting card decides.

mod common;

use channels::Lang;
use channels::feishu::runner::{Config, Connection, Event, Feishu, Finished};
use channels::feishu::ws::{CONTROL, DATA, Frame, Parts, card_action, service_id};
use channels::remote::{Decision, Entry, Payload, payload};
use common::{Fake, Reply, Seen};
use serde_json::{Value, json};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

const APPROVER: &str = "ou_approver";
const WAIT: Duration = Duration::from_secs(5);

/// A long connection server: frames to push, frames received.
struct Link {
    port: u16,
    push: Sender<Vec<u8>>,
    got: Arc<Mutex<Vec<Frame>>>,
    connections: Arc<AtomicUsize>,
    cut: Arc<AtomicBool>,
}

impl Link {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (push, outbox) = channel::<Vec<u8>>();
        let outbox = Arc::new(Mutex::new(outbox));
        let got: Arc<Mutex<Vec<Frame>>> = Arc::default();
        let connections: Arc<AtomicUsize> = Arc::default();
        let cut: Arc<AtomicBool> = Arc::default();
        let (g, c, x) = (got.clone(), connections.clone(), cut.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let Ok(mut socket) = tungstenite::accept(stream) else {
                    continue;
                };
                c.fetch_add(1, Ordering::SeqCst);
                x.store(false, Ordering::SeqCst);
                socket
                    .get_ref()
                    .set_read_timeout(Some(Duration::from_millis(20)))
                    .unwrap();
                serve(&mut socket, &outbox, &g, &x);
            }
        });
        Self {
            port,
            push,
            got,
            connections,
            cut,
        }
    }

    fn address(&self) -> String {
        format!("ws://127.0.0.1:{}/ws?device_id=d1&service_id=77", self.port)
    }

    fn send(&self, frame: &Frame) {
        self.push.send(frame.encode()).unwrap();
    }

    fn tap(&self, value: Value, operator: &str, form: Option<Value>) {
        let mut action = json!({"value": value, "tag": "button"});
        if let Some(form) = form {
            action["form_value"] = form;
        }
        let event = json!({"schema": "2.0",
            "header": {"event_type": "card.action.trigger", "event_id": "e1"},
            "event": {"operator": {"open_id": operator}, "action": action}});
        self.send(&data_frame(event.to_string().into_bytes(), "m1", 1, 0));
    }

    fn frames(&self) -> Vec<Frame> {
        self.got.lock().unwrap().clone()
    }

    fn wait_for(&self, count: usize, what: impl Fn(&Frame) -> bool) -> Vec<Frame> {
        let until = Instant::now() + WAIT;
        loop {
            let found: Vec<Frame> = self.frames().into_iter().filter(|f| what(f)).collect();
            if found.len() >= count || Instant::now() > until {
                return found;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn serve(
    socket: &mut WebSocket<TcpStream>,
    outbox: &Mutex<Receiver<Vec<u8>>>,
    got: &Mutex<Vec<Frame>>,
    cut: &AtomicBool,
) {
    loop {
        if cut.load(Ordering::SeqCst) {
            return;
        }
        while let Ok(bytes) = outbox.lock().unwrap().try_recv() {
            if socket.send(Message::Binary(bytes.into())).is_err() {
                return;
            }
        }
        match socket.read() {
            Ok(Message::Binary(bytes)) => {
                if let Some(frame) = Frame::decode(&bytes) {
                    got.lock().unwrap().push(frame);
                }
            }
            Ok(Message::Close(_)) => return,
            Ok(_) => {}
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => return,
        }
    }
}

fn data_frame(payload: Vec<u8>, message: &str, sum: usize, seq: usize) -> Frame {
    Frame {
        seq: 5,
        log: 9,
        service: 77,
        method: DATA,
        headers: vec![
            ("type".into(), "event".into()),
            ("message_id".into(), message.into()),
            ("sum".into(), sum.to_string()),
            ("seq".into(), seq.to_string()),
            ("trace_id".into(), "t".into()),
        ],
        payload,
        ..Frame::default()
    }
}

/// The open platform: a token, cards numbered as they are sent, and the endpoint.
struct Platform {
    fake: Fake,
}

impl Platform {
    fn start(link: &Link, fail: impl Fn(&Seen) -> Option<Reply> + Send + Sync + 'static) -> Self {
        let address = link.address();
        let next = AtomicUsize::new(1);
        let fake = Fake::start(move |seen| {
            if let Some(reply) = fail(seen) {
                return reply;
            }
            let path = seen.path.split('?').next().unwrap_or_default();
            match path {
                "/open-apis/auth/v3/tenant_access_token/internal" => Reply::json(
                    200,
                    json!({"code": 0, "tenant_access_token": "t-123", "expire": 7200}),
                ),
                "/callback/ws/endpoint" => Reply::json(
                    200,
                    json!({"code": 0, "data": {"URL": address,
                        "ClientConfig": {"PingInterval": 120}}}),
                ),
                "/open-apis/im/v1/messages" => Reply::json(
                    200,
                    json!({"code": 0, "data": {"message_id":
                        format!("om_{}", next.fetch_add(1, Ordering::SeqCst))}}),
                ),
                "/open-apis/contact/v3/users/batch_get_id" => Reply::json(
                    200,
                    json!({"code": 0, "data": {"user_list": [{"email": "a@b.c", "user_id": "ou_found"}]}}),
                ),
                _ => Reply::json(200, json!({"code": 0})),
            }
        });
        Self { fake }
    }

    fn config(&self) -> Config {
        Config {
            base: self.fake.url(),
            lark: false,
            app_id: "cli_a1".into(),
            app_secret: "secret-value".into(),
            id_type: "open_id".into(),
            approver: APPROVER.into(),
            lang: Lang::English,
            timeout: Duration::from_secs(2),
            test_timeout: Duration::from_millis(600),
        }
    }

    fn cards(&self) -> Vec<Seen> {
        (self.fake.seen_at("/open-apis/im/v1/messages").into_iter())
            .filter(|seen| seen.method == "POST")
            .collect()
    }

    fn patches(&self, message: &str, count: usize) -> Vec<Seen> {
        self.fake
            .wait_for(&format!("/open-apis/im/v1/messages/{message}"), count, WAIT)
    }
}

fn start(config: Config) -> (Feishu, Receiver<Event>) {
    let (send, receive) = channel();
    let send = Mutex::new(send);
    let feishu = Feishu::start(config, move |event| {
        let _ = send.lock().unwrap().send(event);
    });
    (feishu, receive)
}

fn connected(events: &Receiver<Event>) {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if let Ok(Event::Connection(Connection::Connected)) = events.recv_timeout(WAIT) {
            return;
        }
    }
    panic!("never connected");
}

fn next(events: &Receiver<Event>, what: impl Fn(&Event) -> bool) -> Event {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        if let Ok(event) = events.recv_timeout(Duration::from_millis(100))
            && what(&event)
        {
            return event;
        }
    }
    panic!("no such event");
}

fn decided(events: &Receiver<Event>) -> (u64, Option<Decision>) {
    match next(events, |e| matches!(e, Event::Decided { .. })) {
        Event::Decided { id, decision } => (id, decision),
        _ => unreachable!(),
    }
}

fn nothing_decided(events: &Receiver<Event>, within: Duration) {
    let until = Instant::now() + within;
    while Instant::now() < until {
        if let Ok(Event::Decided { .. }) = events.recv_timeout(Duration::from_millis(20)) {
            panic!("decided");
        }
    }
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
            cwd: "/home/me/proj",
            reminder: None,
            review: None,
        },
        Lang::English,
    )
    .unwrap()
}

fn questions() -> Payload {
    let input = json!({"questions": [
        {"question": "Which one?", "header": "Pick", "multiSelect": false,
         "options": [{"label": "A", "description": ""}, {"label": "B", "description": ""}]},
        {"question": "Anything else?", "header": "Notes", "multiSelect": true,
         "options": [{"label": "x", "description": ""}, {"label": "y", "description": ""}]}]});
    payload(
        &Entry {
            agent: "claude-code",
            tool: "AskUserQuestion",
            input: &input,
            suggestions: &[],
            cwd: "/home/me/proj",
            reminder: None,
            review: None,
        },
        Lang::English,
    )
    .unwrap()
}

/// The request id the card carries, read from its first button.
fn request_of(card: &Seen) -> String {
    let content: Value = serde_json::from_str(card.json()["content"].as_str().unwrap()).unwrap();
    let text = content.to_string();
    let at = text.find("\"requestId\":\"").unwrap() + 13;
    text[at..at + text[at..].find('"').unwrap()].to_owned()
}

#[test]
fn frames_round_trip_and_read_known_bytes() {
    let frame = data_frame(b"{\"a\":1}".to_vec(), "m", 1, 0);
    assert_eq!(Frame::decode(&frame.encode()), Some(frame.clone()));
    let mut negative = Frame::ping(-3);
    negative.log_new = Some(300);
    assert_eq!(Frame::decode(&negative.encode()), Some(negative));
    // SeqID 1, LogID 2, service 3, method 1, one header type=event, payload "x".
    let bytes = [
        0x08, 1, 0x10, 2, 0x18, 3, 0x20, 1, 0x2a, 0x0d, 0x0a, 4, b't', b'y', b'p', b'e', 0x12, 5,
        b'e', b'v', b'e', b'n', b't', 0x42, 1, b'x',
    ];
    let read = Frame::decode(&bytes).unwrap();
    assert_eq!(
        (read.seq, read.log, read.service, read.method),
        (1, 2, 3, DATA)
    );
    assert_eq!(read.header("type"), Some("event"));
    assert_eq!(read.payload, b"x");
    assert_eq!(Frame::decode(&[0x2a, 0x20, 1]), None, "truncated");
    assert_eq!(service_id("wss://x/ws?device_id=1&service_id=42"), 42);
    assert_eq!(service_id("wss://x/ws"), 0);
}

#[test]
fn split_events_are_joined_and_old_shapes_read() {
    let mut parts = Parts::default();
    let whole = br#"{"schema":"2.0","header":{"event_type":"card.action.trigger"},"event":{"action":{"value":{"a":1}}}}"#;
    let (a, b) = whole.split_at(20);
    assert_eq!(parts.add(&data_frame(b.to_vec(), "m", 2, 1)), None);
    let joined = parts.add(&data_frame(a.to_vec(), "m", 2, 0)).unwrap();
    assert_eq!(joined, whole);
    let action = card_action(&joined).unwrap();
    assert_eq!(action["action"]["value"]["a"], 1);
    assert_eq!(action["event_type"], "card.action.trigger");
    let other = br#"{"schema":"2.0","header":{"event_type":"im.message.receive_v1"},"event":{}}"#;
    assert_eq!(card_action(other), None);
    assert_eq!(card_action(b"not json"), None);
    assert!(card_action(br#"{"action":{"value":{}}}"#).is_some());
}

#[test]
fn the_approver_decides_and_others_do_not() {
    let link = Link::start();
    let platform = Platform::start(&link, |_| None);
    let (feishu, events) = start(platform.config());
    connected(&events);
    let endpoint = platform.fake.seen_at("/callback/ws/endpoint");
    assert_eq!(endpoint[0].json()["AppID"], "cli_a1");
    let pings = link.wait_for(1, |f| {
        f.method == CONTROL && f.header("type") == Some("ping")
    });
    assert_eq!(pings[0].service, 77);

    feishu.approve(1, bash());
    next(&events, |e| *e == Event::Delivered { id: 1 });
    let cards = platform.cards();
    assert_eq!(cards[0].header("authorization"), Some("Bearer t-123"));
    assert!(cards[0].path.ends_with("receive_id_type=open_id"));
    assert_eq!(cards[0].json()["receive_id"], APPROVER);
    assert_eq!(cards[0].json()["msg_type"], "interactive");
    assert!(
        !cards[0].body.contains("npm test"),
        "the command never leaves"
    );
    let request = request_of(&cards[0]);
    assert!(
        request.starts_with("fs_") && request.len() == 27,
        "{request}"
    );

    link.tap(
        json!({"requestId": request, "decision": "allow"}),
        "ou_someone_else",
        None,
    );
    link.tap(
        json!({"requestId": request, "decision": "maybe"}),
        APPROVER,
        None,
    );
    link.tap(
        json!({"requestId": "fs_000000000000000000000000", "decision": "allow"}),
        APPROVER,
        None,
    );
    nothing_decided(&events, Duration::from_millis(300));
    // Every data frame is acknowledged with 200.
    let acks = link.wait_for(3, |f| f.method == DATA);
    assert!(acks.iter().all(|f| f.header("biz_rt").is_some()));
    assert_eq!(
        serde_json::from_slice::<Value>(&acks[0].payload).unwrap()["code"],
        200
    );

    link.tap(
        json!({"requestId": request, "decision": "suggestion:0"}),
        APPROVER,
        None,
    );
    assert_eq!(decided(&events), (1, Some(Decision::Suggestion(0))));
    let patch = platform.patches("om_1", 1);
    assert_eq!(patch[0].method, "PATCH");
    // A second tap on a closed card decides nothing.
    link.tap(
        json!({"requestId": request, "decision": "deny"}),
        APPROVER,
        None,
    );
    nothing_decided(&events, Duration::from_millis(300));
}

#[test]
fn questions_step_through_and_submit_every_answer() {
    let link = Link::start();
    let platform = Platform::start(&link, |_| None);
    let (feishu, events) = start(platform.config());
    connected(&events);
    feishu.approve(2, questions());
    next(&events, |e| *e == Event::Delivered { id: 2 });
    let request = request_of(&platform.cards()[0]);
    assert!(request.starts_with("fsq_"));
    let step = |index: u64, last: bool| json!({"requestId": request, "kind": "elicitation-step", "questionIndex": index, "final": last});
    // Submitting the last one with the first unanswered goes back to the first.
    link.tap(step(1, true), APPROVER, Some(json!({"q_1": ["0", "1"]})));
    let shown = platform.patches("om_1", 1);
    assert!(
        shown[0].json()["content"]
            .as_str()
            .unwrap()
            .contains("elicitation_form_0")
    );
    link.tap(step(0, true), APPROVER, Some(json!({"q_0": "1"})));
    assert_eq!(
        decided(&events),
        (2, Some(Decision::Answers(vec!["B".into(), "x, y".into()])))
    );
}

#[test]
fn a_question_can_go_back_and_to_the_terminal() {
    let link = Link::start();
    let platform = Platform::start(&link, |_| None);
    let (feishu, events) = start(platform.config());
    connected(&events);
    feishu.approve(3, questions());
    next(&events, |e| *e == Event::Delivered { id: 3 });
    let request = request_of(&platform.cards()[0]);
    link.tap(
        json!({"requestId": request, "kind": "elicitation-step", "questionIndex": 0, "final": false}),
        APPROVER,
        Some(json!({"q_0_other": "typed"})),
    );
    let shown = platform.patches("om_1", 1);
    assert!(
        shown[0].json()["content"]
            .as_str()
            .unwrap()
            .contains("elicitation_form_1")
    );
    link.tap(
        json!({"requestId": request, "kind": "elicitation-back", "questionIndex": 1}),
        APPROVER,
        None,
    );
    let shown = platform.patches("om_1", 2);
    let content = shown[1].json()["content"].as_str().unwrap().to_owned();
    assert!(content.contains("elicitation_form_0") && content.contains("typed"));
    nothing_decided(&events, Duration::from_millis(200));
    link.tap(
        json!({"requestId": request, "decision": "terminal"}),
        APPROVER,
        None,
    );
    assert_eq!(decided(&events), (3, Some(Decision::Terminal)));
}

#[test]
fn a_card_resolved_elsewhere_closes_and_takes_no_more_taps() {
    let link = Link::start();
    let platform = Platform::start(&link, |_| None);
    let (feishu, events) = start(platform.config());
    connected(&events);
    feishu.approve(4, bash());
    next(&events, |e| *e == Event::Delivered { id: 4 });
    let request = request_of(&platform.cards()[0]);
    feishu.finish(4, Finished::Elsewhere);
    let patch = platform.patches("om_1", 1);
    assert!(
        patch[0].json()["content"]
            .as_str()
            .unwrap()
            .contains("blue")
    );
    link.tap(
        json!({"requestId": request, "decision": "allow"}),
        APPROVER,
        None,
    );
    nothing_decided(&events, Duration::from_millis(300));
}

#[test]
fn a_failed_send_decides_nothing_and_a_stale_token_is_renewed() {
    let link = Link::start();
    let tokens = Arc::new(AtomicUsize::new(0));
    let sends = Arc::new(AtomicUsize::new(0));
    let (t, s) = (tokens.clone(), sends.clone());
    let platform = Platform::start(&link, move |seen| {
        let path = seen.path.split('?').next().unwrap_or_default();
        if path == "/open-apis/auth/v3/tenant_access_token/internal" {
            t.fetch_add(1, Ordering::SeqCst);
        }
        if path == "/open-apis/im/v1/messages" {
            return match s.fetch_add(1, Ordering::SeqCst) {
                0 => Some(Reply::json(
                    200,
                    json!({"code": 99_991_663, "msg": "token expired"}),
                )),
                1 => None,
                _ => Some(Reply::json(400, json!({"code": 230_001, "msg": "bad"}))),
            };
        }
        None
    });
    let (feishu, events) = start(platform.config());
    connected(&events);
    feishu.approve(5, bash());
    next(&events, |e| *e == Event::Delivered { id: 5 });
    assert_eq!(tokens.load(Ordering::SeqCst), 2, "renewed once");
    feishu.approve(6, bash());
    assert_eq!(decided(&events), (6, None));
}

#[test]
fn a_dropped_connection_reconnects_and_decides_nothing() {
    let link = Link::start();
    let platform = Platform::start(&link, |_| None);
    let mut config = platform.config();
    config.timeout = Duration::from_secs(1);
    let (feishu, events) = start(config);
    connected(&events);
    feishu.approve(7, bash());
    next(&events, |e| *e == Event::Delivered { id: 7 });
    link.cut.store(true, Ordering::SeqCst);
    next(&events, |e| {
        matches!(e, Event::Connection(Connection::Retrying(_)))
    });
    nothing_decided(&events, Duration::from_millis(200));
    connected(&events);
    assert!(link.connections.load(Ordering::SeqCst) >= 2);
    // The card still waits, and the approver can still answer it.
    let request = request_of(&platform.cards()[0]);
    link.tap(
        json!({"requestId": request, "decision": "deny"}),
        APPROVER,
        None,
    );
    assert_eq!(decided(&events), (7, Some(Decision::Deny)));
}

#[test]
fn the_settings_test_card_reports_the_button_or_silence() {
    let link = Link::start();
    let platform = Platform::start(&link, |_| None);
    let (feishu, events) = start(platform.config());
    connected(&events);
    feishu.verify();
    let until = Instant::now() + WAIT;
    while platform.cards().is_empty() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
    let request = request_of(&platform.cards()[0]);
    link.tap(
        json!({"requestId": request, "decision": "deny"}),
        APPROVER,
        None,
    );
    assert_eq!(
        next(&events, |e| matches!(e, Event::Verified(_))),
        Event::Verified(Ok(false))
    );
    feishu.verify();
    assert_eq!(
        next(&events, |e| matches!(e, Event::Verified(_))),
        Event::Verified(Err("no-button-response".into()))
    );
}

#[test]
fn lookup_finds_a_person_by_email() {
    let link = Link::start();
    let platform = Platform::start(&link, |seen| {
        (seen.json()["emails"][0] == "missing@b.c")
            .then(|| Reply::json(200, json!({"code": 99_991_672, "msg": "no scope"})))
    });
    let config = platform.config();
    assert_eq!(
        channels::feishu::runner::lookup(&config, "a@b.c").unwrap(),
        "ou_found"
    );
    let error = channels::feishu::runner::lookup(&config, "missing@b.c").unwrap_err();
    assert_eq!(error.code, "missing-contact-scope");
    let seen = platform
        .fake
        .seen_at("/open-apis/contact/v3/users/batch_get_id");
    assert!(seen[0].path.ends_with("user_id_type=open_id"));
}
