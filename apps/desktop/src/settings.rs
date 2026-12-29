//! `~/.clawd-native/settings.json`, through the `settings` crate: the original's keys and
//! rules, read and written in one place.

use clawd_core::{Edge, MiniSaved, Patience};
use serde_json::{Value, json};
use settings::{Refused, Store};
use std::io;
use std::path::PathBuf;

/// The user's choices. What this version does not know stays in the file.
pub struct Settings {
    store: Store,
}

fn automation_warning_key(mode: clawd_core::automation::Mode) -> Option<&'static str> {
    use clawd_core::automation::Mode;
    match mode {
        Mode::Off => None,
        Mode::AutoTools => Some("permissionAutomationAutoToolsWarningDismissed"),
        Mode::Unattended => Some("permissionAutomationUnattendedWarningDismissed"),
    }
}

fn io_error(refused: Refused) -> io::Error {
    match refused {
        Refused::Write(reason) => io::Error::other(reason),
        Refused::Locked => io::Error::other(
            "the settings file is from a newer version or cannot be read; it is left as it is",
        ),
        other => io::Error::other(format!("{other:?}")),
    }
}

impl Settings {
    pub fn load(path: PathBuf) -> Self {
        Self {
            store: Store::load(path),
        }
    }

    /// Changes one of the original's keys.
    pub fn set(&mut self, key: &str, value: Value) -> io::Result<()> {
        self.store.set(key, value).map_err(io_error)
    }

    pub fn get(&self, key: &str) -> &Value {
        self.store.get(key)
    }

    /// Whether the app keeps the Claude Code hooks in order by itself. The original does unless
    /// told not to; here the owner has to turn it on, as nothing else writes to their files.
    pub fn manages_hooks(&self) -> bool {
        let key = "manageClaudeHooksAutomatically";
        self.store.is_saved(key) && self.flag(key)
    }

    pub fn text_scale(&self) -> f64 {
        self.store.number("textScale")
    }

    /// Whether to speak Portuguese: as chosen, or as the system does.
    pub fn portuguese(&self, system: bool) -> bool {
        if self.store.is_saved("lang") {
            ui::Lang::from_setting(self.store.text("lang"), system) == ui::Lang::Portuguese
        } else {
            system
        }
    }

    pub fn volume(&self) -> f64 {
        self.store.number("soundVolume")
    }

    /// How long quiet sessions are kept; 0 keeps the idle ones.
    pub fn limits(&self) -> clawd_core::Limits {
        let ms = |key: &str| self.store.number(key).max(0.0) as u64;
        clawd_core::Limits {
            idle: Some(ms("sessionStaleMs")).filter(|ms| *ms > 0),
            busy: ms("workingStaleMs"),
            codex: Some(ms("codexWorkingStaleMs")).filter(|ms| *ms > 0),
            detached: (self.flag("sessionHudCleanupDetached")).then(|| ms("detachedIdleStaleMs")),
        }
    }

    /// How long a notice stays, such as Kimi's permissions; `None` tells nothing.
    pub fn notice_limit(&self) -> Option<std::time::Duration> {
        let seconds = self.store.number("notificationBubbleAutoCloseSeconds");
        (seconds > 0.0).then(|| std::time::Duration::from_secs_f64(seconds))
    }

    /// Whether there are cards for what is only told, as in the original's bubble policy.
    pub fn tells(&self) -> bool {
        self.notice_limit().is_some()
    }

    /// How long a question of Claude Desktop waits before it is told again.
    pub fn ask_again_minutes(&self) -> u64 {
        let minutes = self.store.number("claudeTurnAskReminderMinutes");
        minutes.clamp(1.0, 120.0) as u64
    }

    /// How often the drawings of other states play while idle.
    pub fn activities(&self) -> Option<clawd_core::Pace> {
        let pace = self
            .get("idleActivityFrequency")
            .as_str()
            .unwrap_or_default();
        (self.flag("idleActivities")).then(|| clawd_core::Pace::from_name(pace))
    }

    /// After how long a tool bubble closes unanswered; `None` waits.
    pub fn bubble_limit(&self) -> Option<std::time::Duration> {
        let seconds = self.store.number("permissionBubbleAutoCloseSeconds");
        (seconds > 0.0).then(|| std::time::Duration::from_secs_f64(seconds))
    }

    /// These keys, as they are now.
    pub fn values(&self, keys: &[&str]) -> serde_json::Map<String, Value> {
        keys.iter()
            .map(|key| ((*key).to_owned(), self.store.get(key).clone()))
            .collect()
    }

    fn set_extra(&mut self, key: &str, value: Option<Value>) -> io::Result<()> {
        self.store.set_extra(key, value).map_err(io_error)
    }

    /// What moves, in this app's own `performance`; `None` until it was chosen.
    pub fn performance(&self) -> Option<&Value> {
        self.store.extra("performance")
    }

