//! The App's side of the Settings window: the tabs of the `ui` crate drawn by `platform`, and
//! each change saved and applied to the pet that is running, as the original's
//! `settings-effect-router.js`. What cannot be saved is explained and goes back.

use super::{
    App, Hold, Mode, Shortcut, Shortcuts, StatusItem, confirm, prefers_portuguese, report,
    set_text_scale, show_alert, with_app,
};
use crate::remote as channels;
use crate::tools;
use ::channels::feishu::settings::{Recipient, recipient};
use ::channels::hub::Channel;
use agents::claude::{self, StatusLine};
use platform::Rect;
use platform::native::{
    Change, Confirm, Fold, Input, Page, PageRow, PageSection, SettingsEvent, SettingsWindow,
    bundle_resources, edit_menu, opens_at_login, set_opens_at_login, show_in_dock,
};
use serde_json::{Map, Value, json};
use std::io;
use ui::{Command, Control, Field, Lang, Panel, Shown, text};

/// What a row of the open page stands for.
pub(super) enum Target {
    Control(&'static Control),
    /// Picks the AI tool shown below it, by its place in the list.
    Agent,
    /// Forgets this paired phone.
    Revoke(String),
    /// A row about a computer followed through SSH.
    Host(super::hosts::HostRow),
    /// A row about the extra pets.
    Pet(super::companions::PetRow),
    /// A row about a tool found or a program registered.
    Program(super::programs::ProgramRow),
    /// Footprints' period, and the tool that stands out.
    RecapPeriod,
    RecapAgent,
    /// A row about what shows beside the pet, or about an account with a key.
    Quota(super::quota_rows::QuotaRow),
    /// Whether a throw goes on into the next display.
    ThrowAcross,
    /// How much teasing the pet takes.
    Patience,
    /// A row about what moves.
    Performance(super::performance::PerformanceRow),
    /// A button of the Doctor tab.
    Doctor(super::doctor_tab::DoctorRow),
    /// A row of the Theme tab or of *Animation & sound*.
    Theme(super::theme_tabs::ThemeRow),
    /// The button about a new version of the app.
    Update,
    Nothing,
}

/// Whether this version acts on the control. The others are shown greyed out, with a note,
/// until their task or stage comes.
pub(super) fn works(control: &Control) -> bool {
    match control {
        Control::Switch { key, .. } => *key != "openAtLogin" || bundle_resources().is_some(),
        // Codex's own notification sound (stage 7's gaps).
        Control::AgentSwitch { flag, .. } => *flag != "nativeNotificationSoundEnabled",
        _ => true,
    }
}

/// `⌃⌥⇧⌘Y`, as macOS writes it, or `Ctrl+Alt+Shift+Y`, as Windows does.
fn readable(accelerator: &str) -> String {
    written(accelerator, cfg!(windows))
}

fn written(accelerator: &str, on_windows: bool) -> String {
    let mut signs = [false; 4];
    let mut key = "";
    for part in accelerator.split('+') {
        match part {
            // One key on Windows.
            "CommandOrControl" if on_windows => signs[0] = true,
            "Control" => signs[0] = true,
            "Alt" => signs[1] = true,
            "Shift" => signs[2] = true,
            "CommandOrControl" => signs[3] = true,
            other => key = other,
        }
    }
    let key = match key {
        "Up" => "↑",
        "Down" => "↓",
        "Left" => "←",
        "Right" => "→",
        "Escape" if on_windows => "Esc",
        _ if on_windows => key,
        "Enter" => "↩",
        "Escape" => "⎋",
        "Tab" => "⇥",
        "Backspace" => "⌫",
        "Delete" => "⌦",
        other => other,
    };
    let names = if on_windows {
        ["Ctrl+", "Alt+", "Shift+", ""]
    } else {
        ["⌃", "⌥", "⇧", "⌘"]
    };
    let signs = signs.iter().zip(names);
    let signs: String = signs.filter(|(on, _)| **on).map(|(_, sign)| sign).collect();
    signs + key
}

/// The name of the system's symbol beside a tab.
fn sign(tab: &str) -> &'static str {
    match tab {
        "general" => "slider.horizontal.3",
        "performance" => "speedometer",
        "pet" => "pawprint",
        "companions" => "person.2",
        "notifications" => "bell",
        "sessions" => "rectangle.stack",
        "permissions" => "checkmark.shield",
        "agents" => "powerplug",
        "theme" => "paintpalette",
        "animOverrides" => "speaker.wave.2",
        "shortcuts" => "keyboard",
        "remoteSsh" => "server.rack",
        "phone" => "iphone",
        "telegram" => "paperplane",
        "slack" => "number",
        "discord" => "gamecontroller",
        "feishu" => "bubble.left.and.bubble.right",
        "recap" => "chart.bar",
        "doctor" => "stethoscope",
        "about" => "info.circle",
        _ => "circle",
    }
}

/// The original's words, or the key when there are none.
pub(super) fn say(lang: Lang, key: &str) -> String {
    text(lang, key).unwrap_or(key).to_owned()
}

impl App {
    /// The language of everything the app says.
    pub(super) fn portuguese(&self) -> bool {
        self.settings.borrow().portuguese(prefers_portuguese())
    }

    pub(super) fn lang(&self) -> Lang {
        if self.portuguese() {
            Lang::Portuguese
        } else {
            Lang::English
        }
    }

    /// Opens the window where it was left, or brings it forward.
    pub fn open_settings(&self) {
        if self.settings_window.borrow().is_none() {
            let saved = self.settings.borrow().get("settingsWindowBounds").clone();
            let side = |name: &str| saved[name].as_f64();
            let frame = (|| {
                Some(Rect {
                    x: side("x")?,
                    y: side("y")?,
                    w: side("width")?,
                    h: side("height")?,
                })
            })();
            let (weak, lang) = (self.this.clone(), self.lang());
            let window = SettingsWindow::new(
                self.mtm,
                &say(lang, "settingsWindowTitle"),
                &tab_titles(lang),
                frame,
                move |event| {
                    if let Some(app) = weak.upgrade() {
                        app.settings_event(event);
                    }
                },
            );
            let signs: Vec<_> = ui::tabs().iter().map(|tab| sign(tab.id)).collect();
            window.set_signs(&signs);
            self.settings_window.replace(Some(window));
        }
        edit_menu(self.mtm, self.portuguese());
        self.show_settings();
        if let Some(window) = &*self.settings_window.borrow() {
            window.open();
        }
    }

