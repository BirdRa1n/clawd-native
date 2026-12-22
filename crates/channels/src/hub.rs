//! Every channel behind one door, for the app: starts and stops each as its settings and secrets
//! allow, sends each asked permission to the approval channels (Telegram, Feishu / Lark), a
//! notice to Slack and a read-only card to the phone, and turns the first explicit decision into
//! the request's outcome. Completions go to Telegram and Slack, sessions to the phone and
//! Discord.
//!
//! Channels answer on their own threads through `on_note`; the app hands each note back to
//! [`Hub::settle`] on its own thread. A drop, a timeout or an answer that cannot apply is no
//! decision: the bubble, another channel or the agent decides.

use crate::Lang;
use crate::completion::{Seen, Tracker};
use crate::discord::{self, Presence};
use crate::feishu::runner::{self as feishu_runner, Feishu};
use crate::feishu::settings as feishu_settings;
use crate::phone::{self, Phone};
use crate::remote::{self, Decision, Entry, Outcome, Payload, Race, Verdict};
use crate::secrets::{Secrets, account};
use crate::slack::client::{Options as SlackOptions, Slack};
use crate::slack::format::Permission as SlackPermission;
use crate::slack::settings as slack_settings;
use crate::telegram::runner::{self as telegram_runner, Telegram};
use crate::telegram::settings as telegram_settings;
use crate::text::redact;
use clawd_core::permission::Request;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// What a channel tells the app, from any thread.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// An approval channel settled a request: with a decision, or with none.
    Decided {
        channel: Channel,
        id: u64,
        decision: Option<Decision>,
    },
    /// A channel's state line changed (`running`, `connecting`, or a stable error code).
    Status { channel: Channel, status: String },
    /// A Settings test finished: `Ok` or a code safe to show.
    Tested {
        channel: Channel,
        result: Result<(), String>,
    },
    /// The owner answered a completion notification of this session: see [`Hub::replied`].
    Reply { session: String, text: String },
}

/// What became of a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replied {
    /// Codex took it.
    Queued,
    /// It is on this computer's clipboard.
    Copied,
    /// The session went on meanwhile.
    Changed,
    Failed,
    /// It may have been delivered.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    Telegram,
    Feishu,
    Slack,
    Phone,
    Discord,
}

/// A session as the app's snapshot shows it, for every channel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub id: String,
    pub agent: String,
    /// The agent's display name.
    pub agent_name: String,
    pub state: String,
    pub title: String,
    pub folder: String,
    pub headless: bool,
    /// `done` or `interrupted`, or empty.
    pub badge: String,
    pub event: String,
    pub event_at: u64,
    pub updated_at: u64,
}

/// Where the hub keeps and finds things; tests point them at temporary folders and fakes.
pub struct Places {
    /// `mobile-devices.json`.
    pub devices: PathBuf,
    pub phone_port: u16,
    pub discord_sockets: Vec<PathBuf>,
    pub telegram_api: Option<String>,
    pub feishu_base: Option<String>,
    pub slack: SlackOptions,
}

type OnNote = Arc<dyn Fn(Note) + Send + Sync>;

struct Asked {
    request: Request,
    agent: String,
    /// The phone's own id for it.
    phone: Option<String>,
}

pub struct Hub {
    secrets: Arc<dyn Secrets>,
    on_note: OnNote,
    places: Places,
    lang: Lang,
    telegram: Option<(Value, Telegram)>,
    feishu: Option<(feishu_runner::Config, Feishu)>,
    slack: Arc<Slack>,
    phone: Option<Phone>,
    discord: Option<(discord::Settings, Presence)>,
    race: Race,
    asked: HashMap<u64, Asked>,
    /// Telegram's completions; Slack keeps its own.
    told: Tracker,
    telegram_completions: bool,
    sessions: Vec<Session>,
}