    pub fn set_performance(&mut self, value: Value) -> io::Result<()> {
        self.set_extra("performance", Some(value))
    }

    /// How much teasing Clawd Alive takes before it runs off with the cursor; `None` when it
    /// never does. The file says `false` for that, as when this was only a switch.
    pub fn patience(&self) -> Option<Patience> {
        match self.store.extra("tantrums") {
            Some(Value::Bool(false)) => None,
            Some(Value::String(name)) if name == "short" => Some(Patience::Short),
            Some(Value::String(name)) if name == "long" => Some(Patience::Long),
            _ => Some(Patience::Usual),
        }
    }

    pub fn set_patience(&mut self, patience: Option<Patience>) -> io::Result<()> {
        let value = match patience {
            None => Some(Value::Bool(false)),
            Some(Patience::Short) => Some("short".into()),
            Some(Patience::Usual) => None,
            Some(Patience::Long) => Some("long".into()),
        };
        self.set_extra("tantrums", value)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.store.flag(key)
    }

    /// ID of the chosen theme; `None` until one was chosen, which shows the built-in one.
    pub fn theme(&self) -> Option<&str> {
        (self.store.is_saved("theme")).then(|| self.store.text("theme"))
    }

    pub fn set_theme(&mut self, id: &str) -> io::Result<()> {
        self.set("theme", id.into())
    }

    pub fn is_muted(&self) -> bool {
        self.flag("soundMuted")
    }

    pub fn set_muted(&mut self, muted: bool) -> io::Result<()> {
        self.set("soundMuted", muted.into())
    }

    /// Where permission bubbles go, as the original's `bubbleFollowPet`,
    /// `bubbleFollowPreference` and `bubbleFixedCorner`: by default in the bottom-right corner
    /// of the main display.
    pub fn bubble_placement(&self) -> (bool, String, clawd_core::bubble_stack::Corner) {
        let corner = self.store.text("bubbleFixedCorner");
        (
            self.flag("bubbleFollowPet"),
            self.store.text("bubbleFollowPreference").to_owned(),
            clawd_core::bubble_stack::Corner::from_setting(corner),
        )
    }

    /// Permission automation as saved; *everything* comes back as tools only.
    pub fn automation(&self) -> clawd_core::automation::Mode {
        clawd_core::automation::Mode::from_saved(self.store.text("permissionAutomationMode"))
    }

    /// Saves the automation mode. *Everything* is read back as tools only, as the original.
    pub fn set_automation(&mut self, mode: clawd_core::automation::Mode) -> io::Result<()> {
        use clawd_core::automation::Mode;
        let name = match mode {
            Mode::Off => "off",
            Mode::AutoTools | Mode::Unattended => "auto-tools",
        };
        self.set("permissionAutomationMode", name.into())
    }

    /// The owner said not to warn again before turning on this mode. Each mode on its own, so
    /// accepting tools only never silences the stronger warning.
    pub fn automation_warning_dismissed(&self, mode: clawd_core::automation::Mode) -> bool {
        automation_warning_key(mode).is_some_and(|key| self.flag(key))
    }

    pub fn dismiss_automation_warning(
        &mut self,
        mode: clawd_core::automation::Mode,
    ) -> io::Result<()> {
        let Some(key) = automation_warning_key(mode) else {
            return Ok(());
        };
        self.set(key, true.into())
    }

    /// *Hide Bubbles*: no permission bubbles; questions and plans still show.
    pub fn bubbles_hidden(&self) -> bool {
        self.flag("hideBubbles")
    }

    pub fn set_bubbles_hidden(&mut self, hidden: bool) -> io::Result<()> {
        self.set("hideBubbles", hidden.into())
    }

    /// Permission bubbles show, as the original's bubble policy decides.
    pub fn permission_bubbles(&self) -> bool {
        !self.bubbles_hidden() && self.flag("permissionBubblesEnabled")
    }

    /// The global shortcuts, cleaned as the original cleans them.
    pub fn shortcuts(&self) -> clawd_core::shortcuts::Shortcuts {
        clawd_core::shortcuts::Shortcuts::from_saved(self.store.get("shortcuts"))
    }

    /// Keep the Mac awake while an agent works, off until chosen.
    pub fn keeps_awake(&self) -> bool {
        self.flag("keepAwakeWhileWorking")
    }

    /// The original's opt-in reminder about destructive commands.
    pub fn destructive_reminder(&self) -> bool {
        self.flag("destructiveActionReminder")
    }

    /// The owner's own check of what automation would allow, set in the file only.
    pub fn review_command(&self) -> Option<clawd_core::review::Command> {
        clawd_core::review::Command::from_settings(
            self.store.get("permissionReviewCommand"),
            self.store.get("permissionReviewTimeoutMs"),
        )
    }