    /// For measuring what is left once the window is gone.
    /// The window on one of its tabs.
    pub fn open_settings_at(&self, tab: Option<&str>) {
        let tab = tab.and_then(|id| ui::tabs().iter().position(|tab| tab.id == id));
        self.settings_tab
            .set(tab.unwrap_or(self.settings_tab.get()));
        self.doctor.forget();
        self.open_settings();
    }

    pub fn close_settings_after(&self, wait: std::time::Duration) {
        let remote = self.remote();
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            with_app(remote, |app| {
                if let Some(window) = &*app.settings_window.borrow() {
                    window.close();
                }
            });
        });
    }

    /// The page again, soon: with what is saved now, after anything changed. Not at once, as a
    /// control may still be in the middle of telling about it.
    pub(super) fn refresh_settings(&self) {
        if self.settings_window.borrow().is_some() {
            with_app(self.remote(), |app| app.show_settings());
        }
        with_app(self.remote(), App::show_guide);
    }

    fn show_settings(&self) {
        let window = self.settings_window.borrow();
        let Some(window) = &*window else { return };
        let tab = self.settings_tab.get().min(ui::tabs().len() - 1);
        let page = self.page(&ui::tabs()[tab]);
        let scale = self.settings.borrow().get("textScale").as_f64();
        window.show_page(tab, &page, scale.unwrap_or(1.0));
        window.set_pet(self.pet.skin().portrait(clawd_core::State::Idle).as_ref());
    }

    /// A setting as the window shows it: some are more than what the file says.
    pub(super) fn setting(&self, key: &str) -> Value {
        match key {
            // This app's own default, until one is chosen.
            "size" => format!("P:{}", self.sizing.get().share()).into(),
            "keepSizeAcrossDisplays" => self.sizing.get().keeps().into(),
            // *Auto-approve* lasts until the app closes and is never saved.
            "permissionAutomationMode" => match self.automation.get() {
                Mode::Off => "off".into(),
                Mode::AutoTools => "auto-tools".into(),
                Mode::Unattended => "unattended".into(),
            },
            "manageClaudeHooksAutomatically" => self.settings.borrow().manages_hooks().into(),
            "openAtLogin" => opens_at_login().into(),
            "lang" if self.portuguese() => "pt-BR".into(),
            "lang" => "en".into(),
            "shortcuts" => saved_shortcuts(&self.shortcuts.borrow()),
            key => self.settings.borrow().get(key).clone(),
        }
    }

    fn page(&self, tab: &'static ui::Tab) -> Page {
        let lang = self.lang();
        match tab.id {
            "theme" => return self.theme_page(lang),
            "companions" => return self.companions_page(lang),
            "doctor" => return self.doctor_page(lang),
            "performance" => return self.performance_page(lang),
            "remoteSsh" => return self.hosts_page(lang),
            "animOverrides" => return self.animations_page(lang),
            _ => {}
        }
        let get = |key: &str| self.setting(key);
        let mut targets = Vec::new();
        let mut sections = Vec::new();
        let (mut folds, mut parts) = (Vec::new(), Vec::new());
        let agents = tab.id == "agents";
        let shown_agent = self.shown_agent();
        for (at, section) in tab.sections.iter().enumerate() {
            // One tool at a time: all of them at once are hundreds of controls.
            if agents && at == 1 {
                sections.push(self.agent_picker(lang, tab, shown_agent, targets.len()));
                targets.push(Target::Agent);
            }
            if agents && at > 0 && at - 1 != shown_agent {
                continue;
            }
            let mut rows = Vec::new();
            for row in section.rows.iter().filter(|row| row.visible(&get)) {
                if matches!(row.control, Control::Panel(Panel::Devices)) {
                    self.device_rows(lang, row.label, &mut targets, &mut rows);
                    continue;
                }
                let works = works(&row.control);
                let description = if works {
                    row.description
                } else {
                    Some("ownNotYet")
                };
                rows.push(PageRow {
                    id: targets.len(),
                    label: say(lang, row.label),
                    description: description.map_or(String::new(), |key| say(lang, key)),
                    input: self.input(lang, &row.control),
                    enabled: works && row.enabled(&get),
                });
                targets.push(Target::Control(&row.control));
                // Part of gravity, and not one of the original's settings.
                if row.label == "rowGravity" {
                    let open = self.gravity_open.get();
                    let name = if open {
                        "ownGravityClose"
                    } else {
                        "ownGravityOpen"
                    };
                    folds.push(Fold {
                        row: targets.len() - 1,
                        open,
                        name: say(lang, name),
                    });
                    if !open {
                        continue;
                    }
                    let falls = self.gravity.get();
                    let about = if falls {
                        "ownThrowAcrossDesc"
                    } else {
                        "ownThrowAcrossOff"
                    };
                    parts.push(targets.len());
                    rows.push(PageRow {
                        id: targets.len(),
                        label: say(lang, "ownThrowAcross"),
                        description: say(lang, about),
                        input: Input::Switch(self.settings.borrow().throws_across()),
                        enabled: falls,
                    });
                    targets.push(Target::ThrowAcross);
                }
            }
            if !rows.is_empty() {
                sections.push(PageSection {
                    title: section.title.map_or(String::new(), |key| say(lang, key)),
                    rows,
                });
            }
        }
        if agents {
            let more = self.program_sections(lang, &mut targets);
            sections.splice(1.min(sections.len())..1.min(sections.len()), more);
        }
        if tab.id == "about" {
            let rows = self.update_rows(lang, &mut targets);
            let first = PageSection {
                title: String::new(),
                rows,
            };
            sections.insert(0, first);
            sections.push(PageSection {
                title: String::new(),
                rows: vec![PageRow {
                    id: targets.len(),
                    label: say(lang, "ownBasedOn"),
                    description: String::new(),
                    input: Input::Note("Clawd on Desk (rullerzhou-afk/clawd-on-desk)".into()),
                    enabled: true,
                }],
            });
            targets.push(Target::Nothing);
        }
        if tab.id == "pet" {
            sections.push(self.patience_section(lang, &mut targets));
        }
        if tab.id == "sessions" {
            let more = self.quota_sections(lang, &mut targets);
            let after = 2.min(sections.len());
            sections.splice(after..after, more);
        }
        if tab.id == "recap" {
            let summary = self.recap_sections(lang, &mut targets);
            sections.splice(0..0, summary);
        }
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, tab.title),
            subtitle: tab.subtitle.map_or(String::new(), |key| say(lang, key)),
            sections,
            folds,
            parts,
            ..Page::default()
        }
    }

    /// The tool picked on its tab, or the first one the pet follows.
    fn shown_agent(&self) -> usize {
        let followed = || other_agents().position(|agent| tools::is_followed(&agent.id));
        (self.settings_agent.get()).unwrap_or_else(|| followed().unwrap_or(0))
    }

    /// The list of tools; the ones followed have a mark.
    fn agent_picker(
        &self,
        lang: Lang,
        tab: &'static ui::Tab,
        picked: usize,
        id: usize,
    ) -> PageSection {
        let names = tab.sections[1..].iter().zip(other_agents());
        let options = names.map(|(section, agent)| {
            let name = section.title.unwrap_or_default();
            if tools::is_followed(&agent.id) {
                format!("{name} ✓")
            } else {
                name.to_owned()
            }
        });
        PageSection {
            title: say(lang, "ownOtherTools"),
            rows: vec![PageRow {
                id,
                label: say(lang, "ownShownTool"),
                description: say(lang, "ownShownToolDesc"),
                input: Input::Choice {
                    options: options.collect(),
                    picked,
                },
                enabled: true,
            }],
        }
    }

    pub(super) fn input(&self, lang: Lang, control: &Control) -> Input {
        let get = |key: &str| self.setting(key);
        let shown = control.shown(&get);
        let flag = matches!(shown, Some(Shown::Flag(true)));
        let words = |options: &[(Value, &'static str)]| {
            options.iter().map(|(_, key)| say(lang, key)).collect()
        };
        let picked = match shown {
            Some(Shown::Pick(at)) => at,
            _ => 0,
        };
        let amount = match shown {
            Some(Shown::Amount(amount)) => amount,
            _ => 0.0,
        };
        match control {
            Control::Switch { .. }
            | Control::AgentSwitch { .. }
            | Control::Field {
                kind: Field::Flag, ..
            } => Input::Switch(flag),
            Control::Choice { options, .. }
            | Control::Field {
                kind: Field::Choice(options),
                ..
            } => choice(control, words(options), picked),
            Control::Slider {
                scale,
                min,
                max,
                step,
                unit,
                ..
            } => Input::Slider {
                value: amount,
                min: *min,
                max: *max,
                step: *step,
                unit: match unit {
                    Some(unit) => say(lang, unit),
                    None if *scale == ui::Scale::Percent => "%".into(),
                    None => String::new(),
                },
            },
            Control::Number { unit, zero, .. } => Input::Number {
                value: amount,
                unit: say(lang, unit),
                zero: zero.map_or(String::new(), |key| say(lang, key)),
            },
            Control::Shortcut { .. } => Input::Shortcut {
                text: match shown {
                    Some(Shown::Keys(keys)) if !keys.is_empty() => readable(&keys),
                    _ => say(lang, "shortcutUnassigned"),
                },
                listening: say(lang, "shortcutRecordingHint"),
            },
            Control::Field {
                kind: Field::Text { placeholder, .. },
                ..
            } => Input::Text {
                value: match shown {
                    Some(Shown::Text(text)) => text,
                    _ => String::new(),
                },
                placeholder: placeholder.map_or(String::new(), |key| say(lang, key)),
            },
            Control::Secret {
                account,
                placeholder,
            } => {
                let saved = self.channels.has_secret(account);
                Input::Secret {
                    placeholder: say(lang, if saved { "ownSecretSaved" } else { placeholder }),
                    remove: saved.then(|| say(lang, "ownRemove")),
                }
            }
            Control::Button { label, .. } => Input::Button(say(lang, label)),
            Control::Panel(panel) => self.panel(lang, *panel),
        }
    }

    fn panel(&self, lang: Lang, panel: Panel) -> Input {
        let state = match panel {
            Panel::Status(channel) => self.channels.state(channel),
            Panel::Pairing => {
                let info = self.channels.phone(|phone| phone.info());
                let code = info.and_then(|info| {
                    let svg = ::channels::phone::qr::svg(&info.pair_url, None, None, None)?;
                    Some(Input::Picture {
                        svg: svg.into_bytes(),
                        side: 160.0,
                        text: format!("{}\n\n{}", info.pair_code, info.pair_url),
                    })
                });
                match code {
                    Some(picture) => return picture,
                    None => self.channels.state("phone"),
                }
            }
            Panel::Devices => None,
        };
        Input::Note(match state.as_deref() {
            None | Some("off" | "disabled") => say(lang, "ownStatusOff"),
            Some("running") => say(lang, "ownStatusRunning"),
            Some("connecting") => say(lang, "ownStatusConnecting"),
            Some(code) => format!("{}: {code}", say(lang, "ownStatusProblem")),
        })
    }

    /// The paired phones, each with its button.
    fn device_rows(
        &self,
        lang: Lang,
        label: &'static str,
        targets: &mut Vec<Target>,
        rows: &mut Vec<PageRow>,
    ) {
        let devices = self.channels.phone(|phone| phone.devices());
        let devices = devices.unwrap_or_default();
        if devices.is_empty() {
            rows.push(PageRow {
                id: targets.len(),
                label: say(lang, label),
                description: String::new(),
                input: Input::Note(say(lang, "ownNoPhones")),
                enabled: true,
            });
            targets.push(Target::Nothing);
        }
        for device in devices {
            rows.push(PageRow {
                id: targets.len(),
                label: device.name,
                description: String::new(),
                input: Input::Button(say(lang, "ownRemove")),
                enabled: true,
            });
            targets.push(Target::Revoke(device.id));
        }
    }

    fn settings_event(&self, event: SettingsEvent) {
        match event {
            SettingsEvent::Tab(tab) => {
                self.settings_tab.set(tab);
                // It checks again each time it is opened.
                self.doctor.forget();
                self.refresh_settings();
            }
            SettingsEvent::Closed(Rect { x, y, w, h }) => {
                let bounds = json!({"x": x, "y": y, "width": w, "height": h});
                report(
                    self.settings
                        .borrow_mut()
                        .set("settingsWindowBounds", bounds),
                );
                // A shortcut that was listening held the others back.
                self.register_shortcuts();
                // Not now: the window is in the middle of closing.
                with_app(self.remote(), |app| {
                    let closed = (app.settings_window.borrow().as_ref())
                        .is_some_and(|window| !window.is_visible());
                    if closed {
                        app.settings_window.take();
                        app.settings_rows.take();
                    }
                });
            }
            SettingsEvent::Changed { row, change } => {
                // Gravity is the only row that opens.
                if let Change::Fold(open) = change {
                    self.gravity_open.set(open);
                    return self.refresh_settings();
                }
                enum Todo {
                    Control(&'static Control),
                    Revoke(String),
                    Theme(super::theme_tabs::ThemeRow),
                    Host(super::hosts::HostRow),
                    Doctor(super::doctor_tab::DoctorRow),
                    Quota(super::quota_rows::QuotaRow),
                    Pet(super::companions::PetRow),
                    Program(super::programs::ProgramRow),
                    Performance(super::performance::PerformanceRow),
                    ThrowAcross,
                    Patience,
                    Update,
                }
                let todo = match self.settings_rows.borrow().get(row) {
                    Some(Target::Control(control)) => Todo::Control(control),
                    Some(Target::Agent) => {
                        if let Change::Pick(at) = change {
                            self.settings_agent.set(Some(at));
                        }
                        return self.refresh_settings();
                    }
                    Some(target @ (Target::RecapPeriod | Target::RecapAgent)) => {
                        if let Change::Pick(at) = change {
                            match target {
                                Target::RecapPeriod => self.recap_period(at),
                                _ => self.recap_agent(at),
                            }
                        }
                        return self.refresh_settings();
                    }
                    Some(Target::Revoke(id)) => Todo::Revoke(id.clone()),
                    Some(Target::ThrowAcross) => Todo::ThrowAcross,
                    Some(Target::Patience) => Todo::Patience,
                    Some(Target::Theme(row)) => Todo::Theme(*row),
                    Some(Target::Pet(row)) => Todo::Pet(row.clone()),
                    Some(Target::Performance(row)) => Todo::Performance(*row),
                    Some(Target::Program(row)) => Todo::Program(row.clone()),
                    Some(Target::Quota(row)) => Todo::Quota(row.clone()),
                    Some(Target::Doctor(row)) => Todo::Doctor(row.clone()),
                    Some(Target::Host(row)) => Todo::Host(row.clone()),
                    Some(Target::Update) => Todo::Update,
                    _ => return,
                };
                match todo {
                    Todo::Control(control) => self.control_changed(control, change),
                    Todo::ThrowAcross => {
                        if let Change::Flag(on) = change {
                            self.explain_unsaved(self.set_throws_across(on));
                        }
                    }
                    Todo::Patience => self.patience_changed(change),
                    Todo::Theme(row) => self.theme_row_changed(row, change),
                    Todo::Pet(row) => self.pet_row_changed(row, change),
                    Todo::Performance(row) => self.performance_changed(row, change),
                    Todo::Program(row) => self.program_row_pressed(row),
                    Todo::Quota(row) => self.quota_row_changed(row, change),
                    Todo::Doctor(row) => self.doctor_row_pressed(row),
                    Todo::Host(row) => self.host_row_changed(row, change),
                    Todo::Update => self.update_pressed(),
                    Todo::Revoke(id) => {
                        let revoked = self.channels.phone(|phone| phone.revoke(&id));
                        self.explain_unsaved(revoked.unwrap_or(Ok(())));
                    }
                }
                self.refresh_settings();
            }
        }
    }

    pub(super) fn control_changed(&self, control: &'static Control, change: Change) {
        let shown = match (control, change) {
            (Control::Button { command, .. }, Change::Press) => return self.command(*command),
            (Control::Secret { account, .. }, Change::Text(secret)) => {
                return self.save_secret(account, &secret);
            }
            // The combinations held now would be taken before the field hears them.
            (Control::Shortcut { .. }, Change::Listening(true)) => {
                return self.release_shortcuts();
            }
            (Control::Shortcut { .. }, Change::Listening(false)) => {
                return self.register_shortcuts();
            }
            (_, Change::Flag(on)) => Shown::Flag(on),
            (_, Change::Pick(at)) => Shown::Pick(at),
            (_, Change::Amount(amount)) => Shown::Amount(amount),
            (_, Change::Keys(keys)) => Shown::Keys(keys),
            (_, Change::Text(text)) => Shown::Text(text),
            (_, Change::Press | Change::Listening(_) | Change::Fold(_)) => return,
        };
        for (key, value) in control.changes(&shown, &|key| self.setting(key)) {
            self.change_setting(key, value);
        }
    }

    /// Saves one setting and applies it. Some do both elsewhere, as their menu items do.
    pub(super) fn change_setting(&self, key: &'static str, mut value: Value) {
        match key {
            "size" => {
                let share = (value.as_str())
                    .and_then(|size| size.strip_prefix("P:"))
                    .and_then(|share| share.parse().ok());
                if let Some(share) = share {
                    self.change_size(|sizing, work| sizing.set_share(share, work));
                }
                return;
            }
            // macOS keeps the list, and may refuse.
            "openAtLogin" => {
                if let Err(why) = set_opens_at_login(value == true) {
                    let title = say(self.lang(), "rowOpenAtLogin");
                    return show_alert(self.mtm, &title, &why);
                }
            }
            "keepSizeAcrossDisplays" => {
                let keep = value == true;
                return self.change_size(|sizing, work| sizing.set_keep(keep, work));
            }
            "permissionAutomationMode" => {
                return self.choose_automation(match value.as_str() {
                    Some("auto-tools") => Mode::AutoTools,
                    Some("unattended") => Mode::Unattended,
                    _ => Mode::Off,
                });
            }
            "shortcuts" => {
                // What the original's cleaning would change is refused, not changed in silence.
                let read = Shortcuts::from_saved(&value);
                if saved_shortcuts(&read) != value {
                    let lang = self.lang();
                    let (title, why) = ("ownShortcutRefused", "ownShortcutRefusedDesc");
                    show_alert(self.mtm, &say(lang, title), &say(lang, why));
                    return;
                }
            }
            "manageClaudeHooksAutomatically" | "autoStartWithClaude" => {
                return self.change_hooks(key, value == true);
            }
            "claudeQuotaCollectionEnabled" => return self.change_claude_quota(value == true),
            "feishuApproval" => {
                let before = self.settings.borrow().get(key).clone();
                if before["approverId"] != value["approverId"] {
                    let text = |field: &str| value[field].as_str().unwrap_or_default().to_owned();
                    match recipient(&text("approverId"), &text("idType")) {
                        Recipient::Email(email) => return self.find_feishu_approver(value, email),
                        Recipient::Invalid(why) => return self.explain_lookup(why),
                        Recipient::Empty | Recipient::Manual { .. } => {}
                    }
                }
                // One found by email stays so while nothing else of it changes.
                let same = |field: &str| before[field] == value[field];
                let found = before["approverSource"] == "lookup"
                    && ["approverId", "idType", "platform"]
                        .iter()
                        .all(|it| same(it));
                value = self.channels.bind_feishu(&value, found);
            }
            _ => {}
        }
        // The pet either walks or plays: the original keeps only the one picked last.
        let other = match key {
            "freeRoam" => "idleActivities",
            "idleActivities" => "freeRoam",
            _ => "",
        };
        if value == true && !other.is_empty() && self.settings.borrow().flag(other) {
            self.change_setting(other, false.into());
        }
        self.save_setting(key, value);
    }

    pub(super) fn save_setting(&self, key: &'static str, value: Value) {
        let saved = self.settings.borrow_mut().set(key, value);
        if self.explain_unsaved(saved) {
            self.apply_setting(key);
        }
    }

    /// Claude Code's status line first, as the limits only come from there. The owner is asked
    /// when there is another one.
    fn change_claude_quota(&self, on: bool) {
        if !on {
            let removed = claude::uninstall_status_line(&self.places.claude, &self.places.home);
            return self.save_claude_quota(false, removed);
        }
        match claude::status_line(&self.places.claude) {
            Ok(StatusLine::Other) => self.ask_first(
                "claudeStatuslineCoexistTitle",
                "claudeStatuslineCoexistDetail",
                "ownKeepBoth",
                App::connect_claude_quota,
            ),
            Ok(_) => self.connect_claude_quota(),
            Err(error) => self.save_claude_quota(true, Err(error)),
        }
    }

    fn connect_claude_quota(&self) {
        let (places, remote) = (self.places.clone(), self.remote());
        std::thread::spawn(move || {
            let done = places.install_status_line();
            with_app(remote, move |app| app.save_claude_quota(true, done));
        });
    }

    fn save_claude_quota(&self, on: bool, done: io::Result<()>) {
        if let Err(error) = done {
            let title = say(self.lang(), "rowClaudeQuotaCollection");
            show_alert(self.mtm, &title, &error.to_string());
        } else {
            let key = "claudeQuotaCollectionEnabled";
            let saved = self.settings.borrow_mut().set(key, on.into());
            if self.explain_unsaved(saved) {
                self.apply_setting(key);
                self.update_hud();
            }
        }
        self.refresh_settings();
    }

    /// The hooks first, off the main thread, and the setting only once they are as it says.
    fn change_hooks(&self, key: &'static str, on: bool) {
        let starting = key == "autoStartWithClaude";
        let starts = if starting {
            on
        } else {
            self.settings.borrow().flag("autoStartWithClaude")
        };
        let save = move |app: &App| {
            let saved = app.settings.borrow_mut().set(key, on.into());
            app.explain_unsaved(saved);
            app.repairs.set(0);
            app.patrol_hooks();
            app.refresh_settings();
        };
        if !starting && !on {
            return save(self);
        }
        self.repair_hooks_as(starts, move |app, repaired| match repaired {
            // There is nothing to open the app until they are installed.
            Ok(false) if starting && on => {
                let lang = app.lang();
                let (title, why) = ("ownHooksFirst", "ownHooksFirstDesc");
                show_alert(app.mtm, &say(lang, title), &say(lang, why));
                app.refresh_settings();
            }
            Ok(_) => save(app),
            Err(error) => {
                app.hooks_failed("changed", &error);
                app.refresh_settings();
            }
        });
    }

    /// Returns whether it was saved.
    pub(super) fn explain_unsaved(&self, saved: io::Result<()>) -> bool {
        if let Err(error) = &saved {
            let title = say(self.lang(), "ownNotSaved");
            show_alert(self.mtm, &title, &error.to_string());
        }
        saved.is_ok()
    }

    /// What a saved setting changes in the app that is running. The rest is read when used.
    fn apply_setting(&self, key: &str) {
        let flag = self.settings.borrow().get(key) == true;
        match effect_of(key) {
            Effect::Language => self.language_changed(),
            Effect::MenuBarIcon => report(self.apply_status_item()),
            Effect::Dock => show_in_dock(self.mtm, flag),
            Effect::TextSize => {
                set_text_scale(self.settings.borrow().text_scale());
                self.permissions.borrow_mut().forget_sizes();
                self.update_hud();
                self.place_bubbles();
                self.show_dashboard();
            }
            // A walk that goes both ways ends, for the next to follow the rule.
            Effect::WalkRule if flag => {
                self.end_walk(Hold::Blocked, self.now());
                self.refresh(None, self.now());
            }
            Effect::KeepAwake => self.keep_awake_if_working(),
            Effect::Roam => self.set_roams(flag),
            Effect::Activities => self.set_activities(),
            Effect::Edges => {
                self.pet.set_pins(flag);
                self.pin_companions(flag);
                // The floor is another one.
                self.start_fall(None);
                self.update_hud();
                self.place_bubbles();
            }
            Effect::Power => {
                self.watch_power();
                self.companions_due();
            }
            Effect::Gravity => self.set_gravity(flag),
            Effect::MiniMode if flag => self.leave_mini(),
            Effect::OnTop => {
                let (on_top, hides) = {
                    let settings = self.settings.borrow();
                    (settings.on_top(), settings.hides_in_fullscreen())
                };
                self.apply_on_top(on_top, hides);
            }
            Effect::Eyes if !flag => self.pet.look_ahead(),
            Effect::HideBubbles => {
                self.hide_bubbles(flag);
                self.show_kiro_again();
            }
            Effect::AskWithBubbles => {
                if !flag {
                    self.leave_requests();
                    self.update_hud();
                }
                self.place_bubbles();
                self.show_kiro_again();
            }
            Effect::CloseBubbles => self.close_overdue_bubbles(),
            Effect::Notices => {
                self.tell_nothing();
                self.show_kiro_again();
            }
            Effect::StartWithCodex => self.let_codex_start_us(),
            Effect::BubblePlace => {
                self.place_bubbles();
            }
            Effect::Hud => {
                self.update_hud();
                self.place_bubbles();
            }
            Effect::TemporaryChats => {
                self.apply_temporary_chats();
                self.update_hud();
                self.place_bubbles();
            }
            Effect::Programs => self.programs_changed(),
            Effect::Limits => {
                let limits = self.settings.borrow().limits();
                self.update(|machine, now| machine.set_limits(limits, now));
            }
            Effect::Shortcuts => {
                self.shortcuts.replace(self.settings.borrow().shortcuts());
                self.register_shortcuts();
            }
            Effect::Agents => self.agents_changed(),
            Effect::Accounts => self.accounts_changed(),
            Effect::Extras => {
                crate::extras::set_choices(self.settings.borrow().extras_choices());
            }
            Effect::Channels => self.configure_channels(),
            Effect::MiniMode | Effect::Eyes | Effect::WalkRule | Effect::None => {}
        }
    }

    pub(super) fn configure_channels(&self) {
        let values = self.settings.borrow().values(&channels::KEYS);
        self.channels.configure(values, self.portuguese());
    }

    fn language_changed(&self) {
        self.guide_language_changed();
        let lang = self.lang();
        if let Some(window) = &*self.settings_window.borrow() {
            window.set_tabs(&say(lang, "settingsWindowTitle"), &tab_titles(lang));
        }
        edit_menu(self.mtm, self.portuguese());
        crate::extras::set_choices(self.settings.borrow().extras_choices());
        self.configure_channels();
        self.show_dashboard();
        self.update_hud();
        self.place_bubbles();
    }

    /// Agents no longer followed leave the pet, and their requests go back to the terminal.
    fn agents_changed(&self) {
        let agents = self.settings.borrow().get("agents").clone();
        tools::set_agents(agents);
        for agent in agents::registry::all() {
            if !tools::is_followed(&agent.id) {
                self.update(|machine, now| machine.forget_agent(&agent.id, now));
            }
            if !tools::asks_here(&agent.id) {
                self.reviews.borrow_mut().retain(|_, (asked, _)| {
                    asked.request.agent.as_deref().unwrap_or("claude-code") != agent.id
                });
                let left = self.permissions.borrow_mut().leave_agent(&agent.id);
                for id in left {
                    self.channels.finish(id, false);
                }
            }
        }
        self.accounts_changed();
        self.update_hud();
        self.place_bubbles();
        self.show_kiro_again();
        self.let_codex_start_us();
    }

    /// The icon in the menu bar, there or not as the setting says.
    pub(super) fn apply_status_item(&self) -> io::Result<()> {
        // As the original: on Windows the icon is always there.
        if !cfg!(windows) && !self.settings.borrow().flag("showTray") {
            self.status_item.take();
            return Ok(());
        }
        if self.status_item.borrow().is_none() {
            let icon = include_bytes!("../../../../assets/menu-bar.svg");
            let item = StatusItem::new(self.mtm, icon, "Clawd Native", self.items(), self.choose())
                .ok_or_else(|| io::Error::other("unreadable menu bar icon"))?;
            self.status_item.replace(Some(item));
        }
        Ok(())
    }

    fn save_secret(&self, account: &str, secret: &str) {
        let feishu = self.settings.borrow().get("feishuApproval").clone();
        if !self.channels.save_secret(account, secret, &feishu) {
            let title = say(self.lang(), "ownNotSaved");
            show_alert(self.mtm, &title, ::channels::secrets::STORE);
            return;
        }
        if account.starts_with("feishu") {
            // The approver belongs to the app whose credentials these are.
            self.change_setting("feishuApproval", feishu);
        }
        self.configure_channels();
    }

    fn command(&self, command: Command) {
        match command {
            Command::ReplayGuide => self.open_guide(),
            Command::DisconnectAll => {
                self.ask_first(
                    "ownDisconnectAll",
                    "ownDisconnectAllWhy",
                    "ownDisconnect",
                    |app| {
                        app.disconnect_all();
                    },
                );
            }
            Command::ImportOriginal => self.import_original(),
            Command::OpenDashboard => self.open_dashboard(),
            Command::ResetSessionCleanup => {
                for key in [
                    "sessionStaleMs",
                    "workingStaleMs",
                    "codexWorkingStaleMs",
                    "detachedIdleStaleMs",
                ] {
                    self.change_setting(key, settings::defaults()[key].clone());
                }
            }
            Command::ChooseRoamArea => self.choose_area(),
            Command::ResetRoamArea => {
                self.explain_unsaved(self.area_file.remove());
                self.read_area();
            }
            Command::Connect(agent) => self.connect_tool(agent.into()),
            Command::Disconnect(agent) => self.disconnect_tool(agent.into()),
            Command::TestTelegram => self.channels.test(Channel::Telegram),
            Command::TestFeishu => self.channels.test(Channel::Feishu),
            Command::TestSlack => self.channels.test(Channel::Slack),
            Command::RefreshPairingCode => {
                let done = self.channels.phone(|phone| phone.refresh_pairing());
                self.explain_unsaved(done.unwrap_or(Ok(())));
            }
            Command::ResetPhoneAccess => {
                self.ask_first("mobileReset", "mobileResetConfirm", "ownRemove", |app| {
                    let done = app.channels.phone(|phone| phone.reset());
                    app.explain_unsaved(done.unwrap_or(Ok(())));
                })
            }
            Command::ClearRecap => {
                self.ask_first("recapClearLabel", "recapClearDesc", "ownRemove", |app| {
                    app.explain_unsaved(crate::extras::clear_recap());
                })
            }
            Command::TestNotification => {
                let words = say(self.lang(), "notificationTest");
                std::thread::spawn(move || {
                    platform::native::show_notification("Clawd Native", &words);
                });
            }
        }
    }

    /// Before the app is thrown away: no other program keeps anything of it.
    fn disconnect_all(&self) {
        // Or the next start would put them back.
        self.change_setting("manageClaudeHooksAutomatically", false.into());
        let mut problems = Vec::new();
        if self.settings.borrow().flag("claudeQuotaCollectionEnabled") {
            self.change_claude_quota(false);
        }
        if opens_at_login()
            && let Err(error) = set_opens_at_login(false)
        {
            problems.push(error);
        }
        let (places, remote) = (self.places.clone(), self.remote());
        // Some tools remove their plugins themselves, which can take minutes.
        std::thread::spawn(move || {
            problems.extend(tools::disconnect_all(&places, |_| ()));
            with_app(remote, move |app| app.all_disconnected(&problems));
        });
    }

    fn all_disconnected(&self, problems: &[String]) {
        self.refresh_settings();
        let lang = self.lang();
        let done = if problems.is_empty() {
            say(lang, "ownDisconnectAllDone")
        } else {
            problems.join("\n")
        };
        show_alert(self.mtm, &say(lang, "ownDisconnectAll"), &done);
    }

    /// For what cannot be undone.
    pub(super) fn ask_first(
        &self,
        title: &'static str,
        why: &'static str,
        yes: &'static str,
        go: impl FnOnce(&App) + 'static,
    ) {
        let lang = self.lang();
        let question = Confirm {
            title: say(lang, title),
            text: say(lang, why),
            checkbox: String::new(),
            confirm: say(lang, yes),
            cancel: say(lang, "ownCancel"),
        };
        let weak = self.this.clone();
        confirm(self.mtm, question, move |confirmed, _| {
            if let Some(app) = weak.upgrade().filter(|_| confirmed) {
                go(&app);
                app.refresh_settings();
            }
        });
    }
}

/// What a setting changes at once in the running app.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Effect {
    Language,
    MenuBarIcon,
    Dock,
    TextSize,
    WalkRule,
    KeepAwake,
    Roam,
    Activities,
    Edges,
    Power,
    Gravity,
    MiniMode,
    OnTop,
    Eyes,
    HideBubbles,
    AskWithBubbles,
    CloseBubbles,
    /// What is only told, such as Kiro's reminders.
    Notices,
    StartWithCodex,
    BubblePlace,
    Hud,
    /// Codex's temporary chats: the HUD and the pet.
    TemporaryChats,
    /// The registered programs.
    Programs,
    Limits,
    Shortcuts,
    Agents,
    Accounts,
    Extras,
    Channels,
    /// It is read when it is needed.
    None,
}

