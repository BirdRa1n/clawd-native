//! What the owner writes in a channel for this computer: a reply to a completion notification,
//! which goes to Codex's own queue or to the clipboard, and Feishu's approver by email.

use super::settings_window::say;
use super::{App, show_alert, with_app};
use agents::codex_queue::{self, Outcome};
use channels::hub::Replied;
use clawd_core::hud::Badge;
use clawd_core::{SessionView, State};
use platform::native::copy_text;
use serde_json::Value;

/// More than this is only copied, never sent by itself.
const MOST_SENT: usize = 3800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// To Codex's queue, and to the clipboard if that fails.
    Queue,
    Copy,
    /// It went on after the notification: the reply was for what it had said.
    Refuse,
}

fn way(session: Option<&SessionView>, asks: bool, text: &str) -> Way {
    let Some(session) = session else {
        return Way::Copy;
    };
    let is_done = matches!(session.badge, Badge::Done | Badge::Interrupted);
    if asks {
        Way::Copy
    } else if session.state != State::Idle || !is_done {
        Way::Refuse
    } else if session.agent == "codex"
        && !session.headless
        && !session.temporary
        && text.chars().count() <= MOST_SENT
    {
        Way::Queue
    } else {
        Way::Copy
    }
}

impl App {
    pub(super) fn reply_to(&self, session: String, text: String) {
        let views = self.machine.borrow().snapshot().sessions;
        let view = views.iter().find(|view| view.id == session);
        let asks = self.permissions.borrow().waiting_in(&session).is_some();
        match way(view, asks, &text) {
            Way::Refuse => self.channels.replied(&session, Replied::Changed),
            Way::Copy => self.copy_reply(&session, &text),
            Way::Queue => {
                let (home, remote) = (self.places.home.clone(), self.remote());
                std::thread::spawn(move || {
                    let outcome = codex_queue::send(&home, &session, &text);
                    with_app(remote, move |app| match outcome {
                        Outcome::Queued => app.channels.replied(&session, Replied::Queued),
                        Outcome::Unknown => app.channels.replied(&session, Replied::Unknown),
                        Outcome::NotSent => app.copy_reply(&session, &text),
                    });
                });
            }
        }
    }

    fn copy_reply(&self, session: &str, text: &str) {
        let how = if copy_text(text) {
            Replied::Copied
        } else {
            Replied::Failed
        };
        self.channels.replied(session, how);
    }

    /// Asks Feishu who this is, and saves the answer.
    pub(super) fn find_feishu_approver(&self, mut config: Value, email: String) {
        let app = match self.channels.feishu_lookup(&config) {
            Ok(app) => app,
            Err(why) => return self.explain_lookup(why),
        };
        let remote = self.remote();
        std::thread::spawn(move || {
            let found = channels::feishu::runner::lookup(&app, &email);
            with_app(remote, move |app| match found {
                Ok(person) => {
                    config["approverId"] = person.into();
                    config["idType"] = "open_id".into();
                    let bound = app.channels.bind_feishu(&config, true);
                    app.save_setting("feishuApproval", bound);
                    app.refresh_settings();
                }
                Err(error) => app.explain_lookup(error.code),
            });
        });
    }

    pub(super) fn explain_lookup(&self, why: &str) {
        let key = match why {
            "invalid-email" | "invalid-approver-id" => "feishuApprovalLookupInvalidEmail",
            "missing-credentials" => "feishuApprovalLookupMissingCredentials",
            "invalid-app-id" => "feishuApprovalLookupInvalidAppId",
            "credential-provenance-unknown" => "feishuApprovalLookupCredentialProvenanceUnknown",
            "credential-platform-mismatch" => "feishuApprovalLookupCredentialPlatformMismatch",
            "missing-contact-scope" => "feishuApprovalLookupMissingContactScope",
            "approver-not-found" => "feishuApprovalLookupApproverNotFound",
            _ => "feishuApprovalLookupFailed",
        };
        let platform = self.settings.borrow().get("feishuApproval")["platform"] == "lark";
        let brand = if platform { "Lark" } else { "Feishu" };
        let text = say(self.lang(), key).replace("{brand}", brand);
        show_alert(self.mtm, &say(self.lang(), "ownFeishuApprover"), &text);
        self.refresh_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clawd_core::{Event, Machine, Rules};

    #[test]
    fn a_reply_goes_only_where_it_was_meant_to() {
        let view = |agent: &str, name: &str, state, tick| {
            let mut machine = Machine::new(Rules::default(), 0);
            machine.on_event(
                Event::new(agent, "s", "UserPromptSubmit", State::Thinking),
                0,
            );
            machine.on_event(Event::new(agent, "s", name, state), 1_000);
            machine.tick(tick);
            machine.snapshot().sessions.remove(0)
        };
        let done = view("codex", "Stop", State::Attention, 20_000);
        assert_eq!(way(Some(&done), false, "go on"), Way::Queue);
        assert_eq!(way(Some(&done), true, "go on"), Way::Copy, "it asks");
        assert_eq!(way(Some(&done), false, &"x".repeat(4000)), Way::Copy);
        let busy = view("codex", "PreToolUse", State::Working, 2_000);
        assert_eq!(way(Some(&busy), false, "go on"), Way::Refuse);
        let other = view("claude-code", "Stop", State::Attention, 20_000);
        assert_eq!(way(Some(&other), false, "go on"), Way::Copy);
        assert_eq!(way(None, false, "go on"), Way::Copy);
    }
}