    /// The session HUD, on until turned off, and whether it stays open.
    pub fn hud(&self) -> (bool, bool) {
        (
            self.flag("sessionHudEnabled"),
            self.flag("sessionHudPinned"),
        )
    }

    pub fn set_hud_pinned(&mut self, pinned: bool) -> io::Result<()> {
        self.set("sessionHudPinned", pinned.into())
    }

    /// The badge for what the owner has not seen, off until chosen, as in the original.
    pub fn attention_badge(&self) -> bool {
        self.flag("sessionStatusBadgeEnabled")
    }

    /// What the HUD says, by the original's names and defaults.
    /// Codex's temporary chats that the owner keeps out of the HUD.
    pub fn hidden_chats(&self) -> clawd_core::hud::Temporary {
        clawd_core::hud::Temporary {
            done: self.flag("sessionHudHideCompletedCodexEphemeral"),
            active: self.flag("sessionHudHideActiveCodexEphemeral"),
        }
    }

    /// The idle drawing chosen for this theme.
    pub fn resting(&self, theme: &str) -> Option<&str> {
        self.per_theme("idleVisual", theme)
    }

    pub fn set_resting(&mut self, theme: &str, file: Option<&str>) -> io::Result<()> {
        self.set_per_theme("idleVisual", theme, file)
    }

    pub fn hud_options(&self, portuguese: bool) -> clawd_core::hud::Options {
        let style = self.store.text("sessionHudStateLabelStyle");
        clawd_core::hud::Options {
            labels: self.flag("sessionHudShowStateLabels"),
            style: clawd_core::hud::LabelStyle::from_setting(style),
            elapsed: self.flag("sessionHudShowElapsed"),
            context: self.flag("sessionHudShowContextUsage"),
            portuguese,
        }
    }

    /// Free roam, off until chosen.
    pub fn roams(&self) -> bool {
        self.flag("freeRoam")
    }

    pub fn set_roams(&mut self, on: bool) -> io::Result<()> {
        self.set("freeRoam", on.into())
    }

    /// What Footprints, the quota store and its reminders follow (stage 10).
    #[cfg(any(windows, target_os = "macos"))]
    pub fn extras_choices(&self) -> crate::extras::Choices {
        crate::extras::Choices {
            recap: self.flag("recapEnabled"),
            claude_quota: self.flag("claudeQuotaCollectionEnabled"),
            alerts: extras::alerts::Config {
                enabled: self.flag("quotaAlertsEnabled"),
                thresholds: self.store.get("quotaAlertThresholds").clone(),
                recovery: self.flag("quotaRecoveryAlertsEnabled"),
                suppressed: false,
            },
            portuguese: self.portuguese(platform::native::prefers_portuguese()),
        }
    }

    /// The size: a share of the display, whether it is kept across displays, and the points
    /// kept. Until chosen, this app's own default (twice the original's, see stage 3).
    pub fn sizing(&self) -> (f64, bool, Option<f64>) {
        let size = self.store.text("size");
        let share = (size.strip_prefix("P:").and_then(|n| n.parse().ok()))
            .filter(|_| self.store.is_saved("size"))
            .unwrap_or(platform::DEFAULT_SHARE);
        let kept = self.store.extra("keptSize").and_then(Value::as_f64);
        (share, self.flag("keepSizeAcrossDisplays"), kept)
    }

    pub fn set_sizing(&mut self, sizing: &platform::Sizing) -> io::Result<()> {
        self.set("size", format!("P:{}", sizing.share()).into())?;
        self.set("keepSizeAcrossDisplays", sizing.keeps().into())?;
        self.set_extra("keptSize", sizing.kept().map(Value::from))
    }

    /// Gravity, off until chosen.
    pub fn gravity(&self) -> bool {
        self.flag("gravity")
    }

    pub fn set_gravity(&mut self, on: bool) -> io::Result<()> {
        self.set("gravity", on.into())
    }

    /// Whether a throw goes on into the next display, in this app's own `gravityAcrossDisplays`.
    /// Off until chosen: the original stops at the sides.
    pub fn throws_across(&self) -> bool {
        self.store.extra("gravityAcrossDisplays") == Some(&Value::Bool(true))
    }

    pub fn set_throws_across(&mut self, on: bool) -> io::Result<()> {
        self.set_extra("gravityAcrossDisplays", on.then_some(Value::Bool(true)))
    }

    /// Above every window, fullscreen apps included. On until chosen.
    pub fn on_top(&self) -> bool {
        self.flag("petAlwaysOnTop")
    }

    /// Out of the way of fullscreen apps. Off until chosen.
    pub fn hides_in_fullscreen(&self) -> bool {
        self.flag("fullscreenAutoHide")
    }

