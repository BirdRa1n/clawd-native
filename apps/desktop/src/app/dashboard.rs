//! The App's side of the Dashboard: the sessions as cards, what a click on them does, and
//! quick select. The rules are in `clawd_core::dashboard`, the words in `ui::dashboard`.

use super::settings_window::say;
use super::{App, Shortcut, report, wall_ms, with_app};
use crate::remote::agent_name;
use clawd_core::bubble_stack::Bounds;
use clawd_core::dashboard::{self as rules, Notice, QuickSelect, Slot};
use clawd_core::hud::{Badge, title};
use clawd_core::{SessionView, Snapshot};
use platform::Rect;
use platform::macos::{
    Board, Card, CardAction, CardButton, CardWords, Dashboard, DashboardEvent, Timer, edit_menu,
    show_alert, work_areas,
};
use serde_json::json;
use settings::aliases;
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use ui::Lang;
use ui::dashboard as words;

const REFRESH_MS: u64 = 1_000;

pub(super) struct DashboardState {
    window: RefCell<Option<Dashboard>>,
    quick: RefCell<Option<QuickSelect>>,
    /// Quick select opened the window, so it takes it away again.
    borrowed: Cell<bool>,
    /// Quick select was asked for while a name was typed.
    busy: Cell<bool>,
    /// The next second, or the jump of quick select. Set only while the window is on screen.
    timer: Timer,
}

impl DashboardState {
    pub(super) fn new(timer: Timer) -> Self {
        Self {
            window: RefCell::default(),
            quick: RefCell::default(),
            borrowed: Cell::default(),
            busy: Cell::default(),
            timer,
        }
    }
}

fn alias_key(session: &SessionView) -> Option<String> {
    aliases::key(&session.agent, &session.id, session.cwd.as_deref())
}

impl App {
    /// The sessions as the owner sees them: with the names they gave.
    pub(super) fn sessions_named(&self) -> Snapshot {
        let mut snapshot = self.machine.borrow().snapshot();
        let settings = self.settings.borrow();
        let all = settings.get("sessionAliases");
        for session in &mut snapshot.sessions {
            let key = alias_key(session);
            if let Some(name) = key.and_then(|key| aliases::find(all, &key)) {
                session.title = Some(name.into());
            }
        }
        snapshot
    }

    pub fn open_dashboard(&self) {
        // Asked for by hand, it stays.
        self.dashboard.borrowed.set(false);
        self.dashboard.quick.take();
        self.present_dashboard();
        let snapshot = self.machine.borrow().snapshot();
        for session in &snapshot.sessions {
            self.huds.borrow_mut().seen(&session.id);
        }
        self.update_hud();
    }

    /// The shortcut: the digits jump until one does, or the window loses the keyboard.
    pub(super) fn quick_select(&self) {
        let (visible, editing) = {
            let window = self.dashboard.window.borrow();
            let window = window.as_ref();
            (
                window.is_some_and(Dashboard::is_visible),
                window.is_some_and(Dashboard::is_editing),
            )
        };
        if editing {
            self.dashboard.busy.set(true);
            return self.present_dashboard();
        }
        if !visible {
            self.dashboard.borrowed.set(true);
        }
        let quick = QuickSelect::new(&self.sessions_named().sessions);
        self.dashboard.quick.replace(Some(quick));
        self.present_dashboard();
    }

    fn present_dashboard(&self) {
        if self.dashboard.window.borrow().is_none() {
            let weak = self.this.clone();
            let scale = self.settings.borrow().text_scale();
            let window = Dashboard::new(
                self.mtm,
                self.dashboard_place(scale),
                rules::min_size(scale),
                move |event| {
                    let Some(app) = weak.upgrade() else { return };
                    // At once, as the app may be about to end.
                    if let DashboardEvent::Closed(frame) = &event {
                        app.keep_dashboard_place(*frame);
                    }
                    // The window is in the middle of something.
                    with_app(app.remote(), |app| app.dashboard_event(event));
                },
            );
            self.dashboard.window.replace(Some(window));
        }
        edit_menu(self.mtm, self.portuguese());
        self.show_dashboard();
        if let Some(window) = &*self.dashboard.window.borrow() {
            window.open();
        }
        self.arm_dashboard();
    }

