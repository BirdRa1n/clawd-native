//! The App's side of the Dashboard: the sessions as cards, what a click on them does, and
//! quick select. The rules are in `clawd_core::dashboard`, the words in `ui::dashboard`.

use super::settings_window::say;
use super::{App, Shortcut, report, wall_ms, with_app};
use crate::extras::{Recent, SystemZone, now_ms, quota_sources, recent, resume};
use crate::remote::agent_name;
use crate::tools;
use clawd_core::automation::{Mode, SessionModes};
use clawd_core::bubble_stack::Bounds;
use clawd_core::dashboard::{self as rules, Notice, QuickSelect, Slot};
use clawd_core::hud::{Badge, title};
use clawd_core::permission::Request;
use clawd_core::{SessionView, Snapshot};
use extras::quota_lines::{self, Section};
use platform::Rect;
use platform::macos::{
    Board, Card, CardAction, CardButton, CardWords, Dashboard, DashboardEvent, Picker, Timer,
    confirm, edit_menu, show_alert, work_areas,
};
use serde_json::json;
use settings::aliases;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use ui::Lang;
use ui::dashboard as words;

const REFRESH_MS: u64 = 1_000;
/// How often the history is read again while the window is open.
const HISTORY_MS: u64 = 30_000;
/// How long a session taken up again may need until it is heard.
const RESUME_MS: u64 = 30_000;
/// The cards that are not sessions; no session has such an id.
const HISTORY: &str = "\0history:";
const OTHERS: &str = "\0others";
const QUOTA: &str = "\0quota:";

/// How taking up an old session went.
#[derive(Clone, Copy, PartialEq)]
enum Resume {
    /// Its terminal was asked for; the session must be heard before this time.
    Until(u64),
    Failed,
    /// It was not heard.
    Unheard,
}

pub(super) struct DashboardState {
    window: RefCell<Option<Dashboard>>,
    quick: RefCell<Option<QuickSelect>>,
    /// Quick select opened the window, so it takes it away again.
    borrowed: Cell<bool>,
    /// Quick select was asked for while a name was typed.
    busy: Cell<bool>,
    /// The next second, or the jump of quick select. Set only while the window is on screen.
    timer: Timer,
    /// The sessions with a permission rule of their own.
    modes: RefCell<SessionModes>,
    history: RefCell<Vec<Recent>>,
    /// When the history was last asked for, while the window is open.
    history_at: Cell<Option<u64>>,
    show_other: Cell<bool>,
    resumes: RefCell<HashMap<String, Resume>>,
}

impl DashboardState {
    pub(super) fn new(timer: Timer) -> Self {
        Self {
            window: RefCell::default(),
            quick: RefCell::default(),
            borrowed: Cell::default(),
            busy: Cell::default(),
            timer,
            modes: RefCell::default(),
            history: RefCell::default(),
            history_at: Cell::default(),
            show_other: Cell::default(),
            resumes: RefCell::default(),
        }
    }