    pub fn set_on_top(&mut self, on_top: bool, hides_in_fullscreen: bool) -> io::Result<()> {
        self.set("petAlwaysOnTop", on_top.into())?;
        self.set("fullscreenAutoHide", hides_in_fullscreen.into())
    }

    /// A text kept per theme in the map `key`.
    fn per_theme(&self, key: &str, theme: &str) -> Option<&str> {
        self.store.get(key).get(theme)?.as_str()
    }

    /// `None` removes the entry: the defaults have none, as upstream.
    fn set_per_theme(&mut self, key: &str, theme: &str, value: Option<&str>) -> io::Result<()> {
        let mut map = self.store.get(key).as_object().cloned().unwrap_or_default();
        match value {
            None => map.remove(theme),
            Some(value) => map.insert(theme.into(), value.into()),
        };
        self.set(key, Value::Object(map))
    }

    /// The owner's changes to every theme.
    pub fn overrides_of_all(&self) -> &Value {
        self.store.get("themeOverrides")
    }

    /// The owner's changes to a theme's drawings, times and sounds.
    pub fn overrides(&self, theme: &str) -> Option<&Value> {
        self.store.get("themeOverrides").get(theme)
    }

    /// The file picked for a theme's sound, and its name where it came from.
    pub fn picked_sound(&self, theme: &str, sound: &str) -> Option<(&str, Option<&str>)> {
        let picked = self.overrides(theme)?.get("sounds")?.get(sound)?;
        let original = picked.get("originalName").and_then(Value::as_str);
        Some((picked.get("file")?.as_str()?, original))
    }

    /// Everything chosen for a theme that was deleted.
    pub fn forget_theme(&mut self, theme: &str) -> io::Result<()> {
        for key in [
            "petTint",
            "petAccessory",
            "petMouthAccessory",
            "themeVariant",
            "themeAppearance",
        ] {
            if self.per_theme(key, theme).is_some() {
                self.set_per_theme(key, theme, None)?;
            }
        }
        self.set_wears_for_holidays(theme, false)?;
        let left = theme::overrides::reset(self.store.get("themeOverrides"), theme);
        self.set("themeOverrides", left)
    }

    pub fn tint(&self, theme: &str) -> theme::Tint {
        theme::Tint::from_id(self.per_theme("petTint", theme).unwrap_or_default())
    }

    pub fn set_tint(&mut self, theme: &str, tint: theme::Tint) -> io::Result<()> {
        let id = (tint != theme::Tint::None).then(|| tint.id());
        self.set_per_theme("petTint", theme, id)
    }

    /// What the owner put on the pet.
    pub fn worn(&self, theme: &str) -> theme::Worn {
        let own = |key| theme::Accessory::from_id(self.per_theme(key, theme)?);
        theme::Worn {
            head: own("petAccessory").filter(|own| own.is_hat()),
            mouth: own("petMouthAccessory").filter(|own| !own.is_hat()),
        }
    }

    /// The same with the hat of the holiday on this month and day, where that was asked for.
    pub fn worn_on(&self, theme: &str, (month, day): (u32, u32)) -> theme::Worn {
        let worn = self.worn(theme);
        let holiday = self.wears_for_holidays(theme);
        let holiday = holiday.then(|| theme::holiday(month, day)).flatten();
        theme::Worn {
            head: holiday.or(worn.head),
            ..worn
        }
    }

    pub fn set_worn(&mut self, theme: &str, worn: theme::Worn) -> io::Result<()> {
        self.set_per_theme("petAccessory", theme, worn.head.map(theme::Accessory::id))?;
        self.set_per_theme(
            "petMouthAccessory",
            theme,
            worn.mouth.map(theme::Accessory::id),
        )
    }

    /// Whether holidays bring their own hat. Off until chosen.
    pub fn wears_for_holidays(&self, theme: &str) -> bool {
        self.store.get("holidayAccessoryEnabled").get(theme) == Some(&Value::Bool(true))
    }

    pub fn set_wears_for_holidays(&mut self, theme: &str, on: bool) -> io::Result<()> {
        if self.wears_for_holidays(theme) == on {
            return Ok(());
        }
        let saved = self.store.get("holidayAccessoryEnabled");
        let mut map = saved.as_object().cloned().unwrap_or_default();
        match on {
            true => map.insert(theme.into(), true.into()),
            false => map.remove(theme),
        };
        self.set("holidayAccessoryEnabled", Value::Object(map))
    }

    /// The variant chosen for the theme; `None` is its default.
    pub fn variant(&self, theme: &str) -> Option<&str> {
        self.per_theme("themeVariant", theme)
            .filter(|id| *id != "default")
    }

    pub fn set_variant(&mut self, theme: &str, variant: &str) -> io::Result<()> {
        let id = (variant != "default").then_some(variant);
        self.set_per_theme("themeVariant", theme, id)
    }