    fn dashboard_place(&self, scale: f64) -> Rect {
        let bounds = |Rect { x, y, w, h }: Rect| Bounds {
            x,
            y,
            width: w,
            height: h,
        };
        let saved = {
            let settings = self.settings.borrow();
            let saved = settings.get("dashboardWindowBounds");
            let side = |name: &str| saved[name].as_f64();
            (|| {
                Some(Bounds {
                    x: side("x")?,
                    y: side("y")?,
                    width: side("width")?,
                    height: side("height")?,
                })
            })()
        };
        let areas = work_areas(self.mtm);
        let holds = |area: &&Rect| {
            saved.is_some_and(|it| {
                let (x, y) = (it.x + it.width / 2.0, it.y + it.height / 2.0);
                (area.x..area.x + area.w).contains(&x) && (area.y..area.y + area.h).contains(&y)
            })
        };
        let work = (areas.iter().find(holds).copied())
            .or_else(|| self.pet.work_area())
            .or_else(|| areas.first().copied())
            .unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                w: 1_280.0,
                h: 720.0,
            });
        let place = rules::place(saved, bounds(work), scale);
        Rect {
            x: place.x,
            y: place.y,
            w: place.width,
            h: place.height,
        }
    }

    fn keep_dashboard_place(&self, Rect { x, y, w, h }: Rect) {
        let bounds = json!({"x": x, "y": y, "width": w, "height": h});
        report(
            self.settings
                .borrow_mut()
                .set("dashboardWindowBounds", bounds),
        );
    }

    /// Draws the sessions as they are now, if the window is open.
    pub(super) fn show_dashboard(&self) {
        let window = self.dashboard.window.borrow();
        let Some(window) = window.as_ref() else {
            return;
        };
        let sessions = self.sessions_named().sessions;
        let mut quick = self.dashboard.quick.borrow_mut();
        if let Some(quick) = quick.as_mut() {
            quick.update(&sessions);
        }
        let lang = self.lang();
        let slots = match quick.as_ref() {
            Some(quick) => quick.slots(&sessions),
            None => rules::slots(&sessions),
        };
        let notice = match quick.as_ref().map(QuickSelect::notice) {
            _ if self.dashboard.busy.get() => Some("dashboardQuickSelectBusy"),
            Some(Notice::Keys) => Some("dashboardQuickSelectHint"),
            Some(Notice::Empty) => Some("dashboardQuickSelectEmpty"),
            Some(Notice::Unavailable) => Some("dashboardQuickSelectUnavailable"),
            Some(Notice::Submitted) => Some("dashboardQuickSelectSubmitted"),
            Some(Notice::AlreadyRequested) => Some("dashboardQuickSelectAlreadyRequested"),
            None => None,
        };
        let board = Board {
            title: say(lang, "dashboardWindowTitle"),
            count: say(lang, "dashboardCount").replace("{n}", &sessions.len().to_string()),
            notice: notice.map(|key| say(lang, key)),
            group: if slots.is_empty() {
                String::new()
            } else {
                say(lang, "sessionLocal")
            },
            cards: (slots.into_iter())
                .map(|slot| card(lang, slot, self.now()))
                .collect(),
            empty: ["dashboardEmpty", "dashboardEmptyHint"].map(|key| say(lang, key)),
            words: CardWords {
                rename: say(lang, "ownRename"),
                name: say(lang, "ownRenameField"),
                hide: say(lang, "dashboardHideSessionTitle"),
            },
            quick: quick.is_some(),
            digits: quick.as_ref().is_some_and(QuickSelect::takes_digits),
            scale: self.settings.borrow().text_scale(),
        };
        window.show(&board);
    }

    fn arm_dashboard(&self) {
        let window = self.dashboard.window.borrow();
        let visible = window.as_ref().is_some_and(Dashboard::is_visible);
        let jump = (self.dashboard.quick.borrow().as_ref()).and_then(QuickSelect::next_wake);
        let jump = jump.map(|at| at.saturating_sub(self.now()));
        let after = visible.then(|| jump.unwrap_or(REFRESH_MS).min(REFRESH_MS));
        self.dashboard.timer.set(after.map(Duration::from_millis));
    }

    pub(super) fn dashboard_due(&self) {
        let now = self.now();
        // An ended session must not be jumped to.
        self.show_dashboard();
        let jump = (self.dashboard.quick.borrow_mut().as_mut()).and_then(|quick| quick.jump(now));
        if let Some(id) = jump {
            self.go_to_session(&id);
            self.show_dashboard();
        }
        self.arm_dashboard();
    }

    fn go_to_session(&self, id: &str) {
        self.huds.borrow_mut().read(id);
        self.focus_session(id);
        self.update_hud();
    }

    fn dashboard_event(&self, event: DashboardEvent) {
        match event {
            DashboardEvent::Pressed { session, action } => match action {
                CardAction::Focus => self.go_to_session(&session),
                CardAction::OpenFolder => self.open_session_folder(&session),
                CardAction::Hide => {
                    self.update(|machine, now| machine.forget_session(&session, now))
                }
            },
            DashboardEvent::Editing => {
                if let Some(quick) = &mut *self.dashboard.quick.borrow_mut() {
                    quick.interrupt();
                }
            }
            DashboardEvent::Named { session, name } => {
                self.dashboard.busy.set(false);
                if let Some(name) = name {
                    self.rename_session(&session, &name);
                }
            }
            DashboardEvent::Digit { key, down, repeat } => {
                let now = self.now();
                if let Some(quick) = &mut *self.dashboard.quick.borrow_mut() {
                    if down {
                        quick.key_down(key, repeat);
                    } else {
                        quick.key_up(key, now);
                    }
                }
            }
            DashboardEvent::Cancel => return self.end_quick_select(true),
            DashboardEvent::LeftKeyboard => {
                // It may have it back by now, as after a menu.
                let has =
                    (self.dashboard.window.borrow().as_ref()).is_some_and(Dashboard::has_keyboard);
                if !has {
                    self.end_quick_select(false);
                }
                return;
            }
            DashboardEvent::Closed(_) => {
                let open =
                    (self.dashboard.window.borrow().as_ref()).is_some_and(Dashboard::is_visible);
                if !open {
                    self.dashboard.quick.take();
                    self.dashboard.busy.set(false);
                    self.dashboard.borrowed.set(false);
                    self.dashboard.window.take();
                }
                return self.arm_dashboard();
            }
        }
        self.show_dashboard();
        self.arm_dashboard();
    }

    /// `by_key` when the owner left with Escape or Tab: the keyboard goes back to the window
    /// that had it.
    fn end_quick_select(&self, by_key: bool) {
        if self.dashboard.quick.take().is_none() {
            return;
        }
        let borrowed = self.dashboard.borrowed.replace(false);
        if let Some(window) = &*self.dashboard.window.borrow() {
            if borrowed {
                window.close();
            } else if by_key {
                window.let_keyboard_go();
            }
        }
        if !borrowed {
            self.show_dashboard();
            self.arm_dashboard();
        }
    }

    /// Keeps the owner's name for a session, or with an empty one goes back to its own.
    fn rename_session(&self, id: &str, name: &str) {
        let sessions = self.machine.borrow().snapshot().sessions;
        let Some(key) = (sessions.iter().find(|it| it.id == id)).and_then(alias_key) else {
            return;
        };
        let open = sessions.iter().filter_map(alias_key).collect();
        let all = {
            let settings = self.settings.borrow();
            aliases::rename(settings.get("sessionAliases"), &key, name, &open, wall_ms())
        };
        if let Some(all) = all {
            let saved = self.settings.borrow_mut().set("sessionAliases", all);
            self.explain_unsaved(saved);
            self.sessions_renamed();
        }
    }

    fn open_session_folder(&self, id: &str) {
        let sessions = self.machine.borrow().snapshot().sessions;
        let folder = (sessions.into_iter().find(|it| it.id == id)).and_then(|it| it.cwd);
        let folder = folder.filter(|it| Path::new(it).is_absolute() && Path::new(it).is_dir());
        let Some(folder) = folder else {
            let lang = self.lang();
            let title = say(lang, "dashboardOpenFolder");
            let why = say(lang, "sessionOpenFolderUnavailable");
            return show_alert(self.mtm, &title, &why);
        };
        let mut open = Command::new("/usr/bin/open");
        // A folder such as `Some.app` would start; it is only shown.
        if Path::new(&folder).extension().is_some() {
            open.arg("-R");
        }
        // Returns at once.
        report(open.arg(folder).status().map(drop));
    }

    pub(super) fn close_dashboard(&self) {
        if let Some(window) = &*self.dashboard.window.borrow() {
            window.close();
        }
    }

    pub fn close_dashboard_after(&self, wait: Duration) {
        let remote = self.remote();
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            with_app(remote, App::close_dashboard);
        });
    }

    /// Held all the time, once the owner chose a combination.
    pub(super) fn hold_quick_select(&self) {
        self.hold_shortcut(Shortcut::QuickSelectSession, true);
    }
}

