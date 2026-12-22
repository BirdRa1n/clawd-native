//! What an agent asks in its own window, where only it takes the answer: the end-of-turn
//! question of Claude Desktop, Codex's questions, and the permissions of Kimi and Kiro. The
//! cards say so and lead there; nothing done on them is an answer.

use super::{App, with_app};
use crate::permissions::{Picked, Told};
use crate::sounds::Cue;
use crate::tools;
use agents::codex_log::Question;
use agents::kiro_log::{Asked, Key, Pending, Record};
use clawd_core::turn_ask::{self, Reminders, Step, TurnAsk};
use clawd_core::{Event, State};
use platform::native::Timer;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};

pub(super) const KIRO: &str = "kiro-desktop";
const KIMI: &str = "kimi-cli";

pub(super) struct TellState {
    reminders: RefCell<Reminders>,
    timer: Timer,
    kiro: RefCell<Pending>,
    /// What the owner closed the card of, while Kiro still waits.
    seen: RefCell<BTreeSet<(String, String)>>,
}

impl TellState {
    pub fn new(timer: Timer) -> Self {
        Self {
            reminders: RefCell::default(),
            timer,
            kiro: RefCell::default(),
            seen: RefCell::default(),
        }
    }
}

fn plain(question: String, options: &[String]) -> Question {
    Question {
        header: String::new(),
        question,
        options: (options.iter())
            .map(|label| (label.clone(), String::new()))
            .collect(),
        other: false,
    }
}

fn name_of(key: &Key) -> String {
    format!("{}\0{}\0{}", key.run, key.call, key.round)
}

impl App {
    /// Whether there may be a card for what this agent asks in its own window.
    fn may_tell(&self, agent: &str) -> bool {
        let settings = self.settings.borrow();
        let on = !self.asleep.get() && !settings.bubbles_hidden() && settings.tells();
        // The original shows Codex's questions with its permission bubbles off, too.
        on && (agent == "codex" || tools::asks_here(agent))
    }

    fn tell(&self, told: Told, on_seen: impl Fn(&App) + 'static) {
        let weak = self.this.clone();
        self.permissions
            .borrow_mut()
            .tell(self.mtm, told, move |id, picked: Picked| {
                if let Some(app) = weak.upgrade() {
                    app.permission_chosen(id, picked);
                    on_seen(&app);
                }
            });
        self.close_overdue_bubbles();
        self.bubbles_changed();
    }

    /// The button that leads to the agent's window, when that is known.
    fn way_to(&self, session: &str, english: &str, portuguese: &str) -> Option<String> {
        let sessions = self.machine.borrow().snapshot().sessions;
        let is_known = |s: &clawd_core::SessionView| s.id == session && s.focus.is_some();
        (sessions.iter().any(is_known)).then(|| self.pick(english, portuguese))
    }

    fn pick(&self, english: &str, portuguese: &str) -> String {
        if self.portuguese() {
            portuguese
        } else {
            english
        }
        .into()
    }

    /// This question, or all of the session, no longer waits for an answer.
    pub(super) fn told_enough(&self, session: &str, call: Option<&str>) {
        let gone = self.permissions.borrow_mut().told_enough(session, call);
        if gone {
            self.bubbles_changed();
        }
    }

    /// Notices were turned off.
    pub(super) fn tell_nothing(&self) {
        if !self.settings.borrow().tells() {
            self.permissions.borrow_mut().told_all();
            self.bubbles_changed();
        }
        self.close_overdue_bubbles();
    }

    /// Returns whether it shows.
    pub(super) fn codex_asks(&self, session: &str, call: String, questions: &[Question]) -> bool {
        if !self.may_tell("codex") {
            return false;
        }
        let told = Told {
            agent: "codex",
            session,
            call,
            questions,
            title: self.pick("Codex Needs Input", "O Codex precisa de resposta"),
            hint: self.pick(
                "Choose or type your answer in Codex.",
                "Escolha ou digite a resposta no Codex.",
            ),
            go: self.way_to(session, "Go to Codex", "Ir para o Codex"),
            passes: false,
            portuguese: self.portuguese(),
            pet: self.pet.skin().portrait(clawd_core::State::Notification),
        };
        self.tell(told, |_| {});
        true
    }

    /// The end-of-turn question of Claude Desktop follows what Claude does. After the session
    /// heard of the event.
    pub(super) fn claude_went_on(&self, event: &Event, asked: Option<TurnAsk>) {
        let step = turn_ask::step(event, asked.is_some());
        let session = event.session.as_str();
        match (step, asked) {
            (Step::Show, Some(asked)) => {
                self.claude_asks(session, &asked);
                let minutes = self.settings.borrow().ask_again_minutes();
                let at = self.now() + minutes * 60_000;
                (self.told.reminders.borrow_mut()).track(session, asked, at);
            }
            (Step::Clear, _) => {
                self.told_enough(session, None);
                self.told.reminders.borrow_mut().resolve(session);
            }
            _ => return,
        }
        self.plan_reminder();
    }

    fn plan_reminder(&self) {
        let next = self.told.reminders.borrow().next_wake();
        let wait = next.map(|at| Duration::from_millis(at.saturating_sub(self.now()).max(1)));
        self.told.timer.set(wait);
    }

