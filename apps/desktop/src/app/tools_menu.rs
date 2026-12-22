//! The App's side of the other AI coding tools: the menu's actions, Codex's log and Doctor.

use super::{App, show_alert, with_app};
use crate::tools;
use agents::codex_log::{Details, Log, Phase, Question};
use clawd_core::{CODEX_QUESTION, ContextUsage, Event, HelperPhase, Plan, State};

impl App {
    /// Reads Codex's logs while the user follows Codex.
    pub(super) fn follow_codex_log(&self, home: &std::path::Path) {
        let (asks, remote) = (self.remote(), self.remote());
        let follows = move || {
            let (sender, answer) = std::sync::mpsc::channel();
            with_app(asks.clone(), move |app| {
                let agents = app.settings.borrow().values(&["agents"]);
                let _ = sender.send(tools::follows(&agents["agents"], "codex"));
            });
            answer.recv().unwrap_or(false)
        };
        tools::follow_codex_log(home, follows, move |log| {
            // Saved to disk, so not on the main thread.
            if let Log::Limits {
                limits,
                at_ms,
                spark,
            } = &log
            {
                if crate::extras::codex_limits(limits, *spark, *at_ms) {
                    with_app(remote.clone(), App::update_hud);
                }
                return;
            }
            with_app(remote.clone(), move |app| app.codex_said(log));
        });
    }

    fn codex_said(&self, log: Log) {
        match log {
            Log::Event(event) => {
                let Some(told) = tools::to_event(&event) else {
                    return;
                };
                self.update(|machine, now| machine.on_event(told, now));
                self.codex_details(&event.session, event.details);
            }
            Log::Details { session, details } => self.codex_details(&session, details),
            Log::Limits { .. } => {}
            Log::Child {
                parent,
                child,
                turn,
                phase,
            } => {
                let phase = match phase {
                    Phase::Start => HelperPhase::Start,
                    Phase::Activity => HelperPhase::Activity,
                    Phase::Stop => HelperPhase::Stop,
                };
                self.update(|machine, now| machine.on_helper(&parent, &child, &turn, phase, now));
            }
            Log::Question {
                session,
                call,
                questions,
                folder,
                cwd,
                details,
            } => {
                if !self.codex_asks(&session, call, &questions) {
                    return;
                }
                let mut event = Event::new("codex", &session, CODEX_QUESTION, State::Notification);
                event.folder = folder;
                event.cwd = cwd;
                event.muted = !tools::alerts("codex");
                self.update(|machine, now| machine.on_event(event, now));
                self.codex_details(&session, details);
            }
            Log::Answered { session, call } => self.codex_answered(&session, Some(&call)),
        }
    }

    fn codex_details(&self, session: &str, details: Details) {
        let context = details.context.map(|(used, limit)| ContextUsage {
            used: Some(used),
            limit,
            percent: limit
                .map(|limit| (used as f64 / limit as f64 * 100.0).round().min(100.0) as u8),
        });
        let plan = details.plan.map(|(done, steps)| Plan { done, steps });
        self.update(|machine, _| {
            machine.on_details(session, details.title, context, plan);
            None
        });
    }

    /// Shows what Codex asks in its own window. Only Codex takes the answer: the bubble leads
    /// there. Returns whether it shows.
    fn codex_asks(&self, session: &str, call: String, questions: &[Question]) -> bool {
        if self.asleep.get() || self.settings.borrow().bubbles_hidden() {
            return false;
        }
        let sessions = self.machine.borrow().snapshot().sessions;
        let can_go = sessions
            .iter()
            .any(|s| s.id == session && s.focus.is_some());
        let weak = self.this.clone();
        self.permissions.borrow_mut().tell(
            self.mtm,
            (session, call),
            questions,
            can_go,
            self.portuguese(),
            move |id, choice| {
                if let Some(app) = weak.upgrade() {
                    app.permission_chosen(id, choice);
                }
            },
        );
        self.bubbles_changed();
        true
    }

    /// Codex no longer waits for this answer, or for any of the session.
    pub(super) fn codex_answered(&self, session: &str, call: Option<&str>) {
        let gone = self.permissions.borrow_mut().told_enough(session, call);
        if gone {
            self.bubbles_changed();
        }
    }

    pub(super) fn connect_tool(&self, agent: String) {
        let (home, remote) = (self.places.home.clone(), self.remote());
        std::thread::spawn(move || {
            let result = tools::connect(&home, &agent);
            with_app(remote, move |app| {
                app.doctor.forget();
                app.refresh_settings();
                match result {
                    Ok(warning) => {
                        let text = warning.unwrap_or_else(|| {
                        "Sessions that start from now on move the pet. Not tested in the real tool yet."
                            .into()
                    });
                        show_alert(app.mtm, &format!("{agent} connected"), &text);
                    }
                    Err(error) => show_alert(
                        app.mtm,
                        &format!("{agent} was not connected"),
                        &error.to_string(),
                    ),
                }
            });
        });
    }

    /// On another thread: some tools remove their plugins themselves, which can take minutes.
    pub(super) fn disconnect_tool(&self, agent: String) {
        let (home, remote) = (self.places.home.clone(), self.remote());
        std::thread::spawn(move || {
            let result = tools::disconnect(&home, &agent);
            with_app(remote, move |app| {
                app.doctor.forget();
                app.refresh_settings();
                match result {
                    Ok(()) => show_alert(
                        app.mtm,
                        &format!("{agent} disconnected"),
                        "It no longer talks to the pet.",
                    ),
                    Err(error) => show_alert(
                        app.mtm,
                        &format!("{agent} was not disconnected"),
                        &error.to_string(),
                    ),
                }
            });
        });
    }

    pub(super) fn explain_tool(&self, agent: &str) {
        let node = self.hook.borrow().clone().flatten().map(|hook| hook.node);
        let found = tools::tools(&self.places.home, node.as_deref());
        if let Some(agents::install::Status::Unreadable(reason)) = found
            .into_iter()
            .find(|tool| tool.id == agent)
            .map(|tool| tool.status)
        {
            let text = format!("{reason}\n\nThe file was not changed.");
            show_alert(
                self.mtm,
                &format!("{agent}'s settings cannot be read"),
                &text,
            );
        }
    }
}