fn chat_of(target: &str) -> String {
    let key = telegram_settings::session_key(target);
    let rest = key.strip_prefix("telegram:").unwrap_or(&key);
    rest.split(':').next().unwrap_or_default().to_owned()
}

impl Hub {
    pub fn new(
        secrets: Arc<dyn Secrets>,
        places: Places,
        on_note: impl Fn(Note) + Send + Sync + 'static,
    ) -> Self {
        let on_note: OnNote = Arc::new(on_note);
        let slack_note = on_note.clone();
        let slack_options = SlackOptions {
            api: places.slack.api.clone(),
            hooks: places.slack.hooks.clone(),
            ..SlackOptions::default()
        };
        let slack = Arc::new(Slack::start(slack_options, move |report| {
            if let Err(code) = report.result {
                slack_note(Note::Status {
                    channel: Channel::Slack,
                    status: code,
                });
            }
        }));
        Self {
            secrets,
            on_note,
            places,
            lang: Lang::English,
            telegram: None,
            feishu: None,
            slack,
            phone: None,
            discord: None,
            race: Race::default(),
            asked: HashMap::new(),
            told: Tracker::default(),
            telegram_completions: false,
            sessions: Vec::new(),
        }
    }

    fn note(&self, note: Note) {
        (self.on_note)(note);
    }

    fn status(&self, channel: Channel, status: &str) {
        self.note(Note::Status {
            channel,
            status: status.into(),
        });
    }

    /// Starts, restarts or stops each channel for these settings and the secrets saved now.
    pub fn configure(&mut self, settings: &Map<String, Value>, lang: Lang) {
        let get = |key: &str| settings.get(key).cloned().unwrap_or(Value::Null);
        self.lang = lang;
        self.configure_telegram(&get("tgApproval"));
        self.configure_feishu(&get("feishuApproval"));
        self.configure_slack(&get("slackNotify"));
        self.configure_phone(
            get("mobilePreviewEnabled") == true,
            get("mobilePermissionPreviewEnabled") == true,
        );
        self.configure_discord(&get("discordPresence"));
    }

    /// Reads a secret only for a channel that is on, so a run with every channel off never
    /// touches the Keychain.
    fn secret(&self, config: &Value, account: &str) -> Option<String> {
        (config["enabled"] == true)
            .then(|| self.secrets.get(account))
            .flatten()
    }

    fn configure_telegram(&mut self, config: &Value) {
        let token = self
            .secret(config, account::TELEGRAM_TOKEN)
            .unwrap_or_default();
        let ready = telegram_settings::readiness(config, !token.trim().is_empty());
        let wanted = ready.map(|normalized| {
            let mut runner = telegram_runner::Config::new(
                token.trim(),
                normalized["allowedTgUserId"].as_str().unwrap_or_default(),
                &chat_of(normalized["targetSessionKey"].as_str().unwrap_or_default()),
                self.lang,
            );
            runner.replies = normalized["r3DirectSendEnabled"] == true;
            if let Some(api) = &self.places.telegram_api {
                runner.api = api.clone();
            }
            (normalized, runner)
        });
        match wanted {
            Err(reason) => {
                self.telegram_completions = false;
                if self.telegram.take().is_some() || reason != "disabled" {
                    self.status(Channel::Telegram, reason);
                }
            }
            Ok((normalized, runner)) => {
                self.telegram_completions = normalized["notifyOnComplete"] == true
                    || normalized["r3DirectSendEnabled"] == true;
                let mut signature = normalized.clone();
                signature["token"] = crate::secrets::mask(&runner.token).into();
                signature["lang"] = format!("{:?}", self.lang).into();
                if self.telegram.as_ref().is_some_and(|(s, _)| *s == signature) {
                    return;
                }
                let note = self.on_note.clone();
                let telegram = Telegram::start(runner, move |event| match event {
                    telegram_runner::Event::Decided { id, decision } => note(Note::Decided {
                        channel: Channel::Telegram,
                        id,
                        decision,
                    }),
                    telegram_runner::Event::Verified(result) => note(Note::Tested {
                        channel: Channel::Telegram,
                        result: result.map_err(|class| format!("{class:?}")),
                    }),
                    telegram_runner::Event::Stopped(class) => note(Note::Status {
                        channel: Channel::Telegram,
                        status: format!("{class:?}"),
                    }),
                    telegram_runner::Event::Reply { session, text } => {
                        note(Note::Reply { session, text })
                    }
                    telegram_runner::Event::Delivered { .. } => {}
                });
                self.telegram = Some((signature, telegram));
                self.told = Tracker::default();
                let seen = self.completions();
                self.told.prime(&seen);
                self.status(Channel::Telegram, "running");
            }
        }
    }