    fn claude_asks(&self, session: &str, asked: &TurnAsk) -> bool {
        if !self.may_tell("claude-code") {
            return false;
        }
        self.told_enough(session, None);
        let told = Told {
            agent: "claude-code",
            session,
            call: String::new(),
            questions: &[plain(asked.ask.clone(), &asked.actions)],
            title: self.pick("Claude Needs Input", "O Claude precisa de resposta"),
            hint: self.pick(
                "Choose or type your answer in Claude.",
                "Escolha ou digite a resposta no Claude.",
            ),
            go: self.way_to(session, "Go to Claude", "Ir para o Claude"),
            passes: false,
            portuguese: self.portuguese(),
            pet: self.pet.skin().portrait(clawd_core::State::Notification),
        };
        self.tell(told, |_| {});
        true
    }

    /// A question still waits: it is told again, once.
    pub(super) fn reminder_due(&self) {
        let now = self.now();
        let due = self.told.reminders.borrow_mut().due(now);
        for (session, asked) in due {
            let lives = |s: &clawd_core::SessionView| s.id == session;
            let wanted = self.settings.borrow().flag("claudeTurnAskReminder")
                && tools::is_followed("claude-code")
                && (self.machine.borrow().snapshot().sessions.iter()).any(lives);
            if wanted && self.claude_asks(&session, &asked) {
                self.play(Cue::Confirm, now);
            }
        }
        self.plan_reminder();
    }

    /// Kimi asks for permission in its terminal. Anything else it does means it was answered.
    pub(super) fn kimi_went_on(&self, event: &Event, asks_for: Option<String>) {
        if event.agent != KIMI {
            return;
        }
        let session = event.session.as_str();
        if event.name != "PermissionRequest" {
            return self.told_enough(session, None);
        }
        if !self.may_tell(KIMI) {
            return;
        }
        let hint = self.pick(
            "Approve or reject this request in the Kimi terminal.",
            "Aprove ou recuse este pedido no terminal do Kimi.",
        );
        let command = asks_for.unwrap_or_else(|| event.tool.clone().unwrap_or_default());
        self.told_enough(session, None);
        let told = Told {
            agent: KIMI,
            session,
            call: String::new(),
            questions: &[plain(command, &[])],
            title: self.pick("Kimi Permission", "Permissão do Kimi"),
            hint,
            go: self.way_to(session, "Go to Terminal", "Ir para o terminal"),
            passes: true,
            portuguese: self.portuguese(),
            pet: self.pet.skin().portrait(clawd_core::State::Notification),
        };
        self.tell(told, |_| {});
    }

    /// Reads Kiro IDE's conversations while the owner wants its reminders.
    pub(super) fn follow_kiro(&self, home: &std::path::Path) {
        let remote = self.remote();
        tools::follow_kiro_log(home, move |session, record| {
            with_app(remote.clone(), move |app| app.kiro_said(&session, record));
        });
    }

    fn kiro_said(&self, session: &str, record: Record) {
        let now = SystemTime::now();
        let asks = matches!(record, Record::Asked(_));
        if !self.told.kiro.borrow_mut().apply(session, record, now) {
            return;
        }
        if asks {
            let mut event = Event::new(KIRO, session, "Notification", State::Notification);
            event.muted = !tools::alerts(KIRO);
            self.update(|machine, now| machine.on_event(event, now));
        }
        self.show_kiro(session);
    }

    /// Its hooks say that the turn moved on.
    pub(super) fn kiro_went_on(&self, event: &Event) {
        if event.agent == KIRO && matches!(event.name.as_str(), "UserPromptSubmit" | "Stop") {
            self.kiro_said(&event.session, Record::Lost);
        }
    }

    /// The card of the newest thing this conversation waits for, unless the owner closed it.
    fn show_kiro(&self, session: &str) {
        let now = SystemTime::now();
        let latest = self.told.kiro.borrow().latest(session, now).cloned();
        let Some(Asked {
            key,
            question,
            wants_text,
        }) = latest
        else {
            self.told
                .seen
                .borrow_mut()
                .retain(|(other, _)| other != session);
            return self.told_enough(session, None);
        };
        let of = (session.to_owned(), name_of(&key));
        self.told_enough(session, None);
        let allowed = self.may_tell(KIRO) && self.settings.borrow().permission_bubbles();
        if !allowed || self.told.seen.borrow().contains(&of) {
            return;
        }
        let title = if wants_text {
            self.pick(
                "Kiro is waiting for your answer",
                "O Kiro aguarda sua resposta",
            )
        } else {
            self.pick(
                "Kiro is waiting for confirmation",
                "O Kiro aguarda confirmação",
            )
        };
        let told = Told {
            agent: KIRO,
            session,
            call: of.1.clone(),
            questions: &[plain(question, &[])],
            title,
            hint: self.pick(
                "Confirm in Kiro. The decision is yours.",
                "Confirme no Kiro. A decisão é sua.",
            ),
            go: self.way_to(session, "Go to Kiro", "Ir para o Kiro"),
            passes: false,
            portuguese: self.portuguese(),
            pet: self.pet.skin().portrait(clawd_core::State::Notification),
        };
        self.tell(told, move |app| {
            app.told.seen.borrow_mut().insert(of.clone());
            // An older one may still wait behind it.
            app.show_kiro(&of.0);
        });
    }

    /// What may be told changed: Kiro's cards come or go. The others wait for their next event.
    pub(super) fn show_kiro_again(&self) {
        let sessions = self.told.kiro.borrow().sessions();
        for session in sessions {
            self.show_kiro(&session);
        }
    }
}
