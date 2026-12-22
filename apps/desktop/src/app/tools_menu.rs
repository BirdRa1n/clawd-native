//! The App's side of the other AI coding tools: the menu's actions, Codex's log and Doctor.

use super::{App, show_alert, with_app};
use crate::tools;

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
        tools::follow_codex_log(home, follows, move |event| {
            with_app(remote.clone(), move |app| {
                app.update(|machine, now| machine.on_event(event, now));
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

    pub(super) fn disconnect_tool(&self, agent: &str) {
        match tools::disconnect(&self.places.home, agent) {
            Ok(()) => show_alert(
                self.mtm,
                &format!("{agent} disconnected"),
                "It no longer talks to the pet.",
            ),
            Err(error) => show_alert(
                self.mtm,
                &format!("{agent} was not disconnected"),
                &error.to_string(),
            ),
        }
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