    fn configure_feishu(&mut self, config: &Value) {
        let credentials = feishu_settings::Credentials {
            app_id: self
                .secret(config, account::FEISHU_APP_ID)
                .unwrap_or_default(),
            app_secret: self
                .secret(config, account::FEISHU_APP_SECRET)
                .unwrap_or_default(),
            platform: self
                .secret(config, account::FEISHU_PLATFORM)
                .unwrap_or_default(),
        };
        match feishu_settings::readiness(config, &credentials) {
            Err(reason) => {
                if self.feishu.take().is_some() || reason != "disabled" {
                    self.status(Channel::Feishu, reason);
                }
            }
            Ok(ready) => {
                let mut runner = feishu_runner::Config::new(&ready, self.lang);
                if let Some(base) = &self.places.feishu_base {
                    runner.base = base.clone();
                }
                if self.feishu.as_ref().is_some_and(|(c, _)| *c == runner) {
                    return;
                }
                let note = self.on_note.clone();
                let feishu = Feishu::start(runner.clone(), move |event| match event {
                    feishu_runner::Event::Decided { id, decision } => note(Note::Decided {
                        channel: Channel::Feishu,
                        id,
                        decision,
                    }),
                    feishu_runner::Event::Connection(connection) => note(Note::Status {
                        channel: Channel::Feishu,
                        status: match connection {
                            feishu_runner::Connection::Connecting => "connecting".into(),
                            feishu_runner::Connection::Connected => "running".into(),
                            feishu_runner::Connection::Retrying(code) => code,
                        },
                    }),
                    feishu_runner::Event::Verified(result) => note(Note::Tested {
                        channel: Channel::Feishu,
                        result: result.map(|_| ()),
                    }),
                    feishu_runner::Event::Delivered { .. } => {}
                });
                self.feishu = Some((runner, feishu));
            }
        }
    }

    fn configure_slack(&mut self, config: &Value) {
        let credentials = slack_settings::Credentials {
            webhook: self.secret(config, account::SLACK_WEBHOOK),
            bot_token: self.secret(config, account::SLACK_TOKEN),
        };
        let normalized = slack_settings::normalize(Some(config));
        let ready = slack_settings::readiness(&normalized, &credentials);
        self.slack.configure(&normalized, credentials, self.lang);
        match ready {
            Ok(_) => self.status(Channel::Slack, "running"),
            Err("disabled") => {}
            Err(reason) => self.status(Channel::Slack, reason),
        }
    }

    fn configure_phone(&mut self, enabled: bool, permissions: bool) {
        if !enabled {
            if self.phone.take().is_some() {
                self.status(Channel::Phone, "off");
            }
            return;
        }
        if self.phone.is_none() {
            let mut options = phone::server::Options::new(self.places.devices.clone(), self.lang);
            options.port = self.places.phone_port;
            match Phone::start(options) {
                Ok(started) => {
                    self.phone = Some(started);
                    self.status(Channel::Phone, "running");
                }
                Err(_) => return self.status(Channel::Phone, "port-busy"),
            }
            self.phone_sessions();
        }
        if let Some(phone) = &self.phone {
            phone.set_permissions_shown(permissions);
        }
    }

