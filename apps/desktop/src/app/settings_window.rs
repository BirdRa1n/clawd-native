//! The App's side of the Settings window: the tabs of the `ui` crate drawn by `platform`, and
//! each change saved and applied to the pet that is running, as the original's
//! `settings-effect-router.js`. What cannot be saved is explained and goes back.

use super::{
    App, Mode, Shortcut, Shortcuts, StatusItem, confirm, prefers_portuguese, report, show_alert,
    with_app,
};
use crate::remote as channels;
use crate::tools;
use ::channels::hub::Channel;
use platform::Rect;
use platform::macos::{
    Change, Confirm, Input, Page, PageRow, PageSection, SettingsEvent, SettingsWindow, edit_menu,
};
use serde_json::{Map, Value, json};
use std::io;
use ui::{Command, Control, Field, Lang, Panel, Shown, text};

/// What a row of the open page stands for.
pub(super) enum Target {
    Control(&'static Control),
    /// Forgets this paired phone.
    Revoke(String),
    Nothing,
}

/// Whether this version acts on the control. The others are shown greyed out, with a note,
/// until their task or stage comes.
fn works(control: &Control) -> bool {
    match control {
        Control::Switch { key, .. } => !matches!(
            *key,
            // The app bundle (stage 12).
            "openAtLogin" | "showDock"
            // Hooks kept in order by themselves, and starting with Claude Code (task 4).
            | "manageClaudeHooksAutomatically" | "autoStartWithClaude"
            // The quota ring beside the pet is not drawn yet (stage 10's gaps).
            | "sessionHudShowQuota" | "quotaMergeSources"
        ),
        Control::Choice { key, .. } => {
            // Walking along one axis (task 4), and the ring again.
            !matches!(*key, "roamConstrainAxis" | "quotaRingDisplayMode")
        }
        // The dashboard (task 6).
        Control::Shortcut { action } => *action != "quickSelectSession",
        Control::AgentSwitch { flag, .. } => matches!(*flag, "enabled" | "permissionsEnabled"),
        // The dashboard (task 6) and the guide (task 7).
        Control::Button { command, .. } => {
            !matches!(command, Command::OpenDashboard | Command::ReplayGuide)
        }
        _ => true,
    }
}

/// `⌃⌥⇧⌘Y`, as macOS writes it.
fn readable(accelerator: &str) -> String {
    let mut signs = [false; 4];
    let mut key = "";
    for part in accelerator.split('+') {
        match part {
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
        "Enter" => "↩",
        "Escape" => "⎋",
        "Tab" => "⇥",
        "Backspace" => "⌫",
        "Delete" => "⌦",
        other => other,
    };
    let signs = signs.iter().zip(["⌃", "⌥", "⇧", "⌘"]);
    let signs: String = signs.filter(|(on, _)| **on).map(|(_, sign)| sign).collect();
    signs + key
}

/// The original's words, or the key when there are none.
fn say(lang: Lang, key: &'static str) -> String {
    text(lang, key).unwrap_or(key).to_owned()
}

impl App {
    /// The language of everything the app says.
    pub(super) fn portuguese(&self) -> bool {
        self.settings.borrow().portuguese(prefers_portuguese())
    }

    fn lang(&self) -> Lang {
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
            self.settings_window.replace(Some(window));
        }
        edit_menu(self.mtm, self.portuguese());
        self.show_settings();
        if let Some(window) = &*self.settings_window.borrow() {
            window.open();
        }
    }

    /// For measuring what is left once the window is gone.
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
    }

    fn show_settings(&self) {
        let window = self.settings_window.borrow();
        let Some(window) = &*window else { return };
        let tab = self.settings_tab.get().min(ui::tabs().len() - 1);
        let page = self.page(&ui::tabs()[tab]);
        let scale = self.settings.borrow().get("textScale").as_f64();
        window.show_page(tab, &page, scale.unwrap_or(1.0));
    }