    /// Trust ends when its session does.
    pub(super) fn keep_modes(&self, snapshot: &Snapshot) {
        let followed = tools::is_followed("codex");
        let open = |id: &str| followed && snapshot.sessions.iter().any(|it| it.id == id);
        self.modes.borrow_mut().keep(open);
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
        let mut slots = match quick.as_ref() {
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
        let cards = self.quota_cards(lang).into_iter();
        let cards = cards.chain(self.session_cards(lang, &mut slots));
        let cards = cards.chain(self.history_cards(lang, &sessions)).collect();
        let board = Board {
            title: say(lang, "dashboardWindowTitle"),
            count: say(lang, "dashboardCount").replace("{n}", &sessions.len().to_string()),
            notice: notice.map(|key| say(lang, key)),
            cards,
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

    /// This computer's sessions first, then those of each other one.
    fn session_cards(&self, lang: Lang, slots: &mut Vec<Slot>) -> Vec<Card> {
        let hosts: Vec<Option<String>> = {
            let id = |slot: &Slot| match slot {
                Slot::Live { session, .. } => session.id.clone(),
                Slot::Gone { id, .. } => id.clone(),
            };
            slots.iter().map(|slot| self.host_of(&id(slot))).collect()
        };
        let mut order: Vec<Option<String>> = vec![None];
        for host in &hosts {
            if !order.contains(host) {
                order.push(host.clone());
            }
        }
        let place = |host: &Option<String>| order.iter().position(|it| it == host);
        let mut all: Vec<(Option<String>, Slot)> = hosts.into_iter().zip(slots.drain(..)).collect();
        all.sort_by_key(|(host, _)| place(host));
        let mut last = None;
        let mut cards = vec![];
        for (host, slot) in all {
            let of = match &slot {
                Slot::Live { session, .. } => Some((session.id.clone(), session.certain)),
                Slot::Gone { .. } => None,
            };
            let mut card = card(lang, slot, self.now());
            if let Some((id, certain)) = of {
                if self.huds.borrow().is_unread(&id) {
                    card.buttons
                        .push(button(lang, CardAction::MarkRead, "dashboardMarkRead"));
                }
                card.picker = certain.then(|| picker(lang, self.dashboard.modes.borrow().get(&id)));
            }
            if last.as_ref() != Some(&host) {
                let name = host.clone().unwrap_or_else(|| say(lang, "sessionLocal"));
                card.heading = Some([name, String::new()]);
                last = Some(host);
            }
            cards.push(card);
        }
        cards
    }

    fn quota_cards(&self, lang: Lang) -> Vec<Card> {
        let merge = self.settings.borrow().flag("quotaMergeSources");
        let now = now_ms();
        let mut sections = quota_lines::sections(&quota_sources(merge).unwrap_or_default(), now);
        let kimi = self.kimi_can_ask();
        if kimi.is_some() && !sections.iter().any(|it| it.provider == "kimiQuota") {
            let lines = vec![];
            sections.push(Section {
                provider: "kimiQuota",
                lines,
            });
        }
        let mut cards: Vec<Card> = sections
            .into_iter()
            .map(|section| {
                let asks = kimi.filter(|_| section.provider == "kimiQuota");
                quota_card(lang, &section, asks, now)
            })
            .collect();
        if let Some(first) = cards.first_mut() {
            first.heading = Some([say(lang, "ownQuotaTitle"), String::new()]);
        }
        cards
    }

    fn history_cards(&self, lang: Lang, sessions: &[SessionView]) -> Vec<Card> {
        let now = self.now();
        let live = |id: &str| (sessions.iter()).any(|it| it.agent == "claude-code" && it.id == id);
        let history = self.dashboard.history.borrow();
        for step in self.dashboard.resumes.borrow_mut().values_mut() {
            if matches!(step, Resume::Until(at) if now >= *at) {
                *step = Resume::Unheard;
            }
        }
        // One that was heard is over with.
        for heard in history.iter().filter(|it| live(&it.row.session)) {
            self.dashboard.resumes.borrow_mut().remove(&heard.row.key);
        }
        let resumes = self.dashboard.resumes.borrow();
        let rows = history.iter().filter(|it| !live(&it.row.session));
        let (certain, others): (Vec<&Recent>, Vec<&Recent>) = rows.partition(|it| it.certain);
        let card = |it: &&Recent| history_card(lang, it, resumes.get(&it.row.key), wall_ms());
        let mut cards: Vec<Card> = certain.iter().map(card).collect();
        if !others.is_empty() {
            let open = self.dashboard.show_other.get();
            let key = match open {
                true => "dashboardHistoryHideOther",
                false => "dashboardHistoryShowOther",
            };
            let mut more = button(lang, CardAction::ShowOther, key);
            more.title = more.title.replace("{n}", &others.len().to_string());
            if open {
                cards.extend(others.iter().map(card));
            }
            let mut last = plain(OTHERS.into(), String::new(), vec![]);
            last.buttons.push(more);
            cards.push(last);
        }
        if let Some(first) = cards.first_mut() {
            let words = ["dashboardHistoryTitle", "dashboardHistoryHint"];
            first.heading = Some(words.map(|key| say(lang, key)));
        }
        cards
    }

    /// Reads the history on a thread of its own, if the window is open and it is time.
    fn read_history(&self) {
        let window = self.dashboard.window.borrow();
        if !window.as_ref().is_some_and(Dashboard::is_visible) {
            return;
        }
        let now = self.now();
        let at = self.dashboard.history_at.get();
        if at.is_some_and(|at| now.saturating_sub(at) < HISTORY_MS) {
            return;
        }
        self.dashboard.history_at.set(Some(now));
        let (home, remote) = (self.places.home.clone(), self.remote());
        std::thread::spawn(move || {
            let rows = recent(&home);
            with_app(remote, move |app| {
                // The window may have closed meanwhile.
                if app.dashboard.history_at.get().is_some() {
                    app.dashboard.history.replace(rows);
                    app.show_dashboard();
                }
            });
        });
    }

    fn resume_session(&self, key: &str) {
        let mut resumes = self.dashboard.resumes.borrow_mut();
        if matches!(resumes.get(key), Some(Resume::Until(_))) {
            return;
        }
        // The system may first ask the owner about Terminal, which takes as long as it takes.
        resumes.insert(key.into(), Resume::Until(u64::MAX));
        drop(resumes);
        let (home, remote, key) = (self.places.home.clone(), self.remote(), key.to_owned());
        std::thread::spawn(move || {
            let went = resume(&home, &key);
            with_app(remote, move |app| {
                let step = match went {
                    true => Resume::Until(app.now() + RESUME_MS),
                    false => Resume::Failed,
                };
                app.dashboard.resumes.borrow_mut().insert(key, step);
                app.show_dashboard();
            });
        });
    }

    /// The permission rule for this request: its session's own, or that of all.
    pub(super) fn automation_for(&self, request: &Request) -> Mode {
        let certain = self.is_certain(request);
        let all = self.automation.get();
        let modes = self.dashboard.modes.borrow();
        modes.effective(&request.session, certain, all)
    }

    /// The request is of a session that may have a rule of its own.
    pub(super) fn is_certain(&self, request: &Request) -> bool {
        request.agent.as_deref() == Some("codex")
            && (self.machine.borrow().snapshot().sessions.iter())
                .any(|it| it.id == request.session && it.certain && it.agent == "codex")
    }

    fn choose_mode(&self, session: &str, option: usize) {
        let mode = match option {
            1 => Some(Mode::Off),
            2 => Some(Mode::AutoTools),
            _ => None,
        };
        if self.dashboard.modes.borrow().get(session) == mode {
            return;
        }
        if mode != Some(Mode::AutoTools) {
            self.set_mode(session, mode);
            return;
        }
        self.trust_session(session.to_owned(), |app, _| app.show_dashboard());
    }

    /// Asks first, unless the owner said not to. `then` hears whether the session is trusted.
    pub(super) fn trust_session(&self, session: String, then: impl FnOnce(&Self, bool) + 'static) {
        let mode = Some(Mode::AutoTools);
        let dismissed = (self.settings.borrow()).automation_warning_dismissed(Mode::AutoTools);
        if dismissed {
            let trusted = self.set_mode(&session, mode);
            return then(self, trusted);
        }
        let lang = self.lang();
        let mut question = super::automation_warning(Mode::AutoTools, self.portuguese());
        question.title = say(lang, "sessionAutomationConfirmTitle");
        question.text = [
            say(lang, "sessionAutomationConfirmMessage"),
            say(lang, "sessionAutomationConfirmDetail"),
        ]
        .join("\n\n");
        question.confirm = say(lang, "sessionAutomationConfirmEnable");
        let weak = self.this.clone();
        confirm(self.mtm, question, move |confirmed, ticked| {
            let Some(app) = weak.upgrade() else { return };
            if confirmed && ticked {
                let mut settings = app.settings.borrow_mut();
                report(settings.dismiss_automation_warning(Mode::AutoTools));
            }
            let trusted = confirmed && app.set_mode(&session, mode);
            then(&app, trusted);
        });
    }

    /// Only for a session that is still there, and still certain. Says whether it was done.
    fn set_mode(&self, session: &str, mode: Option<Mode>) -> bool {
        let snapshot = self.machine.borrow().snapshot();
        let certain = (snapshot.sessions.iter()).any(|it| it.id == session && it.certain);
        if mode.is_some() && !certain {
            return false;
        }
        let done = self.dashboard.modes.borrow_mut().set(session, mode);
        if !done {
            let lang = self.lang();
            let title = say(lang, "sessionAutomationLabel");
            show_alert(
                self.mtm,
                &title,
                &say(lang, "sessionAutomationLimitReached"),
            );
        }
        done
    }

    fn arm_dashboard(&self) {
        self.read_history();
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
            DashboardEvent::Picked { session, option } => self.choose_mode(&session, option),
            DashboardEvent::Pressed { session, action } => match action {
                CardAction::MarkRead => {
                    self.huds.borrow_mut().read(&session);
                    self.update_hud();
                }
                CardAction::Resume => {
                    if let Some(key) = session.strip_prefix(HISTORY) {
                        self.resume_session(key);
                    }
                }
                CardAction::ShowOther => {
                    let shown = self.dashboard.show_other.get();
                    self.dashboard.show_other.set(!shown);
                }
                CardAction::Refresh => self.ask_kimi(),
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
                    self.dashboard.history.take();
                    self.dashboard.history_at.set(None);
                    self.dashboard.show_other.set(false);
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

fn button(lang: Lang, action: CardAction, key: &str) -> CardButton {
    CardButton {
        action,
        title: say(lang, key),
        ready: true,
    }
}

fn picker(lang: Lang, mode: Option<Mode>) -> Picker {
    let options = [
        "sessionAutomationFollowGlobal",
        "sessionAutomationAsk",
        "sessionAutomationAutoTools",
    ];
    Picker {
        label: say(lang, "sessionAutomationLabel"),
        options: options.map(|key| say(lang, key)).into(),
        picked: match mode {
            None => 0,
            Some(Mode::Off) => 1,
            Some(_) => 2,
        },
    }
}

/// A card that is not a session at work.
fn plain(id: String, title: String, lines: Vec<String>) -> Card {
    Card {
        session: id,
        heading: None,
        plain: true,
        digit: None,
        gone: false,
        tag: String::new(),
        initials: String::new(),
        title,
        badge: Badge::Idle,
        lines,
        buttons: vec![],
        picker: None,
    }
}

/// `asks` when Kimi can be asked again: whether it is being asked now.
fn quota_card(lang: Lang, section: &Section, asks: Option<bool>, now: f64) -> Card {
    let title = match section.provider {
        "antigravityQuota" => "dashboardQuotaSectionAntigravity",
        "claudeQuota" => "dashboardQuotaSectionClaudeCode",
        "codexQuota" => "dashboardQuotaSectionCodex",
        "codexSparkQuota" => "dashboardQuotaSectionCodexSpark",
        "kimiQuota" => "dashboardQuotaSectionKimiCode",
        _ => "dashboardQuotaSectionDeepseek",
    };
    let mut lines = vec![];
    for line in &section.lines {
        let host = line.host.as_deref();
        lines.extend(words::quota_source(
            lang,
            host,
            line.named,
            line.group,
            line.old_ms,
        ));
        for window in &line.windows {
            let reset = window.reset_at.map(|at| {
                if !window.by_date {
                    return Ok(at - now);
                }
                let date = extras::recap_time::local(at as i64, &SystemZone).date;
                let mut parts = date
                    .split('-')
                    .skip(1)
                    .map(|part| part.parse().unwrap_or(1));
                Err((parts.next().unwrap_or(1), parts.next().unwrap_or(1)))
            });
            lines.push(words::quota_window(
                lang,
                window.label.as_deref(),
                window.weekly,
                window.used,
                window.balance.as_ref(),
                reset,
            ));
        }
    }
    if lines.is_empty() {
        lines.push(say(lang, "dashboardKimiQuotaEmpty"));
    }
    let mut card = plain(
        format!("{QUOTA}{}", section.provider),
        say(lang, title),
        lines,
    );
    if let Some(asking) = asks {
        let key = match asking {
            true => "dashboardKimiQuotaRefreshing",
            false => "dashboardKimiQuotaRefreshShort",
        };
        let mut again = button(lang, CardAction::Refresh, key);
        again.ready = !asking;
        card.buttons.push(again);
    }
    card
}

/// `now` by the wall, as the history's times are.
fn history_card(lang: Lang, recent: &Recent, resume: Option<&Resume>, now: u64) -> Card {
    let row = &recent.row;
    let short: String = row.session.chars().take(8).collect();
    let folder = Path::new(&row.cwd).file_name();
    let folder = folder.map_or_else(|| row.cwd.clone(), |name| name.to_string_lossy().into());
    let ago = words::elapsed(lang, now.saturating_sub(row.last_event_at.max(0.0) as u64));
    let mut lines = vec![[folder, short.clone(), ago].join(" · ")];
    let mut notes = vec![];
    if row.interrupted {
        notes.push(say(lang, "dashboardHistoryInterrupted"));
    }
    if recent.transcript == Some(false) {
        notes.push(say(lang, "dashboardHistoryTranscriptMissing"));
    }
    match resume {
        Some(Resume::Failed) => notes.push(say(lang, "dashboardHistoryResumeFailed")),
        Some(Resume::Unheard) => notes.push(say(lang, "dashboardHistoryNotConfirmed")),
        _ => {}
    }
    if !notes.is_empty() {
        lines.push(notes.join(" · "));
    }
    let waits = matches!(resume, Some(Resume::Until(_)));
    let key = match waits {
        true => "dashboardHistoryResuming",
        false => "dashboardHistoryResume",
    };
    let title = (row.title.clone().filter(|it| !it.is_empty())).unwrap_or(short);
    let mut card = plain(format!("{HISTORY}{}", row.key), title, lines);
    let mut again = button(lang, CardAction::Resume, key);
    again.ready = !waits;
    card.buttons.push(again);
    card
}

fn card(lang: Lang, slot: Slot, now: u64) -> Card {
    let (session, digit) = match slot {
        Slot::Live { session, digit } => (session, digit),
        Slot::Gone { digit, id, title } => {
            return Card {
                tag: tag(&id),
                session: id,
                heading: None,
                plain: false,
                digit: Some(digit),
                gone: true,
                initials: String::new(),
                title,
                badge: Badge::Idle,
                lines: vec![say(lang, "dashboardQuickSelectUnavailable")],
                buttons: vec![],
                picker: None,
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
    if let Some(model) = &session.model {
        lines.push(format!("{}: {model}", say(lang, "dashboardModel")));
    }
    let button = if rules::can_focus(session) {
        Some(button(lang, CardAction::Focus, "dashboardJumpTerminal"))
    } else {
        folder.map(|_| button(lang, CardAction::OpenFolder, "dashboardOpenFolder"))
    };
    Card {
        session: session.id.clone(),
        heading: None,
        plain: false,
        digit,
        gone: false,
        tag: tag(&session.id),
        initials: initials(&agent),
        title: title(session),
        badge: session.badge,
        lines,
        buttons: button.into_iter().collect(),
        picker: None,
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
            model: Some("opus".into()),
            certain: false,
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
        assert_eq!(shown.lines.len(), 6);
        assert_eq!(shown.lines[5], "Model: opus");
        assert_eq!(shown.lines[0], "Claude Code · Running · 2m ago");
        assert_eq!(shown.lines[1], "/work/project");
        assert_eq!(shown.lines[3], "Plan 1/4 · 25%");
        assert_eq!(shown.lines[4], "Context: 50,000 / 200,000 (25%)");
        assert_eq!(shown.buttons[0].action, CardAction::Focus);
    }

    #[test]
    fn without_a_terminal_it_opens_the_folder() {
        let mut session = session();
        session.focus = None;
        session.event.clear();
        session.context = None;
        session.plan = None;
        session.model = None;
        let shown = live(&session, Lang::Portuguese);
        assert_eq!(shown.buttons[0].action, CardAction::OpenFolder);
        assert_eq!(shown.lines.len(), 2);
        session.cwd = None;
        session.headless = true;
        let shown = live(&session, Lang::English);
        assert!(shown.buttons.is_empty());
        assert!(shown.lines[0].ends_with("Headless"));
    }

    #[test]
    fn an_old_session_can_be_taken_up_again_once_at_a_time() {
        let row = extras::history::Row {
            agent: "claude-code".into(),
            session: "0123456789".into(),
            profile: extras::history::Profile::Default,
            key: "k".into(),
            cwd: "/work/project".into(),
            title: None,
            last_state: None,
            first_seen_at: 0.0,
            last_event_at: 0.0,
            ended_at: None,
            boot_approx_at: None,
            interrupted: true,
        };
        let mut recent = Recent {
            row,
            transcript: Some(true),
            certain: true,
        };
        let card = history_card(Lang::English, &recent, None, 120_000);
        assert_eq!(card.title, "01234567");
        assert_eq!(card.lines, ["project · 01234567 · 2m ago", "Interrupted"]);
        assert!(card.plain && card.buttons[0].ready);
        let waits = Resume::Until(1);
        assert!(!history_card(Lang::English, &recent, Some(&waits), 0).buttons[0].ready);
        recent.transcript = Some(false);
        let card = history_card(Lang::English, &recent, Some(&Resume::Failed), 0);
        let want = "Interrupted · Transcript gone · Could not resume";
        assert_eq!(card.lines[1], want);
        assert!(card.buttons[0].ready);
    }

    #[test]
    fn limits_become_a_card() {
        let now = 1_000_000.0;
        let source = json!({ "claudeQuota": { "lastSeenAt": now, "group": {
            "claudeFiveHour": { "usedPercent": 25, "resetAt": now + 3_900_000.0 },
        }}});
        let sections = quota_lines::sections(&[source], now);
        let card = quota_card(Lang::English, &sections[0], None, now);
        assert_eq!(card.title, "Claude Code");
        assert_eq!(card.lines, ["5h: 25% · Resets in 1h 5m"]);
        let kimi = Section {
            provider: "kimiQuota",
            lines: vec![],
        };
        let card = quota_card(Lang::English, &kimi, Some(true), now);
        assert!(!card.lines[0].is_empty() && !card.buttons[0].ready);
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