    fn configure_discord(&mut self, config: &Value) {
        match discord::readiness(config) {
            Err(_) => self.discord = None,
            Ok(settings) => match &self.discord {
                Some((current, presence)) if *current != settings => {
                    presence.configure(settings.clone());
                    self.discord.as_mut().unwrap().0 = settings;
                }
                Some(_) => {}
                None => {
                    let presence = Presence::start(
                        settings.clone(),
                        self.places.discord_sockets.clone(),
                        discord::Timing::default(),
                    );
                    presence.sessions(self.discord_sessions());
                    self.discord = Some((settings, presence));
                }
            },
        }
    }

    /// Saves a secret from Settings to the Keychain, or removes it when empty.
    pub fn save_secret(
        &self,
        account: &str,
        secret: &str,
    ) -> Result<(), crate::secrets::StoreError> {
        let secret = secret.trim();
        if secret.is_empty() {
            self.secrets.delete(account)
        } else {
            self.secrets.set(account, secret)
        }
    }

    /// Settings' *Save* of Feishu's app credentials: the App ID, the secret and the platform
    /// they belong to, so a later switch of platform is caught.
    pub fn save_feishu_credentials(
        &self,
        app_id: &str,
        app_secret: &str,
        platform: &str,
    ) -> Result<(), crate::secrets::StoreError> {
        let platform = if platform == "lark" { "lark" } else { "feishu" };
        self.save_secret(account::FEISHU_APP_ID, app_id)?;
        self.save_secret(account::FEISHU_APP_SECRET, app_secret)?;
        self.save_secret(account::FEISHU_PLATFORM, platform)
    }

    /// Settings' *Save* of an approver typed by hand: `feishuApproval` bound to the app whose
    /// credentials are saved now, as the original binds a manual approver.
    /// `found`: a person found by email, not typed.
    pub fn bind_feishu_approver(&self, config: &Value, found: bool) -> Value {
        let mut bound = feishu_settings::normalize(Some(config));
        let approver = bound["approverId"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_owned();
        let app_id = self.secrets.get(account::FEISHU_APP_ID).unwrap_or_default();
        let platform = self
            .secrets
            .get(account::FEISHU_PLATFORM)
            .unwrap_or_default();
        if approver.is_empty() || app_id.is_empty() {
            bound["approverSource"] = "none".into();
            bound["approverBoundPlatform"] = "".into();
            bound["approverBoundAppId"] = "".into();
        } else {
            bound["approverId"] = approver.into();
            bound["approverSource"] = if found { "lookup" } else { "manual" }.into();
            bound["approverBoundPlatform"] = platform.into();
            bound["approverBoundAppId"] = app_id.into();
        }
        bound
    }

    /// Tells the owner, where they wrote it, what became of their reply.
    pub fn replied(&self, session: &str, how: Replied) {
        let Some((_, telegram)) = &self.telegram else {
            return;
        };
        let words = match how {
            Replied::Queued => "directSendAckQueued",
            Replied::Copied => "directSendAckCopied",
            Replied::Changed => "directSendSessionChanged",
            Replied::Failed | Replied::Unknown => "directSendAckFailed",
        };
        let tag = crate::telegram::format::session_tag(session);
        let text = crate::fill(crate::word(self.lang, words), "{session}", &tag);
        let done = matches!(how, Replied::Queued | Replied::Unknown);
        telegram.answer(session.into(), text, done);
    }

    /// What finds a person by email with the saved app, or why it cannot.
    pub fn feishu_lookup(&self, config: &Value) -> Result<feishu_runner::Config, &'static str> {
        let get = |account| self.secrets.get(account).unwrap_or_default();
        let credentials = feishu_settings::Credentials {
            app_id: get(account::FEISHU_APP_ID),
            app_secret: get(account::FEISHU_APP_SECRET),
            platform: get(account::FEISHU_PLATFORM),
        };
        // Everything but the person, who is what is looked for.
        let mut whole = feishu_settings::normalize(Some(config));
        for (key, value) in [
            ("enabled", true.into()),
            ("idType", "open_id".into()),
            ("approverId", "ou_none".into()),
            ("approverSource", "lookup".into()),
            ("approverBoundPlatform", credentials.platform.trim().into()),
            ("approverBoundAppId", credentials.app_id.trim().into()),
        ] {
            whole[key] = value;
        }
        let ready = feishu_settings::readiness(&whole, &credentials)?;
        let mut runner = feishu_runner::Config::new(&ready, self.lang);
        if let Some(base) = &self.places.feishu_base {
            runner.base = base.clone();
        }
        Ok(runner)
    }