    pub fn appearance(&self, theme: &str) -> theme::Appearance {
        theme::Appearance::from_setting(self.per_theme("themeAppearance", theme))
    }

    pub fn set_appearance(&mut self, theme: &str, look: theme::Appearance) -> io::Result<()> {
        self.set_per_theme("themeAppearance", theme, look.setting())
    }

    /// Mini mode, if the pet was in it. Kept in this app's own `mini` with its place on the
    /// edge, and in the original's `miniMode`, `miniEdge` and `preMini*` too.
    pub fn mini(&self) -> Option<MiniSaved> {
        let mini = self.store.extra("mini")?;
        let number = |name: &str| mini.get(name)?.as_f64().filter(|n| n.is_finite());
        let pair = |name: &str| -> Option<[f64; 2]> {
            let pair = mini.get(name)?.as_array()?;
            let at = |i: usize| pair.get(i)?.as_f64().filter(|n| n.is_finite());
            Some([at(0)?, at(1)?])
        };
        let edge = match mini.get("edge")?.as_str()? {
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => return None,
        };
        Some(MiniSaved {
            edge,
            before: pair("before")?,
            x: number("x")?,
            y: number("y")?,
        })
    }

    pub fn set_mini(&mut self, mini: Option<MiniSaved>) -> io::Result<()> {
        self.set("miniMode", mini.is_some().into())?;
        let Some(mini) = mini else {
            return self.set_extra("mini", None);
        };
        let edge = match mini.edge {
            Edge::Left => "left",
            Edge::Right => "right",
        };
        self.set("miniEdge", edge.into())?;
        self.set("preMiniX", mini.before[0].into())?;
        self.set("preMiniY", mini.before[1].into())?;
        let value = json!({"edge": edge, "before": mini.before, "x": mini.x, "y": mini.y});
        self.set_extra("mini", Some(value))
    }
}

/// The original's version of an exported file of changes to themes.
const EXPORT_VERSION: u64 = 1;

