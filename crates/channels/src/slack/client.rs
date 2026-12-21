//! Sends Slack messages, as the original's `slack-notify-client.js`: two serial lanes (finished
//! sessions, and permissions waiting at the desk) so a rate-limited completion never holds back a
//! permission; retries only what can succeed later, honouring Retry-After within a cap; bounded
//! lanes that drop the oldest waiting message; and a queued message is dropped rather than sent
//! to a destination that changed after it was written. The configured credentials are scrubbed
//! from every body before it leaves.

use super::format::{self, Message, Permission};
use super::settings::{Credentials, Transport, normalize, readiness, transport};
use crate::Lang;
use crate::completion::{Seen, Tracker};
use crate::http::{Failure, Http, Reply};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const WEBHOOK_HOST: &str = "https://hooks.slack.com";
const API_HOST: &str = "https://slack.com";

pub struct Options {
    /// Where `https://slack.com` requests go; a fake server in tests.
    pub api: String,
    /// Where `https://hooks.slack.com` requests go; a fake server in tests.
    pub hooks: String,
    pub timeout: Duration,
    /// Per lane, counting the one being sent.
    pub max_queue: usize,
    pub max_attempts: u32,
    pub retry_base: Duration,
    pub max_retry: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            api: API_HOST.into(),
            hooks: WEBHOOK_HOST.into(),
            timeout: Duration::from_secs(10),
            max_queue: 50,
            max_attempts: 4,
            retry_base: Duration::from_secs(1),
            max_retry: Duration::from_secs(30),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Done,
    Error,
    Permission,
}

/// How one automatic message ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub kind: Kind,
    /// The session, for completions.
    pub id: String,
    /// `Ok`, or a stable code: `queue-full`, `stale-config`, `disabled`, `cancelled`,
    /// `unauthorized`, `not-found`, `rate-limited`, `network`, `timeout`, `http-NNN`, `slack-…`.
    pub result: Result<(), String>,
}

type Relevant = Arc<dyn Fn() -> bool + Send + Sync>;

struct Item {
    kind: Kind,
    id: String,
    key: String,
    message: Message,
    destination: String,
    relevant: Option<Relevant>,
    attempts: u32,
}

#[derive(Default)]
struct Lane {
    queue: VecDeque<Item>,
    active: bool,
}

struct Current {
    config: Value,
    credentials: Credentials,
    lang: Lang,
}

struct Shared {
    options: Options,
    http: Http,
    current: Mutex<Current>,
    tracker: Mutex<Tracker>,
    lanes: [Mutex<Lane>; 2],
    wake: [Condvar; 2],
    stop: AtomicBool,
    report: Box<dyn Fn(Report) + Send + Sync>,
}