    /// Which secrets are saved, never their value.
    pub fn has_secret(&self, account: &str) -> bool {
        self.saved_secret(account).is_some()
    }

    pub fn saved_secret(&self, account: &str) -> Option<String> {
        (self.secrets.get(account)).filter(|secret| !secret.trim().is_empty())
    }

    /// Sends a request to every channel that takes it. Returns how many may decide it.
    /// `remote_only`: no bubble waits for it, so when every channel settled without a
    /// decision it is left to the agent.
    pub fn ask(&mut self, id: u64, entry: &Entry, request: &Request, remote_only: bool) -> usize {
        let Some(payload) = remote::payload(entry, self.lang) else {
            return 0;
        };
        let mut deciders = 0;
        if let Some((_, telegram)) = &self.telegram {
            telegram.approve(id, payload.clone());
            deciders += 1;
        }
        if let Some((_, feishu)) = &self.feishu {
            feishu.approve(id, payload.clone());
            deciders += 1;
        }
        let slack = SlackPermission::from_payload(&payload, false);
        let _ = self.slack.permission(&slack, || true);
        let phone = self.phone.as_ref().and_then(|phone| match &payload {
            Payload::Approval(approval) => {
                let shown = phone::Shown {
                    request_id: phone::server::request_id(),
                    agent_id: entry.agent.into(),
                    tool_name: approval.tool.clone(),
                    summary: redact(&approval.summary),
                    folder: remote::folder_name(entry.cwd).into(),
                    presented_at: phone::store::now_ms(),
                };
                let request_id = shown.request_id.clone();
                phone.permission_shown(shown);
                Some(request_id)
            }
            Payload::Question(_) => None,
        });
        self.asked.insert(
            id,
            Asked {
                request: request.clone(),
                agent: entry.agent.into(),
                phone,
            },
        );
        if deciders > 0 {
            self.race.start(id, deciders, remote_only);
        }
        deciders
    }

    /// A channel's note about a request. `Apply` and `Leave` end it everywhere else.
    pub fn settle(&mut self, id: u64, decision: Option<Decision>) -> Verdict {
        let Some(asked) = self.asked.get(&id) else {
            return Verdict::Wait;
        };
        let outcome = decision.and_then(|d| remote::outcome(&asked.request, &asked.agent, &d));
        let verdict = self.race.settle(id, outcome);
        if verdict != Verdict::Wait {
            let decided = matches!(verdict, Verdict::Apply(Outcome::Choose(_)));
            self.close(id, decided);
        }
        verdict
    }

    /// Whether some channel that can answer a permission is on.
    pub fn can_decide(&self) -> bool {
        self.telegram.is_some() || self.feishu.is_some()
    }

    /// Decided at the desk, or withdrawn by the agent: the cards close everywhere.
    pub fn finish(&mut self, id: u64, decided: bool) {
        self.race.finish(id);
        self.close(id, decided);
    }

    fn close(&mut self, id: u64, decided: bool) {
        let Some(asked) = self.asked.remove(&id) else {
            return;
        };
        if let Some((_, telegram)) = &self.telegram {
            telegram.finish(id, telegram_runner::Finished::Elsewhere);
        }
        if let Some((_, feishu)) = &self.feishu {
            feishu.finish(id, feishu_runner::Finished::Elsewhere);
        }
        if let (Some(phone), Some(request)) = (&self.phone, asked.phone) {
            let reason = if decided { "resolved" } else { "cancelled" };
            phone.permission_gone(&request, reason, decided);
        }
    }