/// The changes of every theme as a file, which the original reads too.
pub fn export_overrides(all: &Value) -> String {
    let file = json!({
        "clawdAnimationOverrides": EXPORT_VERSION,
        "version": EXPORT_VERSION,
        "clawdVersion": env!("CARGO_PKG_VERSION"),
        "themes": all,
    });
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// `all` with the themes of an exported file in place of what they had. The error is for people.
pub fn import_overrides(all: &Value, file: &str) -> Result<Value, String> {
    let file: Value = serde_json::from_str(file).map_err(|error| error.to_string())?;
    let magic = &file["clawdAnimationOverrides"];
    if !magic.is_number() {
        return Err("not a file of animation changes".into());
    }
    let version = file.get("version").filter(|v| v.as_f64() != Some(0.0));
    if version.unwrap_or(magic).as_f64() > Some(EXPORT_VERSION as f64) {
        return Err("the file is from a newer version".into());
    }
    merge_overrides(all, &file["themes"])
}

fn merge_overrides(all: &Value, themes: &Value) -> Result<Value, String> {
    let clean = settings::validate_value("themeOverrides", themes);
    let Some(Value::Object(clean)) = clean.filter(|v| v.as_object().is_some_and(|m| !m.is_empty()))
    else {
        return Err("no changes to a theme were found".into());
    };
    let mut merged = all.as_object().cloned().unwrap_or_default();
    merged.extend(clean);
    Ok(Value::Object(merged))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("clawd-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn remembers_the_theme() {
        let folder = folder("settings");
        let path = folder.join("settings.json");
        assert_eq!(Settings::load(path.clone()).theme(), None);
        Settings::load(path.clone()).set_theme("dots").unwrap();
        assert_eq!(Settings::load(path.clone()).theme(), Some("dots"));

        fs::write(&path, r#"{"future": [1], "theme": "dots"}"#).unwrap();
        Settings::load(path.clone()).set_theme("pebble").unwrap();
        let text = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert!(text.contains("future") && text.contains("pebble"), "{text}");
    }

    #[test]
    fn automation_bubbles_and_power() {
        use clawd_core::automation::Mode;
        let folder = folder("settings-automation");
        let path = folder.join("settings.json");
        let fresh = Settings::load(path.clone());
        let defaults = (
            fresh.automation(),
            fresh.bubbles_hidden(),
            fresh.permission_bubbles(),
            fresh.keeps_awake(),
            fresh.automation_warning_dismissed(Mode::AutoTools),
        );
        let mut settings = Settings::load(path.clone());
        settings.set_automation(Mode::Unattended).unwrap();
        settings.set_bubbles_hidden(true).unwrap();
        settings
            .dismiss_automation_warning(Mode::AutoTools)
            .unwrap();
        settings.dismiss_automation_warning(Mode::Off).unwrap();
        let again = Settings::load(path.clone());
        let saved = (
            again.automation(),
            again.permission_bubbles(),
            again.automation_warning_dismissed(Mode::AutoTools),
            again.automation_warning_dismissed(Mode::Unattended),
        );
        let text = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            r#"{"permissionBubblesEnabled": false, "keepAwakeWhileWorking": true}"#,
        )
        .unwrap();
        let off = Settings::load(path.clone());
        let off = (
            off.permission_bubbles(),
            off.bubbles_hidden(),
            off.keeps_awake(),
        );
        fs::write(
            &path,
            r#"{"shortcuts": {"togglePet": "", "permissionAllow": "cmd+alt+a"}}"#,
        )
        .unwrap();
        let shortcuts = Settings::load(path).shortcuts();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(defaults, (Mode::Off, false, true, false, false));
        // *Everything* lasts one run; each warning is its own.
        assert_eq!(saved, (Mode::AutoTools, false, true, false));
        // Never saved: the original reads it back as tools only anyway.
        assert!(
            text.contains(r#""permissionAutomationMode": "auto-tools""#),
            "{text}"
        );
        assert_eq!(off, (false, false, true));
        use clawd_core::shortcuts::Action;
        assert_eq!(shortcuts.get(Action::TogglePet), None);
        let allow = shortcuts
            .get(Action::PermissionAllow)
            .map(ToString::to_string);
        assert_eq!(allow.as_deref(), Some("CommandOrControl+Alt+A"));
    }

    #[test]
    fn remembers_silence() {
        let folder = folder("settings-muted");
        let path = folder.join("settings.json");
        assert!(!Settings::load(path.clone()).is_muted());
        Settings::load(path.clone()).set_muted(true).unwrap();
        let muted = Settings::load(path).is_muted();
        fs::remove_dir_all(&folder).unwrap();
        assert!(muted);
    }

    #[test]
    fn remembers_the_patience() {
        let folder = folder("settings-patience");
        let path = folder.join("settings.json");
        assert_eq!(
            Settings::load(path.clone()).patience(),
            Some(Patience::Usual)
        );
        let all = [
            None,
            Some(Patience::Long),
            Some(Patience::Usual),
            Some(Patience::Short),
        ];
        let read = all.map(|patience| {
            let mut settings = Settings::load(path.clone());
            settings.set_patience(patience).unwrap();
            Settings::load(path.clone()).patience()
        });
        // As 0.1.3 wrote it, turned off.
        fs::write(&path, r#"{"tantrums": false}"#).unwrap();
        let before = Settings::load(path).patience();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(read, all);
        assert_eq!(before, None);
    }

    #[test]
    fn hud_defaults_and_pin() {
        use clawd_core::hud::{LabelStyle, Options};
        let folder = folder("settings-hud");
        let path = folder.join("settings.json");
        let fresh = Settings::load(path.clone());
        let defaults = (
            fresh.hud(),
            fresh.attention_badge(),
            fresh.hud_options(false),
        );
        Settings::load(path.clone()).set_hud_pinned(true).unwrap();
        let pinned = Settings::load(path.clone()).hud();
        let odd = r#"{"sessionHudEnabled": "no", "sessionHudStateLabelStyle": "dot-text"}"#;
        fs::write(&path, odd).unwrap();
        let odd = Settings::load(path);
        let odd = (odd.hud(), odd.hud_options(true).style);
        fs::remove_dir_all(&folder).unwrap();
        let options = Options {
            labels: true,
            style: LabelStyle::Classic,
            elapsed: false,
            context: true,
            portuguese: false,
        };
        assert_eq!(defaults, ((true, false), false, options));
        assert_eq!(pinned, (true, true));
        assert_eq!(odd, ((true, false), LabelStyle::DotText));
    }

    #[test]
    fn free_roam_is_off_until_chosen() {
        let folder = folder("settings-roam");
        let path = folder.join("settings.json");
        assert!(!Settings::load(path.clone()).roams());
        Settings::load(path.clone()).set_roams(true).unwrap();
        let roams = Settings::load(path).roams();
        fs::remove_dir_all(&folder).unwrap();
        assert!(roams);
    }

    #[test]
    fn remembers_the_size() {
        let folder = folder("settings-size");
        let path = folder.join("settings.json");
        assert_eq!(Settings::load(path.clone()).sizing(), (18.0, false, None));
        let work = platform::Rect {
            x: 0.0,
            y: 0.0,
            w: 1000.0,
            h: 800.0,
        };
        let mut sizing = platform::Sizing::new(12.0, false);
        sizing.set_keep(true, work);
        Settings::load(path.clone()).set_sizing(&sizing).unwrap();
        let kept = Settings::load(path.clone()).sizing();
        sizing.set_keep(false, work);
        Settings::load(path.clone()).set_sizing(&sizing).unwrap();
        let free = Settings::load(path).sizing();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(kept, (12.0, true, Some(120.0)));
        assert_eq!(free, (12.0, false, None));
    }

    #[test]
    fn imports_changes_as_the_original() {
        let cases = include_str!("../../../crates/theme/tests/override_cases.json");
        let cases: Value = serde_json::from_str(cases).unwrap();
        let mut count = 0;
        for case in cases["edits"].as_array().unwrap() {
            if case["command"] != "importAnimationOverrides" {
                continue;
            }
            let payload = &case["payload"];
            let file = json!({
                "clawdAnimationOverrides": 1, "version": payload["version"],
                "themes": payload["themes"],
            });
            let after = import_overrides(&case["before"], &file.to_string()).ok();
            assert_eq!(after.unwrap_or_default(), case["after"], "{payload}");
            count += 1;
        }
        assert_eq!(count, 8);
        let all = json!({"blob": {"states": {"error": {"disabled": true}}}});
        let file = export_overrides(&all);
        assert_eq!(import_overrides(&json!({}), &file), Ok(all));
        for other in ["{}", "[]", "x", r#"{"themes": {}}"#] {
            assert!(import_overrides(&json!({}), other).is_err(), "{other}");
        }
    }

    #[test]
    fn a_deleted_theme_leaves_nothing() {
        let folder = folder("settings-forget");
        let path = folder.join("settings.json");
        let mut settings = Settings::load(path.clone());
        settings.set_variant("blob", "slow").unwrap();
        settings.set_tint("blob", theme::Tint::Gold).unwrap();
        settings.set_tint("other", theme::Tint::Mono).unwrap();
        let hat = theme::Worn {
            head: Some(theme::Accessory::TopHat),
            mouth: Some(theme::Accessory::Cigarette),
        };
        settings.set_worn("blob", hat).unwrap();
        settings.set_wears_for_holidays("blob", true).unwrap();
        let sound = |file| json!({"sounds": {"complete": {"file": file, "originalName": "B.mp3"}}});
        let all = json!({"blob": sound("a.mp3"), "other": sound("b.mp3")});
        settings.set("themeOverrides", all).unwrap();
        assert_eq!(
            settings.picked_sound("blob", "complete"),
            Some(("a.mp3", Some("B.mp3")))
        );
        settings.forget_theme("blob").unwrap();
        let left = Settings::load(path);
        std::fs::remove_dir_all(folder).unwrap();
        assert_eq!(left.variant("blob"), None);
        assert_eq!(left.tint("blob"), theme::Tint::None);
        assert_eq!(left.worn("blob"), theme::Worn::default());
        assert!(!left.wears_for_holidays("blob"));
        assert_eq!(left.overrides("blob"), None);
        assert_eq!(left.tint("other"), theme::Tint::Mono);
        assert!(left.overrides("other").is_some());
    }

    #[test]
    fn variant_and_appearance_per_theme() {
        use theme::Appearance;
        let folder = folder("settings-look");
        let path = folder.join("settings.json");
        let mut settings = Settings::load(path.clone());
        settings.set_variant("blob", "slow").unwrap();
        settings.set_appearance("blob", Appearance::Dark).unwrap();
        settings.set_appearance("other", Appearance::Light).unwrap();
        let loaded = Settings::load(path.clone());
        let read = (
            loaded.variant("blob").map(str::to_owned),
            loaded.variant("other").map(str::to_owned),
            loaded.appearance("blob"),
            loaded.appearance("other"),
            loaded.appearance("third"),
        );
        let mut settings = Settings::load(path.clone());
        settings.set_variant("blob", "default").unwrap();
        settings.set_appearance("blob", Appearance::System).unwrap();
        let raw: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            read,
            (
                Some("slow".into()),
                None,
                Appearance::Dark,
                Appearance::Light,
                Appearance::System
            )
        );
        // The defaults leave no entry, as upstream.
        assert_eq!(raw["themeVariant"], json!({}));
        assert_eq!(raw["themeAppearance"], json!({"other": "light"}));
    }

    #[test]
    fn a_holiday_only_borrows_the_head() {
        use theme::{Accessory, Worn};
        let folder = folder("settings-worn");
        let path = folder.join("settings.json");
        let own = Worn {
            head: Some(Accessory::TopHat),
            mouth: Some(Accessory::Cigarette),
        };
        Settings::load(path.clone()).set_worn("blob", own).unwrap();
        let mut settings = Settings::load(path.clone());
        assert_eq!(settings.worn_on("blob", (12, 25)), own);
        settings.set_wears_for_holidays("blob", true).unwrap();
        let settings = Settings::load(path);
        fs::remove_dir_all(&folder).unwrap();
        let santa = Worn {
            head: Some(Accessory::SantaHat),
            ..own
        };
        assert_eq!(settings.worn_on("blob", (12, 25)), santa);
        assert_eq!(settings.worn_on("blob", (6, 1)), own);
        assert_eq!(settings.worn("blob"), own, "the choice stays");
        assert_eq!(settings.worn_on("other", (12, 25)), Worn::default());
    }

    #[test]
    fn kept_per_theme() {
        use theme::Tint;
        let folder = folder("settings-tint");
        let path = folder.join("settings.json");
        Settings::load(path.clone())
            .set_tint("pebble", Tint::Gold)
            .unwrap();
        Settings::load(path.clone())
            .set_tint("other", Tint::Mono)
            .unwrap();
        let both = Settings::load(path.clone());
        let both = (both.tint("pebble"), both.tint("other"), both.tint("third"));
        Settings::load(path.clone())
            .set_tint("pebble", Tint::None)
            .unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        // A broken value is no colour, not a failure.
        fs::write(&path, r#"{"petTint": {"pebble": "neon"}}"#).unwrap();
        let broken = Settings::load(path.clone()).tint("pebble");
        fs::write(&path, r#"{"petTint": "gold"}"#).unwrap();
        let mut odd = Settings::load(path.clone());
        let odd_before = odd.tint("pebble");
        odd.set_tint("pebble", Tint::Matcha).unwrap();
        let odd_after = Settings::load(path).tint("pebble");
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(both, (Tint::Gold, Tint::Mono, Tint::None));
        assert!(
            !raw.contains("pebble") && raw.contains("\"other\": \"mono\""),
            "{raw}"
        );
        assert_eq!(broken, Tint::None);
        assert_eq!((odd_before, odd_after), (Tint::None, Tint::Matcha));
    }

    #[test]
    fn on_top_until_chosen() {
        let folder = folder("settings-on-top");
        let path = folder.join("settings.json");
        let fresh = Settings::load(path.clone());
        let before = (fresh.on_top(), fresh.hides_in_fullscreen());
        Settings::load(path.clone())
            .set_on_top(false, true)
            .unwrap();
        let after = Settings::load(path);
        let after = (after.on_top(), after.hides_in_fullscreen());
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(before, (true, false));
        assert_eq!(after, (false, true));
    }

    #[test]
    fn gravity_is_off_until_chosen() {
        let folder = folder("settings-gravity");
        let path = folder.join("settings.json");
        assert!(!Settings::load(path.clone()).gravity());
        Settings::load(path.clone()).set_gravity(true).unwrap();
        let falls = Settings::load(path).gravity();
        fs::remove_dir_all(&folder).unwrap();
        assert!(falls);
    }

    #[test]
    fn remembers_throws_across_displays() {
        let folder = folder("settings-across");
        let path = folder.join("settings.json");
        let read = [None, Some(true), Some(false)].map(|chosen| {
            if let Some(on) = chosen {
                let mut settings = Settings::load(path.clone());
                settings.set_throws_across(on).unwrap();
            }
            Settings::load(path.clone()).throws_across()
        });
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(read, [false, true, false]);
    }

    #[test]
    fn remembers_mini_mode() {
        use clawd_core::{Edge, MiniSaved};
        let folder = folder("settings-mini");
        let path = folder.join("settings.json");
        assert_eq!(Settings::load(path.clone()).mini(), None);
        let saved = MiniSaved {
            edge: Edge::Left,
            before: [300.0, 200.5],
            x: -97.0,
            y: 200.5,
        };
        Settings::load(path.clone()).set_mini(Some(saved)).unwrap();
        let back = Settings::load(path.clone()).mini();
        Settings::load(path.clone()).set_mini(None).unwrap();
        let gone = Settings::load(path.clone()).mini();
        fs::write(&path, r#"{"mini": {"edge": "up", "x": 1}}"#).unwrap();
        let broken = Settings::load(path).mini();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(back, Some(saved));
        assert_eq!(gone, None);
        assert_eq!(broken, None);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_settings_file_is_never_overwritten() {
        use std::os::unix::fs::PermissionsExt;
        let folder = folder("settings-unreadable");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).unwrap();
        fs::write(&path, r#"{"future": 1}"#).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let refused = Settings::load(path.clone()).set_theme("pebble").is_err();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let kept = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert!(refused);
        assert_eq!(kept, r#"{"future": 1}"#);
    }

    #[test]
    fn broken_settings_file_is_kept_aside() {
        let folder = folder("settings-broken");
        let path = folder.join("settings.json");
        fs::create_dir_all(&folder).unwrap();
        fs::write(&path, "{oops").unwrap();
        let mut settings = Settings::load(path.clone());
        assert_eq!(settings.theme(), None);
        settings.set_theme("pebble").unwrap();
        let kept = fs::read_to_string(folder.join("settings.json.bak")).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(kept, "{oops");
    }
}