pub struct Slack {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl Slack {
    pub fn start(options: Options, report: impl Fn(Report) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            options,
            http: Http::new(),
            current: Mutex::new(Current {
                config: normalize(None),
                credentials: Credentials::default(),
                lang: Lang::English,
            }),
            tracker: Mutex::default(),
            lanes: Default::default(),
            wake: Default::default(),
            stop: AtomicBool::new(false),
            report: Box::new(report),
        });
        let threads = (0..2)
            .map(|lane| {
                let shared = shared.clone();
                std::thread::Builder::new()
                    .name(format!("slack-lane-{lane}"))
                    .spawn(move || drain(&shared, lane))
                    .expect("slack thread")
            })
            .collect();
        Self { shared, threads }
    }

    /// The `slackNotify` settings, the Keychain's credentials and the language.
    pub fn configure(&self, config: &Value, credentials: Credentials, lang: Lang) {
        let mut current = self.shared.current.lock().unwrap();
        current.config = config.clone();
        current.credentials = credentials;
        current.lang = lang;
    }

    /// Records what is already history, so it is never sent.
    pub fn prime(&self, sessions: &[Seen]) {
        self.shared.tracker.lock().unwrap().prime(sessions);
    }

    /// Queues the completions the snapshot shows for the first time.
    pub fn sessions(&self, sessions: &[Seen]) {
        let (config, destination, lang) = self.shared.context();
        let enabled = config["enabled"] == true;
        let sendable = enabled && destination.is_some();
        let fresh = self.shared.tracker.lock().unwrap().scan(sessions, |seen| {
            let gate = if seen.completion.interrupted {
                "notifyOnError"
            } else {
                "notifyOnDone"
            };
            sendable && config[gate] == true
        });
        let Some((_, key)) = destination else {
            return;
        };
        for seen in fresh {
            let kind = if seen.completion.interrupted {
                Kind::Error
            } else {
                Kind::Done
            };
            self.shared.enqueue(Item {
                kind,
                id: seen.id().into(),
                key: seen.key(),
                message: format::completion(&seen.completion, lang),
                destination: key.clone(),
                relevant: None,
                attempts: 0,
            });
        }
    }

    /// Queues the heads-up for a permission; `relevant` says whether it still waits. Returns
    /// why nothing was queued.
    pub fn permission(
        &self,
        permission: &Permission,
        relevant: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Result<(), &'static str> {
        let (config, destination, lang) = self.shared.context();
        if config["enabled"] != true || config["notifyOnPermission"] != true {
            return Err("disabled");
        }
        let Some((_, key)) = destination else {
            return Err("not-configured");
        };
        self.shared.enqueue(Item {
            kind: Kind::Permission,
            id: String::new(),
            key: String::new(),
            message: format::permission(permission, lang),
            destination: key,
            relevant: Some(Arc::new(relevant)),
            attempts: 0,
        });
        Ok(())
    }

    /// The Settings "send test" button: works while notifications are off, sends once, and
    /// returns the transport's name or a stable code. Blocks for up to the timeout.
    pub fn send_test(&self) -> Result<&'static str, String> {
        let (config, credentials, lang) = {
            let current = self.shared.current.lock().unwrap();
            (
                normalize(Some(&current.config)),
                current.credentials.clone(),
                current.lang,
            )
        };
        let Some(transport) = transport(&config, &credentials) else {
            let reason = match readiness(
                &json!({"enabled": true, "channelId": config["channelId"]}),
                &credentials,
            ) {
                Err(reason) => reason,
                Ok(_) => "not-configured",
            };
            return Err(reason.into());
        };
        self.shared
            .send(&transport, &credentials, &format::test(lang))
            .map(|_| transport.name())
            .map_err(|failure| failure.code)
    }

    /// Whether both lanes are empty and idle, waiting up to `within`.
    pub fn wait_idle(&self, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        loop {
            let idle = (self.shared.lanes.iter()).all(|lane| {
                let lane = lane.lock().unwrap();
                lane.queue.is_empty() && !lane.active
            });
            if idle {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Slack {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        for (lane, wake) in self.shared.lanes.iter().zip(&self.shared.wake) {
            let _guard = lane.lock().unwrap();
            wake.notify_all();
        }
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

struct SendFailure {
    code: String,
    retry_after: Option<Duration>,
}

fn failure(code: impl Into<String>) -> SendFailure {
    SendFailure {
        code: code.into(),
        retry_after: None,
    }
}

fn transport_code(failure: Failure) -> &'static str {
    match failure {
        Failure::Timeout => "timeout",
        Failure::Network | Failure::Malformed => "network",
    }
}

/// The original's `classifyHttpStatus`.
pub fn http_code(status: u16) -> String {
    match status {
        429 => "rate-limited".into(),
        401 | 403 => "unauthorized".into(),
        404 => "not-found".into(),
        _ => format!("http-{status}"),
    }
}

/// The original's `classifySlackApiError`.
pub fn api_code(error: &str) -> String {
    let raw = error.trim().to_lowercase();
    match raw.as_str() {
        "ratelimited" | "rate_limited" => return "rate-limited".into(),
        "invalid_auth" | "not_authed" | "token_revoked" | "account_inactive" => {
            return "unauthorized".into();
        }
        _ => {}
    }
    let mut normalized = String::new();
    let mut dash = false;
    for c in raw.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' {
            normalized.push(c);
            dash = false;
        } else if !dash {
            normalized.push('-');
            dash = true;
        }
    }
    let trimmed: String = normalized.trim_matches('-').chars().take(64).collect();
    format!(
        "slack-{}",
        if trimmed.is_empty() {
            "error"
        } else {
            &trimmed
        }
    )
}

/// The original's `isRetryableErrorClass`.
pub fn retryable(code: &str) -> bool {
    matches!(
        code,
        "rate-limited"
            | "network"
            | "timeout"
            | "no-transport"
            | "slack-internal_error"
            | "slack-service_unavailable"
            | "slack-fatal_error"
            | "slack-request_timeout"
    ) || code
        .strip_prefix("http-")
        .and_then(|n| n.parse::<u16>().ok())
        .is_some_and(|n| n >= 500)
}

fn signature(transport: &Transport) -> String {
    let source = match transport {
        Transport::Webhook(url) => json!(["webhook", url]),
        Transport::Bot(token, channel) => json!(["bot", token, channel]),
    };
    Sha256::digest(source.to_string().as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The configured credentials never leave in a body.
fn scrub(body: Value, credentials: &Credentials) -> Value {
    let values: Vec<&str> = [&credentials.webhook, &credentials.bot_token]
        .into_iter()
        .filter_map(|v| v.as_deref())
        .filter(|v| v.encode_utf16().count() >= 12)
        .collect();
    if values.is_empty() {
        return body;
    }
    let mut text = body.to_string();
    let mut touched = false;
    for value in values {
        // As JSON text, so a value with quotes or backslashes is matched as it is written.
        let encoded = Value::from(value).to_string();
        let inner = &encoded[1..encoded.len() - 1];
        if text.contains(inner) {
            text = text.replace(inner, "<redacted:slack-credential>");
            touched = true;
        }
    }
    if !touched {
        return body;
    }
    serde_json::from_str(&text).unwrap_or(body)
}

impl Shared {
    fn context(&self) -> (Value, Option<(Transport, String)>, Lang) {
        let current = self.current.lock().unwrap();
        let config = normalize(Some(&current.config));
        let destination = transport(&current.config, &current.credentials).map(|t| {
            let key = signature(&t);
            (t, key)
        });
        (config, destination, current.lang)
    }

    fn lane(&self, kind: Kind) -> usize {
        usize::from(kind == Kind::Permission)
    }

    fn enqueue(&self, item: Item) {
        let index = self.lane(item.kind);
        let capacity = self.options.max_queue.max(1);
        let dropped = {
            let mut lane = self.lanes[index].lock().unwrap();
            let dropped = if lane.queue.len() + usize::from(lane.active) >= capacity {
                match lane.queue.pop_front() {
                    Some(oldest) => {
                        lane.queue.push_back(item);
                        Some(oldest)
                    }
                    None => Some(item),
                }
            } else {
                lane.queue.push_back(item);
                None
            };
            self.wake[index].notify_all();
            dropped
        };
        if let Some(item) = dropped {
            self.settle(&item, Err("queue-full".into()));
        }
    }

    fn settle(&self, item: &Item, result: Result<(), String>) {
        if item.kind != Kind::Permission {
            self.tracker.lock().unwrap().settle(&item.id, &item.key);
        }
        (self.report)(Report {
            kind: item.kind,
            id: item.id.clone(),
            result,
        });
    }

    fn url(&self, url: &str) -> String {
        match url.strip_prefix(WEBHOOK_HOST) {
            Some(rest) => format!("{}{rest}", self.options.hooks),
            None => url.into(),
        }
    }

    fn send(
        &self,
        transport: &Transport,
        credentials: &Credentials,
        message: &Message,
    ) -> Result<(), SendFailure> {
        let mut payload = Map::new();
        if let Transport::Bot(_, channel) = transport {
            payload.insert("channel".into(), channel.as_str().into());
        }
        payload.insert("text".into(), message.text.as_str().into());
        payload.insert("blocks".into(), Value::Array(message.blocks.clone()));
        payload.insert("unfurl_links".into(), false.into());
        payload.insert("unfurl_media".into(), false.into());
        let body = scrub(Value::Object(payload), credentials);
        let timeout = self.options.timeout;
        let cap = |reply: &Reply| reply.retry_after.map(|d| d.min(self.options.max_retry));
        match transport {
            Transport::Webhook(url) => {
                let reply = (self.http)
                    .post_json(&self.url(url), &[], &body, timeout)
                    .map_err(|f| failure(transport_code(f)))?;
                if !reply.ok() {
                    return Err(SendFailure {
                        code: http_code(reply.status),
                        retry_after: cap(&reply),
                    });
                }
                Ok(())
            }
            Transport::Bot(token, _) => {
                let url = format!("{}/api/chat.postMessage", self.options.api);
                let auth = format!("Bearer {token}");
                let reply = (self.http)
                    .post_json(&url, &[("Authorization", &auth)], &body, timeout)
                    .map_err(|f| failure(transport_code(f)))?;
                if !reply.ok() {
                    return Err(SendFailure {
                        code: http_code(reply.status),
                        retry_after: cap(&reply),
                    });
                }
                match reply.json.get("ok") {
                    Some(Value::Bool(true)) => Ok(()),
                    Some(Value::Bool(false)) => Err(SendFailure {
                        code: api_code(reply.json["error"].as_str().unwrap_or_default()),
                        retry_after: cap(&reply),
                    }),
                    _ => Err(failure("bad-response")),
                }
            }
        }
    }

    /// Waits until stopped or `wait` passes; true when stopped.
    fn pause(&self, lane: usize, wait: Duration) -> bool {
        let deadline = Instant::now() + wait;
        let mut guard = self.lanes[lane].lock().unwrap();
        while !self.stop.load(Ordering::SeqCst) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            guard = self.wake[lane].wait_timeout(guard, left).unwrap().0;
        }
        true
    }

    /// One attempt for the item at the head of a lane: `None` when it is settled.
    fn attempt(&self, item: &mut Item) -> Option<Duration> {
        if let Some(relevant) = &item.relevant
            && !relevant()
        {
            self.settle(item, Err("cancelled".into()));
            return None;
        }
        let (config, credentials) = {
            let current = self.current.lock().unwrap();
            (current.config.clone(), current.credentials.clone())
        };
        let destination = transport(&config, &credentials);
        if destination.as_ref().map(signature).as_deref() != Some(item.destination.as_str()) {
            self.settle(item, Err("stale-config".into()));
            return None;
        }
        let config = normalize(Some(&config));
        let gate = match item.kind {
            Kind::Done => "notifyOnDone",
            Kind::Error => "notifyOnError",
            Kind::Permission => "notifyOnPermission",
        };
        if config["enabled"] != true || config[gate] != true {
            self.settle(item, Err("disabled".into()));
            return None;
        }
        let transport = destination.expect("checked above");
        let failure = match self.send(&transport, &credentials, &item.message) {
            Ok(()) => {
                self.settle(item, Ok(()));
                return None;
            }
            Err(failure) => failure,
        };
        if !retryable(&failure.code) {
            self.settle(item, Err(failure.code));
            return None;
        }
        item.attempts += 1;
        if item.attempts >= self.options.max_attempts.max(1) {
            self.settle(item, Err(failure.code));
            return None;
        }
        let backoff = (self.options.retry_base)
            .saturating_mul(1 << (item.attempts - 1).min(16))
            .min(self.options.max_retry);
        Some(
            failure
                .retry_after
                .filter(|d| !d.is_zero())
                .unwrap_or(backoff),
        )
    }
}

fn drain(shared: &Shared, index: usize) {
    loop {
        let mut item = {
            let mut lane = shared.lanes[index].lock().unwrap();
            loop {
                if shared.stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(item) = lane.queue.pop_front() {
                    lane.active = true;
                    break item;
                }
                lane = shared.wake[index].wait(lane).unwrap();
            }
        };
        while let Some(wait) = shared.attempt(&mut item) {
            if shared.pause(index, wait) {
                return;
            }
        }
        shared.lanes[index].lock().unwrap().active = false;
    }
}