fn effect_of(key: &str) -> Effect {
    match key {
        "lang" => Effect::Language,
        "showTray" => Effect::MenuBarIcon,
        "showDock" => Effect::Dock,
        "textScale" => Effect::TextSize,
        "roamConstrainAxis" => Effect::WalkRule,
        "keepAwakeWhileWorking" => Effect::KeepAwake,
        "freeRoam" => Effect::Roam,
        "idleActivities" | "idleActivityFrequency" => Effect::Activities,
        "allowEdgePinning" => Effect::Edges,
        "lowPowerIdleMode" | "deepSleepAnimationOnAc" => Effect::Power,
        "gravity" => Effect::Gravity,
        "disableMiniMode" => Effect::MiniMode,
        "petAlwaysOnTop" | "fullscreenAutoHide" => Effect::OnTop,
        "eyeTrackingEnabled" => Effect::Eyes,
        "hideBubbles" => Effect::HideBubbles,
        "permissionBubblesEnabled" => Effect::AskWithBubbles,
        "permissionBubbleAutoCloseSeconds" => Effect::CloseBubbles,
        "notificationBubbleAutoCloseSeconds" => Effect::Notices,
        "autoStartWithCodex" => Effect::StartWithCodex,
        "bubbleFollowPet" | "bubbleFollowPreference" | "bubbleFixedCorner" => Effect::BubblePlace,
        "sessionHudEnabled"
        | "sessionStatusBadgeEnabled"
        | "sessionHudShowStateLabels"
        | "sessionHudStateLabelStyle"
        | "sessionHudShowElapsed"
        | "sessionHudShowContextUsage"
        | "sessionHudShowQuota"
        | "quotaRingDisplayMode"
        | "quotaRingShownProviders"
        | "quotaMergeSources" => Effect::Hud,
        "sessionHudHideCompletedCodexEphemeral" | "sessionHudHideActiveCodexEphemeral" => {
            Effect::TemporaryChats
        }
        "sessionStaleMs"
        | "workingStaleMs"
        | "codexWorkingStaleMs"
        | "detachedIdleStaleMs"
        | "sessionHudCleanupDetached" => Effect::Limits,
        "customApplications" => Effect::Programs,
        "shortcuts" => Effect::Shortcuts,
        "agents" => Effect::Agents,
        "kimiQuotaCollectionEnabled" | "deepseekBalanceCollectionEnabled" => Effect::Accounts,
        "recapEnabled"
        | "claudeQuotaCollectionEnabled"
        | "quotaAlertsEnabled"
        | "quotaAlertThresholds"
        | "quotaRecoveryAlertsEnabled" => Effect::Extras,
        key if channels::KEYS.contains(&key) => Effect::Channels,
        _ => Effect::None,
    }
}

