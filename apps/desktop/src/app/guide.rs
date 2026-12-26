//! The guide of the first run (`src/tutorial.js` of clawd-on-desk) and the import of its
//! settings. The guide has five pages in a landscape where the pet stands, made of the same rows
//! as the Settings window, so the keyboard and VoiceOver work in it the same way.

use super::settings_window::{say, works};
use super::{App, HookStatus, report, show_alert, with_app};
use crate::themes::PREFERRED;
use crate::tools;
use agents::install::Status;
use clawd_core::State;
use platform::native::{
    Change, Input, Page, PageRow, PageSection, SettingsEvent, SettingsWindow, edit_menu,
};
use platform::{Scene, Steps};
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
    /// Connects or disconnects Claude Code, or another tool.
    Claude,
    Tool(&'static str),
    /// Downloads the preferred pet, or stops doing it.
    Pet,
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

    fn row(&mut self, row: Row, label: String, description: String, input: Input) -> PageRow {
        let id = self.rows.len();
        self.rows.push(row);
        PageRow {
            id,
            label,
            description,
            input,
            enabled: true,
        }
    }

    fn add(&mut self, row: Row, label: String, description: String, input: Input) {
        if self.sections.is_empty() {
            self.section(String::new());
        }
        let row = self.row(row, label, description, input);
        if let Some(section) = self.sections.last_mut() {
            section.rows.push(row);
        }
    }

    /// A button under the page.
    fn step(&mut self, row: Row, title: String) -> Option<PageRow> {
        Some(self.row(row, title.clone(), String::new(), Input::Button(title)))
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

/// What the pet does over each page.
const POSES: [State; 5] = [
    State::Idle,
    State::Working,
    State::Thinking,
    State::Notification,
    State::Attention,
];

impl App {
    /// On the first run, until it is closed once.
    pub fn offer_guide(&self) {
        if !self.settings.borrow().flag("tutorialSeen") {
            self.open_guide();
            // The page says what comes, from whom and under which licence, and can stop it.
            if self.settings.borrow().theme().is_none() && !self.has_theme(PREFERRED) {
                self.download_pet(PREFERRED);
            }
        }
    }

    pub fn open_guide(&self) {
        let lang = self.lang();
        if self.guide.window.borrow().is_none() {
            self.guide.step.set(0);
            let weak = self.this.clone();
            let window = SettingsWindow::guide(
                self.mtm,
                &words(lang, "tutorialWindowTitle"),
                &STEPS.map(|step| say(lang, step)),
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

    /// For looking at one of its pages.
    pub fn open_guide_at(&self, step: usize) {
        self.open_guide();
        self.guide.step.set(step.min(STEPS.len() - 1));
        self.show_guide();
    }

    pub(super) fn guide_is_open(&self) -> bool {
        let window = self.guide.window.borrow();
        window.as_ref().is_some_and(SettingsWindow::is_visible)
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
                if let Some(pet) = self.pet_offer(lang, PREFERRED) {
                    let input = match pet.button {
                        Some(title) => Input::Button(title),
                        None => Input::Note(String::new()),
                    };
                    page.add(Row::Pet, pet.name, pet.description, input);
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
                page.button(Row::Settings("theme"), words(lang, "tutorialFeatureThemes"));
                ("tutorialDoneTitle", "tutorialDoneBody")
            }
        };
        let last = step + 1 == STEPS.len();
        let steps = Steps {
            back: (step > 0)
                .then(|| page.step(Row::Go(step - 1), say(lang, "tutorialBack")))
                .flatten(),
            skip: (!last)
                .then(|| page.step(Row::Finish, say(lang, "tutorialSkip")))
                .flatten(),
            next: match step {
                _ if last => page.step(Row::Finish, say(lang, "tutorialFinish")),
                0 => page.step(Row::Go(1), say(lang, "tutorialGetStarted")),
                _ => page.step(Row::Go(step + 1), say(lang, "tutorialContinue")),
            },
        };
        // The land waits for the pet chosen while its theme is being read.
        let is_here = *self.wanted.borrow() == self.pet.theme();
        let pose = POSES[step.min(POSES.len() - 1)];
        let scene = Scene {
            pet: is_here.then(|| self.pet.skin().portrait(pose)).flatten(),
            tall: step == 0 || last,
        };
        self.guide.rows.replace(page.rows);
        Page {
            title: words(lang, title),
            subtitle: words(lang, subtitle),
            folds: Vec::new(),
            parts: Vec::new(),
            sections: page.sections,
            scene: Some(scene),
            steps,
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
            page.add(row, name.into(), words(lang, about), Input::Switch(on));
        };
        let mut found = false;
        // Unreadable files are explained in the menu, and left alone here.
        if let Some(status) = self.hook_status()
            && !matches!(status, HookStatus::Unreadable(_))
        {
            found = true;
            let on = status == HookStatus::Installed;
            add("Claude Code", on, Row::Claude);
        }
        let node = self.hook.borrow().clone().flatten().map(|hook| hook.node);
        for tool in tools::tools(&self.places.home, node.as_deref()) {
            if !matches!(tool.status, Status::Unreadable(_)) {
                found = true;
                let on = tool.status == Status::Installed;
                add(tool.name, on, Row::Tool(tool.id));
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
                    self.look_for_newer_pet();
                }
                return;
            }
            SettingsEvent::Changed { row, change } => {
                let row = self.guide.rows.borrow().get(row).cloned();
                match (row, change) {
                    (Some(Row::Control(control)), change) => self.control_changed(control, change),
                    (Some(Row::Go(step)), Change::Press) => self.guide.step.set(step),
                    (Some(Row::Finish), Change::Press) => return self.close_guide(),
                    (Some(Row::Claude), Change::Flag(true)) => self.install_hooks(),
                    (Some(Row::Claude), Change::Flag(false)) => self.remove_hooks(),
                    (Some(Row::Tool(id)), Change::Flag(true)) => self.connect_tool(id.into()),
                    (Some(Row::Tool(id)), Change::Flag(false)) => self.disconnect_tool(id.into()),
                    (Some(Row::Pet), Change::Press) => self.pet_offer_pressed(PREFERRED),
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
