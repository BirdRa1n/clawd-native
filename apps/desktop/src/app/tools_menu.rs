//! The App's side of the other AI coding tools: the menu's actions, Codex's log and Doctor.

use super::settings_window::say;
use super::{App, show_alert, with_app};
use crate::tools;
use agents::codex_log::{Details, Log, Phase};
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
                if crate::extras::codex_limits(limits, *spark, *at_ms, None) {
                    with_app(remote.clone(), App::update_hud);
                }
                return;
            }
            with_app(remote.clone(), move |app| app.codex_said(log));
        });
    }

    pub(super) fn codex_said(&self, log: Log) {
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
            Log::Answered { session, call } => self.told_enough(&session, Some(&call)),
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
            machine.on_certain(session, details.cli);
            None
        });
    }

    /// Codex's hook opens the app only where this file names it.
    pub(super) fn let_codex_start_us(&self) {
        let wanted =
            self.settings.borrow().flag("autoStartWithCodex") && tools::is_followed("codex");
        if let Err(error) = tools::let_codex_start(&self.places.home, wanted) {
            eprintln!("clawd-native: starting with Codex: {error}");
        }
    }

    /// Tells the owner, once for each problem, that Codex cannot ask through our hooks.
    pub(super) fn check_codex_hooks(&self) {
        let (home, remote) = (self.places.home.clone(), self.remote());
        let settings = self.settings.borrow().values(&["agents"]);
        std::thread::spawn(move || {
            let problem = doctor::codex_problem(&home, &settings, tools::find_node(&home));
            with_app(remote, move |app| {
                const TOLD: &str = "codexHookHealthLastNotified";
                let before = app.settings.borrow().get(TOLD).as_str().map(str::to_owned);
                let before = before.unwrap_or_default();
                let may = tools::is_followed("codex")
                    && app.settings.borrow().flag("codexHookHealthNotifyEnabled");
                let (tell, after) = doctor::tell_once(problem, &before, may);
                if after != before
                    && let Err(error) = app.settings.borrow_mut().set(TOLD, after.into())
                {
                    eprintln!("clawd-native: {error}");
                }
                if tell {
                    let (title, body) = if problem == Some(doctor::REVIEW_OPTIONAL) {
                        (
                            "codexHookHealthOptionalNudgeTitle",
                            "codexHookHealthOptionalNudgeBody",
                        )
                    } else {
                        ("codexHookHealthNudgeTitle", "codexHookHealthNudgeBody")
                    };
                    let lang = app.lang();
                    let (title, body) = (say(lang, title), say(lang, body));
                    std::thread::spawn(move || platform::native::show_notification(&title, &body));
                }
            });
        });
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