    pub fn is_waiting(&self, id: u64) -> bool {
        self.race.is_running(id)
    }

    fn completions(&self) -> Vec<Seen> {
        (self.sessions.iter())
            .map(|s| Seen {
                completion: crate::telegram::format::Completion {
                    session: s.id.clone(),
                    title: (!s.title.is_empty()).then(|| s.title.clone()),
                    agent: s.agent.clone(),
                    folder: (!s.folder.is_empty()).then(|| s.folder.clone()),
                    host: None,
                    interrupted: s.badge == "interrupted",
                },
                finished: s.badge == "done" || s.badge == "interrupted",
                headless: s.headless,
                event: s.event.clone(),
                at: s.event_at.to_string(),
            })
            .collect()
    }

    fn discord_sessions(&self) -> Vec<discord::Seen> {
        (self.sessions.iter())
            .map(|s| discord::Seen {
                state: s.state.clone(),
                badge: s.badge.clone(),
                completion_ack: false,
                agent_id: s.agent.clone(),
                agent_name: s.agent_name.clone(),
                folder: s.folder.clone(),
                headless: s.headless,
                hidden: false,
            })
            .collect()
    }

    fn phone_sessions(&self) {
        let Some(phone) = &self.phone else { return };
        let previews: Vec<phone::Preview> = (self.sessions.iter())
            .filter(|s| !s.headless)
            .map(|s| phone::Preview {
                session_id: s.id.clone(),
                agent_id: s.agent.clone(),
                title: redact(&s.title),
                basename: remote::folder_name(&s.folder).into(),
                state: s.state.clone(),
                updated_at: s.updated_at,
                recent: if s.event.is_empty() {
                    Vec::new()
                } else {
                    vec![(s.event.clone(), s.event_at, s.state.clone())]
                },
            })
            .collect();
        phone.sessions(&previews);
    }

    /// The sessions now: completions to Telegram and Slack, the list to the phone, the busiest
    /// to Discord.
    pub fn sessions(&mut self, sessions: Vec<Session>) {
        if self.sessions == sessions {
            return;
        }
        self.sessions = sessions;
        let seen = self.completions();
        let wanted = self.telegram_completions;
        for fresh in self.told.scan(&seen, |_| wanted) {
            if let Some((_, telegram)) = &self.telegram {
                telegram.notify(fresh.completion.clone());
            }
            self.told.settle(fresh.id(), &fresh.key());
        }
        self.slack.sessions(&seen);
        self.phone_sessions();
        if let Some((_, presence)) = &self.discord {
            presence.sessions(self.discord_sessions());
        }
    }

    /// The pet's state now, for Discord's mirror.
    pub fn visual(&self, state: &str) {
        if let Some((_, presence)) = &self.discord {
            presence.visual(state);
        }
    }

    /// The Settings test of a channel; its result comes as [`Note::Tested`].
    pub fn test(&self, channel: Channel) {
        match channel {
            Channel::Telegram => match &self.telegram {
                Some((_, telegram)) => telegram.verify(),
                None => self.note(Note::Tested {
                    channel,
                    result: Err("disabled".into()),
                }),
            },
            Channel::Feishu => match &self.feishu {
                Some((_, feishu)) => feishu.verify(),
                None => self.note(Note::Tested {
                    channel,
                    result: Err("disabled".into()),
                }),
            },
            Channel::Slack => {
                let slack = self.slack.clone();
                let note = self.on_note.clone();
                std::thread::spawn(move || {
                    let result = slack.send_test().map(|_| ());
                    note(Note::Tested { channel, result });
                });
            }
            Channel::Phone | Channel::Discord => {}
        }
    }

    pub fn phone(&self) -> Option<&Phone> {
        self.phone.as_ref()
    }
}
