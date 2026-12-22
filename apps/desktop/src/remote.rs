//! The remote channels, through `channels::hub`: the app's sessions and permission requests in,
//! each channel's first decision back as the bubble's choice. Secrets come from the Keychain.

use channels::Lang;
use channels::feishu::runner::Config as FeishuApp;
use channels::hub::{Channel, Hub, Note, Places, Replied, Session};
use channels::remote::{Entry, Held, Verdict};
use channels::secrets::Keychain;
use clawd_core::SessionView;
use clawd_core::hud::Badge;
use clawd_core::permission::Request;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// The settings the channels read.
pub const KEYS: [&str; 6] = [
    "tgApproval",
    "feishuApproval",
    "slackNotify",
    "mobilePreviewEnabled",
    "mobilePermissionPreviewEnabled",
    "discordPresence",
];

pub struct Channels {
    hub: RefCell<Hub>,
    /// The last state line of each, by its name.
    states: RefCell<HashMap<&'static str, String>>,
}

pub(crate) fn agent_name(agent: &str) -> String {
    match agents::registry::find(agent) {
        Some(known) => known.name.clone(),
        None => crate::tools::custom_name(agent).unwrap_or_else(|| agent.to_owned()),
    }
}

/// `offset` turns the machine's time into wall-clock milliseconds.
fn session(view: &SessionView, offset: u64) -> Session {
    Session {
        id: view.id.clone(),
        agent: view.agent.clone(),
        agent_name: agent_name(&view.agent),
        state: view.state.name().into(),
        title: view.title.clone().unwrap_or_default(),
        folder: view.folder.clone().unwrap_or_default(),
        headless: view.headless,
        badge: match view.badge {
            Badge::Done => "done".into(),
            Badge::Interrupted => "interrupted".into(),
            Badge::Running | Badge::Idle => String::new(),
        },
        event: view.event.clone(),
        event_at: view.event_at + offset,
        updated_at: view.updated_at + offset,
    }
}

impl Channels {
    /// `on_note` runs on the channels' threads: it must hand the note to the main thread.
    pub fn new(own: &Path, on_note: impl Fn(Note) + Send + Sync + 'static) -> Self {
        let places = Places {
            devices: own.join("mobile-devices.json"),
            phone_port: channels::phone::server::DEFAULT_PORT,
            discord_sockets: channels::discord::socket_paths(),
            telegram_api: None,
            feishu_base: None,
            slack: Default::default(),
        };
        Self {
            hub: RefCell::new(Hub::new(Arc::new(Keychain), places, on_note)),
            states: RefCell::default(),
        }
    }

    pub fn configure(&self, settings: Map<String, Value>, portuguese: bool) {
        let lang = if portuguese {
            Lang::Portuguese
        } else {
            Lang::English
        };
        self.hub.borrow_mut().configure(&settings, lang);
    }

    /// A request with a bubble on screen goes to the channels too.
    pub fn asked(
        &self,
        id: u64,
        request: &Request,
        view: Option<&SessionView>,
        (reminder, review): (Option<Held>, Option<Option<String>>),
        remote_only: bool,
    ) {
        let agent = (request.agent.as_deref())
            .or(view.map(|v| v.agent.as_str()))
            .unwrap_or("claude-code");
        let cwd = view.and_then(|v| v.folder.as_deref()).unwrap_or_default();
        let entry = Entry {
            agent,
            tool: &request.tool,
            input: &request.input,
            suggestions: &request.suggestions,
            cwd,
            reminder,
            review,
        };
        self.hub.borrow_mut().ask(id, &entry, request, remote_only);
    }

    pub fn can_decide(&self) -> bool {
        self.hub.borrow().can_decide()
    }

    /// Decided at the desk, or withdrawn by the agent.
    pub fn finish(&self, id: u64, decided: bool) {
        self.hub.borrow_mut().finish(id, decided);
    }

    /// A note on the main thread: the request's verdict, when it is one.
    pub fn note(&self, note: Note) -> Option<(u64, Verdict)> {
        match note {
            Note::Decided { id, decision, .. } => {
                Some((id, self.hub.borrow_mut().settle(id, decision)))
            }
            Note::Status { channel, status } => {
                eprintln!("channels: {} {status}", name(channel));
                self.states.borrow_mut().insert(name(channel), status);
                None
            }
            Note::Tested { channel, result } => {
                let result = result.err().unwrap_or_else(|| "ok".into());
                eprintln!("channels: {} test {result}", name(channel));
                None
            }
            // The app's: see `App::reply_to`.
            Note::Reply { .. } => None,
        }
    }

    /// The last state line of `telegram`, `feishu` or `slack`; `None` before the first.
    pub fn state(&self, channel: &str) -> Option<String> {
        self.states.borrow().get(channel).cloned()
    }

    pub fn has_secret(&self, account: &str) -> bool {
        self.hub.borrow().has_secret(account)
    }

    pub fn secret(&self, account: &str) -> Option<String> {
        self.hub.borrow().saved_secret(account)
    }

    /// Saves a secret in the Keychain, or removes it when empty. Feishu's go with the platform
    /// they are for.
    pub fn save_secret(&self, account: &str, secret: &str, feishu: &Value) -> bool {
        let hub = self.hub.borrow();
        let platform = feishu["platform"].as_str().unwrap_or("feishu");
        let saved = hub.save_secret(account, secret).is_ok();
        saved
            && (!account.starts_with("feishu")
                || hub
                    .save_secret(::channels::secrets::account::FEISHU_PLATFORM, platform)
                    .is_ok())
    }

    /// Feishu's approver, tied to the app whose credentials are saved now.
    pub fn bind_feishu(&self, config: &Value, found: bool) -> Value {
        self.hub.borrow().bind_feishu_approver(config, found)
    }

    /// What finds Feishu's approver by email, or why it cannot.
    pub fn feishu_lookup(&self, config: &Value) -> Result<FeishuApp, &'static str> {
        self.hub.borrow().feishu_lookup(config)
    }

    pub fn replied(&self, session: &str, how: Replied) {
        self.hub.borrow().replied(session, how);
    }

    pub fn test(&self, channel: Channel) {
        self.hub.borrow().test(channel);
    }

    /// Reads or changes the phone page while it runs.
    pub fn phone<T>(&self, with: impl FnOnce(&::channels::phone::server::Phone) -> T) -> Option<T> {
        self.hub.borrow().phone().map(with)
    }

    /// `offset`: wall-clock milliseconds at the machine's time 0.
    pub fn sessions(&self, views: &[SessionView], offset: u64) {
        let sessions = views.iter().map(|view| session(view, offset)).collect();
        self.hub.borrow_mut().sessions(sessions);
    }

    /// The pet's state, for Discord's mirror.
    pub fn visual(&self, state: &str) {
        self.hub.borrow().visual(state);
    }
}

pub fn name(channel: Channel) -> &'static str {
    match channel {
        Channel::Telegram => "telegram",
        Channel::Feishu => "feishu",
        Channel::Slack => "slack",
        Channel::Phone => "phone",
        Channel::Discord => "discord",
    }
}
