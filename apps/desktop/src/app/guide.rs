//! The guide of the first run (`src/tutorial.js` of clawd-on-desk) and the import of its
//! settings. The guide is the Settings window with its own five pages, so the keyboard and
//! VoiceOver work in it the same way.

use super::settings_window::{say, works};
use super::{App, HookStatus, report, show_alert, with_app};
use crate::tools;
use agents::install::Status;
use platform::native::{
    Change, Input, Page, PageRow, PageSection, SettingsEvent, SettingsWindow, edit_menu,
};
use serde_json::Value;
use settings::import;
use std::cell::{Cell, RefCell};
use ui::{Control, Lang};

const STEPS: [&str; 5] = [
    "ownGuideWelcome",
    "ownGuideTools",
    "ownGuideShortcuts",
    "ownGuideMore",
    "ownGuideDone",
];

#[derive(Clone)]
enum Row {
    Control(&'static Control),
    Go(usize),
    Finish,
    /// Connects or disconnects Claude Code.
    Claude(bool),
    Tool(&'static str, bool),
    Settings(&'static str),
    Import,
    Nothing,
}

#[derive(Default)]
pub(super) struct Guide {
    window: RefCell<Option<SettingsWindow>>,
    rows: RefCell<Vec<Row>>,
    step: Cell<usize>,
}

/// The original's name is in its words.
fn words(lang: Lang, key: &str) -> String {
    say(lang, key).replace("Clawd on Desk", "Clawd Native")
}

fn control(key: &str) -> Option<(&'static str, &'static Control)> {
    let sections = ui::tabs().iter().flat_map(|tab| &tab.sections);
    let mut rows = sections.flat_map(|section| &section.rows);
    let row = rows.find(|row| match &row.control {
        Control::Choice { key: own, .. } => *own == key,
        Control::Shortcut { action } => *action == key,
        _ => false,
    })?;
    Some((row.label, &row.control))
}

/// Builds a page and remembers what each row stands for.
#[derive(Default)]
struct Build {
    sections: Vec<PageSection>,
    rows: Vec<Row>,
}

impl Build {
    fn section(&mut self, title: String) {
        let rows = vec![];
        self.sections.push(PageSection { title, rows });
    }

    fn add(&mut self, row: Row, label: String, description: String, input: Input) {
        if self.sections.is_empty() {
            self.section(String::new());
        }
        if let Some(section) = self.sections.last_mut() {
            section.rows.push(PageRow {
                id: self.rows.len(),
                label,
                description,
                input,
                enabled: true,
            });
            self.rows.push(row);
        }
    }

    fn button(&mut self, row: Row, title: String) {
        self.add(row, title.clone(), String::new(), Input::Button(title));
    }
}

/// The settings that are safe to bring: those with a control that works here, but nothing
/// that lets an agent go on by itself, writes to another program or opens the computer.
fn importable() -> Vec<&'static str> {
    const NEVER: [&str; 6] = [
        "permissionAutomationMode",
        "manageClaudeHooksAutomatically",
        "autoStartWithClaude",
        "openAtLogin",
        "claudeQuotaCollectionEnabled",
        "recapEnabled",
    ];
    let rows = (ui::tabs().iter())
        .filter(|tab| {
            !matches!(
                tab.id,
                "phone" | "telegram" | "feishu" | "slack" | "discord"
            )
        })
        .flat_map(|tab| tab.sections.iter().flat_map(|section| &section.rows));
    let mut keys: Vec<_> = rows
        .filter(|row| works(&row.control))
        .filter_map(|row| match &row.control {
            Control::Switch { key, .. }
            | Control::Choice { key, .. }
            | Control::Slider { key, .. }
            | Control::Number { key, .. } => Some(*key),
            Control::Shortcut { .. } => Some("shortcuts"),
            _ => None,
        })
        .filter(|key| !NEVER.contains(key) && !crate::remote::KEYS.contains(key))
        .collect();
    keys.push("sessionAliases");
    keys.sort_unstable();
    keys.dedup();
    keys
}

impl App {
    /// On the first run, until it is closed once.
    pub fn offer_guide(&self) {
        if !self.settings.borrow().flag("tutorialSeen") {
            self.open_guide();
        }
    }

    pub fn open_guide(&self) {
        let lang = self.lang();
        if self.guide.window.borrow().is_none() {
            self.guide.step.set(0);
            let weak = self.this.clone();
            let window = SettingsWindow::new(
                self.mtm,
                &words(lang, "tutorialWindowTitle"),
                &STEPS.map(|step| say(lang, step)),
                None,
                move |event| {
                    let Some(app) = weak.upgrade() else { return };
                    if matches!(event, SettingsEvent::Closed(_)) {
                        // At once, as the app may be about to end.
                        app.guide_seen();
                    }
                    with_app(app.remote(), |app| app.guide_event(event));
                },
            );
            self.guide.window.replace(Some(window));
        }
        edit_menu(self.mtm, self.portuguese());
        self.show_guide();
        if let Some(window) = &*self.guide.window.borrow() {
            window.open();
        }
    }

    pub(super) fn close_guide(&self) {
        if let Some(window) = &*self.guide.window.borrow() {
            window.close();
        }
    }

    fn guide_seen(&self) {
        if !self.settings.borrow().flag("tutorialSeen") {
            report((self.settings.borrow_mut()).set("tutorialSeen", true.into()));
        }
    }

    pub(super) fn guide_language_changed(&self) {
        let lang = self.lang();
        if let Some(window) = &*self.guide.window.borrow() {
            let steps = STEPS.map(|step| say(lang, step));
            window.set_tabs(&words(lang, "tutorialWindowTitle"), &steps);
        }
    }

    pub(super) fn show_guide(&self) {
        let window = self.guide.window.borrow();
        let Some(window) = &*window else { return };
        let page = self.guide_page(self.guide.step.get());
        let scale = self.settings.borrow().text_scale();
        window.show_page(self.guide.step.get(), &page, scale);
    }

    fn guide_page(&self, step: usize) -> Page {
        let lang = self.lang();
        let mut page = Build::default();
        let (title, subtitle) = match step {
            0 => {
                if let Some((label, control)) = control("lang") {
                    let input = self.input(lang, control);
                    page.add(
                        Row::Control(control),
                        say(lang, label),
                        String::new(),
                        input,
                    );
                }
                if import::find(&self.places.home).is_some() {
                    page.button(Row::Import, say(lang, "ownBring"));
                }
                ("tutorialWelcomeTitle", "tutorialWelcomeBody")
            }
            1 => {
                self.guide_tools(lang, &mut page);
                ("tutorialAgentsTitle", "tutorialAgentsSub")
            }
            2 => {
                page.section(say(lang, "tutorialShortcutsEditableTitle"));
                for action in [
                    "togglePet",
                    "permissionAllow",
                    "permissionDeny",
                    "quickSelectSession",
                ] {
                    if let Some((label, control)) = control(action) {
                        let input = self.input(lang, control);
                        page.add(
                            Row::Control(control),
                            say(lang, label),
                            String::new(),
                            input,
                        );
                    }
                }
                page.section(say(lang, "tutorialShortcutsFixedTitle"));
                for label in ["shortcutLabelPetReveal", "shortcutLabelOpenDashboard"] {
                    let about = Input::Note(words(lang, label));
                    page.add(Row::Nothing, String::new(), String::new(), about);
                }
                ("tutorialShortcutsTitle", "tutorialShortcutsSub")
            }
            3 => {
                for (label, tab) in [
                    ("tutorialFeatureDashboard", "sessions"),
                    ("tutorialFeatureThemes", "theme"),
                    ("tutorialFeatureMobile", "phone"),
                    ("tutorialFeatureAuto", "permissions"),
                ] {
                    let about = words(lang, &format!("{label}Desc"));
                    let open = Input::Button(say(lang, "tutorialDoneOpenSettings"));
                    page.add(Row::Settings(tab), words(lang, label), about, open);
                }
                ("tutorialFeaturesTitle", "tutorialFeaturesSub")
            }
            _ => {
                page.button(
                    Row::Settings("general"),
                    say(lang, "tutorialDoneOpenSettings"),
                );
                ("tutorialDoneTitle", "tutorialDoneBody")
            }
        };
        page.section(format!("{} / {}", step + 1, STEPS.len()));
        if step + 1 == STEPS.len() {
            page.button(Row::Finish, say(lang, "tutorialFinish"));
        } else {
            let next = if step == 0 {
                "tutorialGetStarted"
            } else {
                "tutorialContinue"
            };
            page.button(Row::Go(step + 1), say(lang, next));
        }
        if step > 0 {
            page.button(Row::Go(step - 1), say(lang, "tutorialBack"));
        }
        if step + 1 < STEPS.len() {
            page.button(Row::Finish, say(lang, "tutorialSkip"));
        }
        self.guide.rows.replace(page.rows);
        Page {
            title: words(lang, title),
            subtitle: words(lang, subtitle),
            sections: page.sections,
        }
    }

    /// The tools found on this Mac. Nothing is connected without a click.
    fn guide_tools(&self, lang: Lang, page: &mut Build) {
        let mut add = |name: &str, on: bool, row: Row| {
            let about = if on {
                "tutorialAgentsActiveRowDesc"
            } else {
                "tutorialAgentsInstallRowDesc"
            };
            let press = if on { "ownDisconnect" } else { "ownConnect" };
            let input = Input::Button(say(lang, press));
            page.add(row, name.into(), words(lang, about), input);
        };
        let mut found = false;
        // Unreadable files are explained in the menu, and left alone here.
        if let Some(status) = self.hook_status()
            && !matches!(status, HookStatus::Unreadable(_))
        {
            found = true;
            let on = status == HookStatus::Installed;
            add("Claude Code", on, Row::Claude(!on));
        }
        let node = self.hook.borrow().clone().flatten().map(|hook| hook.node);
        for tool in tools::tools(&self.places.home, node.as_deref()) {
            if !matches!(tool.status, Status::Unreadable(_)) {
                found = true;
                let on = tool.status == Status::Installed;
                add(tool.name, on, Row::Tool(tool.id, !on));
            }
        }
        if !found {
            let none = words(lang, "tutorialAgentsEmpty");
            page.add(
                Row::Nothing,
                String::new(),
                String::new(),
                Input::Note(none),
            );
        }
        page.button(
            Row::Settings("agents"),
            say(lang, "tutorialAgentsOpenSettings"),
        );
    }

    fn guide_event(&self, event: SettingsEvent) {
        match event {
            SettingsEvent::Tab(step) => self.guide.step.set(step.min(STEPS.len() - 1)),
            SettingsEvent::Closed(_) => {
                self.register_shortcuts();
                let closed = (self.guide.window.borrow().as_ref())
                    .is_some_and(|window| !window.is_visible());
                if closed {
                    self.guide.window.take();
                    self.guide.rows.take();
                }
                return;
            }
            SettingsEvent::Changed { row, change } => {
                let row = self.guide.rows.borrow().get(row).cloned();
                match (row, change) {
                    (Some(Row::Control(control)), change) => self.control_changed(control, change),
                    (Some(Row::Go(step)), Change::Press) => self.guide.step.set(step),
                    (Some(Row::Finish), Change::Press) => return self.close_guide(),
                    (Some(Row::Claude(true)), Change::Press) => self.install_hooks(),
                    (Some(Row::Claude(false)), Change::Press) => self.remove_hooks(),
                    (Some(Row::Tool(id, true)), Change::Press) => self.connect_tool(id.into()),
                    (Some(Row::Tool(id, false)), Change::Press) => self.disconnect_tool(id.into()),
                    (Some(Row::Settings(tab)), Change::Press) => self.open_settings_at(Some(tab)),
                    (Some(Row::Import), Change::Press) => self.import_original(),
                    _ => return,
                }
            }
        }
        self.show_guide();
    }

    /// Asks, then brings the settings of clawd-on-desk that this version has.
    pub(super) fn import_original(&self) {
        let raw = import::find(&self.places.home).and_then(|file| import::read(&file));
        let found = raw.and_then(|raw| import::pick(&raw, &importable()));
        let Some(found) = found.filter(|found| !found.is_empty()) else {
            let lang = self.lang();
            return show_alert(self.mtm, &say(lang, "ownBring"), &say(lang, "ownBringNone"));
        };
        self.ask_first("ownBringTitle", "ownBringWhy", "ownBringGo", move |app| {
            app.bring(found);
            let lang = app.lang();
            show_alert(app.mtm, &say(lang, "ownBringDone"), "");
        });
    }

    fn bring(&self, found: Vec<(&'static str, Value)>) {
        for (key, value) in found {
            if self.setting(key) != value {
                self.change_setting(key, value);
            }
        }
        self.sessions_renamed();
        self.show_dashboard();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_dangerous_is_imported() {
        let keys = importable();
        for key in ["lang", "soundVolume", "textScale", "shortcuts", "gravity"] {
            assert!(keys.contains(&key), "{key}");
        }
        for key in [
            "permissionAutomationMode",
            "openAtLogin",
            "mobileEnabled",
            "tgApproval",
            "theme",
            "agents",
            "remoteSsh",
        ] {
            assert!(!keys.contains(&key), "{key}");
        }
        assert!(keys.iter().all(|key| settings::field(key).is_some()));
    }

    #[test]
    fn every_word_of_the_guide_exists() {
        for lang in [Lang::English, Lang::Portuguese] {
            for key in ui::guide::GUIDE_WORDS.iter().chain(&STEPS) {
                assert!(ui::text(lang, key).is_some(), "{key}");
            }
        }
    }
}