    /// A setting as the window shows it: some are more than what the file says.
    fn setting(&self, key: &str) -> Value {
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
            "lang" if self.portuguese() => "pt-BR".into(),
            "lang" => "en".into(),
            "shortcuts" => saved_shortcuts(&self.shortcuts.borrow()),
            key => self.settings.borrow().get(key).clone(),
        }
    }

    fn page(&self, tab: &'static ui::Tab) -> Page {
        let lang = self.lang();
        let get = |key: &str| self.setting(key);
        let mut targets = Vec::new();
        let mut sections = Vec::new();
        for section in &tab.sections {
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
            }
            if !rows.is_empty() {
                sections.push(PageSection {
                    title: section.title.map_or(String::new(), |key| say(lang, key)),
                    rows,
                });
            }
        }
        if tab.id == "about" {
            let line = |id, key, words: &str| PageRow {
                id,
                label: say(lang, key),
                description: String::new(),
                input: Input::Note(words.into()),
                enabled: true,
            };
            sections.push(PageSection {
                title: String::new(),
                rows: vec![
                    line(0, "ownVersion", env!("CARGO_PKG_VERSION")),
                    line(
                        1,
                        "ownBasedOn",
                        "Clawd on Desk (rullerzhou-afk/clawd-on-desk)",
                    ),
                ],
            });
            targets.extend([Target::Nothing, Target::Nothing]);
        }
        self.settings_rows.replace(targets);
        Page {
            title: say(lang, tab.title),
            subtitle: tab.subtitle.map_or(String::new(), |key| say(lang, key)),
            sections,
        }
    }

    fn input(&self, lang: Lang, control: &Control) -> Input {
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
            } => Input::Choice {
                options: words(options),
                picked,
            },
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
                enum Todo {
                    Control(&'static Control),
                    Revoke(String),
                }
                let todo = match self.settings_rows.borrow().get(row) {
                    Some(Target::Control(control)) => Todo::Control(control),
                    Some(Target::Revoke(id)) => Todo::Revoke(id.clone()),
                    _ => return,
                };
                match todo {
                    Todo::Control(control) => self.control_changed(control, change),
                    Todo::Revoke(id) => {
                        let revoked = self.channels.phone(|phone| phone.revoke(&id));
                        self.explain_unsaved(revoked.unwrap_or(Ok(())));
                    }
                }
                self.refresh_settings();
            }
        }
    }

    fn control_changed(&self, control: &'static Control, change: Change) {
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
            (_, Change::Press | Change::Listening(_)) => return,
        };
        for (key, value) in control.changes(&shown, &|key| self.setting(key)) {
            self.change_setting(key, value);
        }
    }

    /// Saves one setting and applies it. Some do both elsewhere, as their menu items do.
    fn change_setting(&self, key: &'static str, mut value: Value) {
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
            "feishuApproval" => value = self.channels.bind_feishu(&value),
            _ => {}
        }
        let saved = self.settings.borrow_mut().set(key, value);
        if self.explain_unsaved(saved) {
            self.apply_setting(key);
        }
    }

    /// Returns whether it was saved.
    fn explain_unsaved(&self, saved: io::Result<()>) -> bool {
        if let Err(error) = &saved {
            let title = say(self.lang(), "ownNotSaved");
            show_alert(self.mtm, &title, &error.to_string());
        }
        saved.is_ok()
    }

    /// What a saved setting changes in the app that is running. The rest is read when used.
    fn apply_setting(&self, key: &str) {
        let flag = self.settings.borrow().get(key) == true;
        match key {
            "lang" => self.language_changed(),
            "showTray" => report(self.apply_status_item()),
            "keepAwakeWhileWorking" => self.keep_awake_if_working(),
            "freeRoam" => self.set_roams(flag),
            "gravity" => self.set_gravity(flag),
            "disableMiniMode" if flag => self.leave_mini(),
            "petAlwaysOnTop" | "fullscreenAutoHide" => {
                let (on_top, hides) = {
                    let settings = self.settings.borrow();
                    (settings.on_top(), settings.hides_in_fullscreen())
                };
                self.apply_on_top(on_top, hides);
            }
            "eyeTrackingEnabled" if !flag => self.pet.look_ahead(),
            "hideBubbles" => self.hide_bubbles(flag),
            "permissionBubblesEnabled" => {
                if !flag {
                    self.permissions.borrow_mut().leave_all();
                    self.update_hud();
                }
                self.place_bubbles();
            }
            "permissionBubbleAutoCloseSeconds" => self.close_overdue_bubbles(),
            "bubbleFollowPet" | "bubbleFollowPreference" | "bubbleFixedCorner" => {
                self.place_bubbles();
            }
            "sessionHudEnabled"
            | "sessionStatusBadgeEnabled"
            | "sessionHudShowStateLabels"
            | "sessionHudStateLabelStyle"
            | "sessionHudShowElapsed"
            | "sessionHudShowContextUsage" => {
                self.update_hud();
                self.place_bubbles();
            }
            "sessionStaleMs" | "workingStaleMs" | "detachedIdleStaleMs" => {
                let limits = self.settings.borrow().limits();
                self.update(|machine, now| machine.set_limits(limits, now));
            }
            "shortcuts" => {
                self.shortcuts.replace(self.settings.borrow().shortcuts());
                self.register_shortcuts();
            }
            "agents" => self.agents_changed(),
            "recapEnabled"
            | "claudeQuotaCollectionEnabled"
            | "quotaAlertsEnabled"
            | "quotaAlertThresholds"
            | "quotaRecoveryAlertsEnabled" => {
                crate::extras::set_choices(self.settings.borrow().extras_choices());
            }
            key if channels::KEYS.contains(&key) => self.configure_channels(),
            _ => {}
        }
    }

    pub(super) fn configure_channels(&self) {
        let values = self.settings.borrow().values(&channels::KEYS);
        self.channels.configure(values, self.portuguese());
    }

    fn language_changed(&self) {
        let lang = self.lang();
        if let Some(window) = &*self.settings_window.borrow() {
            window.set_tabs(&say(lang, "settingsWindowTitle"), &tab_titles(lang));
        }
        edit_menu(self.mtm, self.portuguese());
        crate::extras::set_choices(self.settings.borrow().extras_choices());
        self.configure_channels();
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
                let left = self.permissions.borrow_mut().leave_agent(&agent.id);
                for id in left {
                    self.channels.finish(id, false);
                }
            }
        }
        self.update_hud();
        self.place_bubbles();
    }

    /// The icon in the menu bar, there or not as the setting says.
    pub(super) fn apply_status_item(&self) -> io::Result<()> {
        if !self.settings.borrow().flag("showTray") {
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
            show_alert(self.mtm, &title, "Keychain");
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
            Command::ReplayGuide | Command::OpenDashboard => {}
            Command::ResetSessionCleanup => {
                for key in ["sessionStaleMs", "workingStaleMs", "detachedIdleStaleMs"] {
                    self.change_setting(key, settings::defaults()[key].clone());
                }
            }
            Command::ChooseRoamArea => self.choose_area(),
            Command::ResetRoamArea => {
                self.explain_unsaved(self.area_file.remove());
                self.read_area();
            }
            Command::Connect(agent) => self.connect_tool(agent.into()),
            Command::Disconnect(agent) => self.disconnect_tool(agent),
            Command::TestTelegram => self.channels.test(Channel::Telegram),
            Command::TestFeishu => self.channels.test(Channel::Feishu),
            Command::TestSlack => self.channels.test(Channel::Slack),
            Command::RefreshPairingCode => {
                let done = self.channels.phone(|phone| phone.refresh_pairing());
                self.explain_unsaved(done.unwrap_or(Ok(())));
            }
            Command::ResetPhoneAccess => {
                self.ask_first("mobileReset", "mobileResetConfirm", |app| {
                    let done = app.channels.phone(|phone| phone.reset());
                    app.explain_unsaved(done.unwrap_or(Ok(())));
                })
            }
            Command::ClearRecap => self.ask_first("recapClearLabel", "recapClearDesc", |app| {
                app.explain_unsaved(crate::extras::clear_recap());
            }),
            Command::TestNotification => {
                let words = say(self.lang(), "notificationTest");
                std::thread::spawn(move || {
                    crate::extras::show_notification("Clawd Native", &words);
                });
            }
        }
    }

    /// For what cannot be undone.
    fn ask_first(&self, title: &'static str, why: &'static str, go: impl FnOnce(&App) + 'static) {
        let lang = self.lang();
        let question = Confirm {
            title: say(lang, title),
            text: say(lang, why),
            checkbox: String::new(),
            confirm: say(lang, "ownRemove"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations_read_as_macos_writes_them() {
        for (saved, shown) in [
            ("CommandOrControl+Shift+Y", "⇧⌘Y"),
            ("CommandOrControl+Control+Shift+Alt+Up", "⌃⌥⇧⌘↑"),
            ("Alt+F5", "⌥F5"),
        ] {
            assert_eq!(readable(saved), shown);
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
        assert_eq!(
            waits,
            [
                "rowManageClaudeHooks",
                "rowOpenAtLogin",
                "rowQuotaMergeSources",
                "rowQuotaRingDisplayMode",
                "rowQuotaRingEnabled",
                "rowRoamMovementStyle",
                "rowSessionDashboard",
                "rowShowInDock",
                "rowStartWithClaude",
                "settingsTutorialReplayLink",
                "shortcutLabelQuickSelectSession",
            ]
        );
    }
}