/// `CLI` says nothing, and would make *Codex CLI* look like *Claude Code*.
fn initials(agent: &str) -> String {
    let words: Vec<_> = agent
        .split([' ', '-', '_'])
        .filter(|it| !it.is_empty() && *it != "CLI")
        .collect();
    let letters: String = match words[..] {
        [] => "?".into(),
        [one] => one.chars().take(2).collect(),
        [first, second, ..] => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
    };
    letters.to_uppercase()
}

fn card(lang: Lang, slot: Slot, now: u64) -> Card {
    let (session, digit) = match slot {
        Slot::Live { session, digit } => (session, digit),
        Slot::Gone { digit, id, title } => {
            return Card {
                tag: tag(&id),
                session: id,
                digit: Some(digit),
                gone: true,
                initials: String::new(),
                title,
                badge: Badge::Idle,
                lines: vec![say(lang, "dashboardQuickSelectUnavailable")],
                button: None,
            };
        }
    };
    let ago = |at: u64| words::elapsed(lang, now.saturating_sub(at));
    let agent = match session.agent.as_str() {
        "" => say(lang, "dashboardUnknownAgent"),
        id => agent_name(id),
    };
    let badge = say(
        lang,
        match session.badge {
            Badge::Running => "sessionBadgeRunning",
            Badge::Done => "sessionBadgeDone",
            Badge::Interrupted => "sessionBadgeInterrupted",
            Badge::Idle => "sessionBadgeIdle",
        },
    );
    let mut first = [agent.clone(), badge, ago(session.updated_at)].join(" · ");
    if session.headless {
        first = format!("{first} · {}", say(lang, "dashboardHeadless"));
    }
    let folder = session.cwd.clone().filter(|cwd| !cwd.is_empty());
    let mut lines = vec![first];
    lines.push((folder.clone()).unwrap_or_else(|| say(lang, "dashboardNoPath")));
    if !session.event.is_empty() {
        lines.push(format!(
            "{}: {} · {}",
            say(lang, "dashboardLastEventPrefix"),
            words::event(lang, &session.event),
            ago(session.event_at),
        ));
    }
    if let Some(plan) = session.plan {
        lines.push(words::plan(lang, plan.done, plan.steps, plan.percent()));
    }
    if let Some(usage) = &session.context {
        lines.extend(words::context(lang, usage.used, usage.limit, usage.percent));
    }
    let button = |action, key| CardButton {
        action,
        title: say(lang, key),
    };
    let button = if rules::can_focus(session) {
        Some(button(CardAction::Focus, "dashboardJumpTerminal"))
    } else {
        folder.map(|_| button(CardAction::OpenFolder, "dashboardOpenFolder"))
    };
    Card {
        session: session.id.clone(),
        digit,
        gone: false,
        tag: tag(&session.id),
        initials: initials(&agent),
        title: title(session),
        badge: session.badge,
        lines,
        button,
    }
}