/// In the order of their cards.
fn other_agents() -> impl Iterator<Item = &'static agents::registry::Agent> {
    (agents::registry::all().iter()).filter(|agent| agent.id != "claude-code")
}

fn tab_titles(lang: Lang) -> Vec<String> {
    ui::tabs().iter().map(|tab| say(lang, tab.title)).collect()
}

/// As the original saves them: each combination, or null.
fn saved_shortcuts(shortcuts: &Shortcuts) -> Value {
    let all = Shortcut::ALL.map(|action| {
        let keys = shortcuts.get(action).map(|keys| keys.to_string());
        (
            action.id().to_owned(),
            keys.map_or(Value::Null, Value::from),
        )
    });
    Value::Object(Map::from_iter(all))
}

/// Languages go in a menu, as more of them may come; the rest shows as it fits.
fn choice(control: &Control, options: Vec<String>, picked: usize) -> Input {
    match control {
        Control::Choice { key: "lang", .. } => Input::Menu { options, picked },
        _ => Input::Choice { options, picked },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_is_picked_from_a_menu() {
        let options = || vec!["One".to_string(), "Two".to_string()];
        let control = |key| Control::Choice {
            key,
            options: Vec::new(),
        };
        assert_eq!(
            choice(&control("lang"), options(), 1),
            Input::Menu {
                options: options(),
                picked: 1,
            }
        );
        assert!(matches!(
            choice(&control("another"), options(), 0),
            Input::Choice { picked: 0, .. }
        ));
    }

    #[test]
    fn combinations_read_as_each_system_writes_them() {
        for (saved, on_mac, on_windows) in [
            ("CommandOrControl+Shift+Y", "⇧⌘Y", "Ctrl+Shift+Y"),
            (
                "CommandOrControl+Control+Shift+Alt+Up",
                "⌃⌥⇧⌘↑",
                "Ctrl+Alt+Shift+↑",
            ),
            ("Alt+F5", "⌥F5", "Alt+F5"),
        ] {
            assert_eq!(written(saved, false), on_mac);
            assert_eq!(written(saved, true), on_windows);
        }
    }

    #[test]
    fn a_combination_two_actions_want_is_refused() {
        let mut saved = saved_shortcuts(&Shortcuts::default());
        assert_eq!(saved_shortcuts(&Shortcuts::from_saved(&saved)), saved);
        saved["quickSelectSession"] = saved["permissionAllow"].clone();
        assert_ne!(saved_shortcuts(&Shortcuts::from_saved(&saved)), saved);
        saved["quickSelectSession"] = "Alt+K".into();
        assert_eq!(saved_shortcuts(&Shortcuts::from_saved(&saved)), saved);
    }

    #[test]
    fn every_control_that_waits_is_one_the_plan_names() {
        let rows = (ui::tabs().iter()).flat_map(|tab| tab.sections.iter().flat_map(|s| &s.rows));
        let mut waits: Vec<_> = rows
            .filter(|row| !works(&row.control))
            .filter(|row| !matches!(row.control, Control::AgentSwitch { .. }))
            .map(|row| row.label)
            .collect();
        waits.sort_unstable();
        assert_eq!(waits, ["rowOpenAtLogin",]);
    }

    /// Every setting that the original applies at once (`tools/record-setting-effects.cjs`)
    /// is applied at once here, if its row works.
    #[test]
    fn what_the_original_applies_at_once_is_applied_at_once() {
        let recorded: Value = serde_json::from_str(include_str!("setting_effects.json")).unwrap();
        let rows = ui::tabs().iter().flat_map(|tab| &tab.sections);
        let mut read_later = Vec::new();
        for row in rows.flat_map(|section| &section.rows) {
            let (Control::Switch { key, .. }
            | Control::Choice { key, .. }
            | Control::Slider { key, .. }
            | Control::Number { key, .. }) = &row.control
            else {
                continue;
            };
            let Some(seen) = recorded[*key].as_array() else {
                continue;
            };
            // The menus here are made each time they open.
            let acts = (seen.iter().flat_map(|call| call[1].as_array().unwrap()))
                .any(|call| call != "rebuildAllMenus");
            if acts && works(&row.control) && effect_of(key) == Effect::None {
                read_later.push(*key);
            }
        }
        read_later.sort_unstable();
        // *Auto-approve* and the size are applied before this, as they are not only saved.
        assert_eq!(read_later, ["permissionAutomationMode"]);
    }

    #[test]
    fn the_tools_are_in_the_order_of_their_cards() {
        let tab = ui::tabs().iter().find(|tab| tab.id == "agents").unwrap();
        let cards = tab.sections[1..].iter().map(|card| card.title.unwrap());
        assert!(cards.eq(other_agents().map(|agent| agent.name.as_str())));
    }
}