/// The end of the id, to tell sessions of the same name apart.
fn tag(id: &str) -> String {
    let skip = id.chars().count().saturating_sub(3);
    format!("#{}", id.chars().skip(skip).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clawd_core::focus::Target;
    use clawd_core::{ContextUsage, Plan, State};

    fn session() -> SessionView {
        SessionView {
            id: "abcdef123".into(),
            agent: "claude-code".into(),
            state: State::Working,
            headless: false,
            updated_at: 60_000,
            title: Some("Fix the build".into()),
            folder: Some("project".into()),
            cwd: Some("/work/project".into()),
            context: Some(ContextUsage {
                used: Some(50_000),
                limit: Some(200_000),
                percent: Some(25),
            }),
            plan: Some(Plan { done: 1, steps: 4 }),
            helpers: 0,
            badge: Badge::Running,
            temporary: false,
            event: "PreToolUse".into(),
            event_at: 60_000,
            detached: false,
            focus: Some(Target::new(10, vec![], None, None)),
        }
    }

    fn live(session: &SessionView, lang: Lang) -> Card {
        let digit = Some(1);
        card(lang, Slot::Live { session, digit }, 180_000)
    }

    #[test]
    fn a_card_says_what_its_session_does() {
        let shown = live(&session(), Lang::English);
        assert_eq!(shown.title, "Fix the build");
        assert_eq!(
            (shown.tag.as_str(), shown.initials.as_str()),
            ("#123", "CC")
        );
        assert_eq!(shown.lines.len(), 5);
        assert_eq!(shown.lines[0], "Claude Code · Running · 2m ago");
        assert_eq!(shown.lines[1], "/work/project");
        assert_eq!(shown.lines[3], "Plan 1/4 · 25%");
        assert_eq!(shown.lines[4], "Context: 50,000 / 200,000 (25%)");
        assert_eq!(shown.button.unwrap().action, CardAction::Focus);
    }

    #[test]
    fn without_a_terminal_it_opens_the_folder() {
        let mut session = session();
        session.focus = None;
        session.event.clear();
        session.context = None;
        session.plan = None;
        let shown = live(&session, Lang::Portuguese);
        assert_eq!(shown.button.unwrap().action, CardAction::OpenFolder);
        assert_eq!(shown.lines.len(), 2);
        session.cwd = None;
        session.headless = true;
        let shown = live(&session, Lang::English);
        assert_eq!(shown.button, None);
        assert!(shown.lines[0].ends_with("Headless"));
    }

    #[test]
    fn every_word_of_the_dashboard_exists() {
        for lang in [Lang::English, Lang::Portuguese] {
            for key in words::DASHBOARD_WORDS {
                assert!(ui::text(lang, key).is_some(), "{key}");
            }
        }
    }
}
