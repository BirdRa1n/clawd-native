//! The Settings window of this version: the original's tabs, sections and words
//! (`src/settings-tab-*.js` at e911c8b0), without the areas of later stages.

use crate::{Command, Control, Row, Scale, Section, Tab, When, word};
use serde_json::{Value, json};
use std::sync::LazyLock;

pub(crate) fn row(label: &'static str, control: Control) -> Row {
    let description = word(&format!("{label}Desc"));
    Row {
        label,
        description,
        control,
        shows_when: vec![],
        enabled_when: vec![],
    }
}

impl Row {
    pub(crate) fn described(mut self, description: &'static str) -> Self {
        self.description = Some(description);
        self
    }

    pub(crate) fn shows_when(mut self, key: &'static str, is: Value) -> Self {
        self.shows_when.push(When { key, is });
        self
    }

    pub(crate) fn enabled_when(mut self, key: &'static str, is: Value) -> Self {
        self.enabled_when.push(When { key, is });
        self
    }
}

pub(crate) fn switch(key: &'static str) -> Control {
    Control::Switch {
        key,
        inverted: false,
    }
}

pub(crate) fn choice(key: &'static str, options: &[(Value, &'static str)]) -> Control {
    Control::Choice {
        key,
        options: options.to_vec(),
    }
}

pub(crate) fn texts(options: &[(&str, &'static str)]) -> Vec<(Value, &'static str)> {
    options
        .iter()
        .map(|(v, label)| (json!(v), *label))
        .collect()
}

fn number(key: &'static str, scale: Scale, (min, max): (f64, f64), unit: &'static str) -> Control {
    Control::Number {
        key,
        scale,
        min,
        max,
        unit,
        zero: None,
    }
}

pub(crate) fn button(command: Command, label: &'static str) -> Control {
    Control::Button { command, label }
}

pub(crate) fn section(title: &'static str, rows: Vec<Row>) -> Section {
    Section {
        title: Some(title),
        rows,
    }
}

fn general() -> Tab {
    let language = choice(
        "lang",
        &texts(&[("en", "langEnglish"), ("pt-BR", "langPortugueseBrazil")]),
    );
    let text_scale = Control::Slider {
        key: "textScale",
        scale: Scale::Percent,
        min: 80.0,
        max: 160.0,
        step: 5.0,
        unit: None,
    };
    Tab {
        id: "general",
        title: "sidebarGeneral",
        subtitle: Some("generalSubtitle"),
        sections: vec![
            section(
                "sectionInterface",
                Vec::from([
                    row("rowLanguage", language),
                    row("rowTextScale", text_scale),
                    // On Windows the icon is always there, as in the original.
                    #[cfg(not(windows))]
                    row("rowShowInMenuBar", switch("showTray")),
                    #[cfg(not(windows))]
                    row("rowShowInDock", switch("showDock")),
                ]),
            ),
            section(
                "sectionStartupSystem",
                vec![
                    row("rowOpenAtLogin", switch("openAtLogin")),
                    row("rowKeepAwakeWhileWorking", switch("keepAwakeWhileWorking")),
                    row("rowLowPowerIdleMode", switch("lowPowerIdleMode")),
                    row(
                        "rowDeepSleepAnimationOnAc",
                        switch("deepSleepAnimationOnAc"),
                    ),
                    row(
                        "settingsTutorialReplayLink",
                        button(Command::ReplayGuide, "settingsTutorialReplayLink"),
                    ),
                    row("ownBring", button(Command::ImportOriginal, "ownBring")),
                ],
            ),
        ],
    }
}

fn pet() -> Tab {
    let size = Control::Slider {
        key: "size",
        scale: Scale::SizeShare,
        min: 1.0,
        max: 100.0,
        step: 1.0,
        unit: None,
    };
    let roaming = [
        (json!(false), "idleBehaviorNone"),
        (json!(true), "idleBehaviorRoam"),
    ];
    let frequency = texts(&[
        ("low", "idleActivityFrequencyLow"),
        ("medium", "idleActivityFrequencyMedium"),
        ("high", "idleActivityFrequencyHigh"),
    ]);
    let movement = [
        (json!(false), "roamMovementNatural"),
        (json!(true), "roamMovementAxis"),
    ];
    let roams = || json!(true);
    Tab {
        id: "pet",
        title: "sidebarPet",
        subtitle: Some("petSubtitle"),
        sections: vec![
            section(
                "sectionPetSize",
                vec![
                    row("rowSize", size),
                    row(
                        "rowKeepSizeAcrossDisplays",
                        switch("keepSizeAcrossDisplays"),
                    ),
                ],
            ),
            section(
                "sectionPetMovement",
                vec![
                    row("rowIdleBehavior", choice("freeRoam", &roaming)),
                    row(
                        "rowRoamMovementStyle",
                        choice("roamConstrainAxis", &movement),
                    )
                    .shows_when("freeRoam", roams()),
                    row(
                        "ownRoamArea",
                        button(Command::ChooseRoamArea, "roamAreaChoose"),
                    )
                    .shows_when("freeRoam", roams()),
                    row(
                        "roamAreaReset",
                        button(Command::ResetRoamArea, "roamAreaReset"),
                    )
                    .shows_when("freeRoam", roams()),
                    row("idleBehaviorActivities", switch("idleActivities")),
                    row(
                        "rowIdleActivityFrequency",
                        choice("idleActivityFrequency", &frequency),
                    )
                    .shows_when("idleActivities", json!(true)),
                    row("rowGravity", switch("gravity")),
                    row("rowAllowEdgePinning", switch("allowEdgePinning")),
                    row("rowDisableMiniMode", switch("disableMiniMode")),
                ],
            ),
            section(
                "sectionPetTopmost",
                vec![
                    row("rowPetAlwaysOnTop", switch("petAlwaysOnTop"))
                        .described("rowPetAlwaysOnTopDescMac"),
                    row("rowFullscreenAutoHide", switch("fullscreenAutoHide")),
                ],
            ),
            section(
                "sectionPetGaze",
                vec![row("rowEyeTracking", switch("eyeTrackingEnabled"))],
            ),
            section(
                "sectionPetReactions",
                vec![row("rowTestReactions", switch("testReactionsEnabled"))],
            ),
        ],
    }
}

fn notifications() -> Tab {
    let sound = Control::Switch {
        key: "soundMuted",
        inverted: true,
    };
    let volume = Control::Slider {
        key: "soundVolume",
        scale: Scale::Percent,
        min: 0.0,
        max: 100.0,
        step: 1.0,
        unit: None,
    };
    let auto_close = Control::Number {
        key: "permissionBubbleAutoCloseSeconds",
        scale: Scale::Same,
        min: 0.0,
        max: 3600.0,
        unit: "unitSeconds",
        zero: Some("valueDisabled"),
    };
    let notices = Control::Number {
        key: "notificationBubbleAutoCloseSeconds",
        scale: Scale::Same,
        min: 0.0,
        max: 3600.0,
        unit: "unitSeconds",
        zero: Some("valueDisabled"),
    };
    let again = number(
        "claudeTurnAskReminderMinutes",
        Scale::Same,
        (1.0, 120.0),
        "unitMinutes",
    );
    let placement = [
        (json!(true), "bubblePlacementFollow"),
        (json!(false), "bubblePlacementFixed"),
    ];
    let side = texts(&[
        ("auto", "bubbleFollowAuto"),
        ("left", "bubbleFollowLeft"),
        ("right", "bubbleFollowRight"),
    ]);
    let corner = texts(&[
        ("top-left", "bubbleCornerTopLeft"),
        ("top-right", "bubbleCornerTopRight"),
        ("bottom-left", "bubbleCornerBottomLeft"),
        ("bottom-right", "bubbleCornerBottomRight"),
    ]);
    Tab {
        id: "notifications",
        title: "sidebarNotifications",
        subtitle: Some("notificationsSubtitle"),
        sections: vec![
            section(
                "sectionSound",
                vec![
                    row("rowSoundEnabled", sound),
                    row("rowVolume", volume).enabled_when("soundMuted", json!(false)),
                ],
            ),
            section(
                "sectionBubbles",
                vec![
                    row("rowHideBubbles", switch("hideBubbles")),
                    row("bubblePermissionLabel", switch("permissionBubblesEnabled"))
                        .described("bubblePermissionDesc")
                        .enabled_when("hideBubbles", json!(false)),
                    row("ownBubbleAutoClose", auto_close)
                        .enabled_when("hideBubbles", json!(false))
                        .enabled_when("permissionBubblesEnabled", json!(true)),
                    row("bubbleNotificationLabel", notices)
                        .described("bubbleNotificationDesc")
                        .enabled_when("hideBubbles", json!(false)),
                    row("rowClaudeTurnAskReminder", switch("claudeTurnAskReminder")),
                    row("rowClaudeTurnAskReminderMinutes", again)
                        .enabled_when("claudeTurnAskReminder", json!(true)),
                    row("rowBubblePlacement", choice("bubbleFollowPet", &placement)),
                    row(
                        "rowBubbleFollowPreference",
                        choice("bubbleFollowPreference", &side),
                    )
                    .shows_when("bubbleFollowPet", json!(true)),
                    row("rowBubbleFixedCorner", choice("bubbleFixedCorner", &corner))
                        .shows_when("bubbleFollowPet", json!(false)),
                ],
            ),
        ],
    }
}

fn sessions() -> Tab {
    let style = texts(&[
        ("classic", "sessionHudStyleClassic"),
        ("text", "sessionHudStyleText"),
        ("dot-text", "sessionHudStyleDotText"),
    ]);
    let hud = || json!(true);
    let minutes = |key| Control::Number {
        key,
        scale: Scale::Minutes,
        min: 0.0,
        max: 1440.0,
        unit: "unitMinutes",
        zero: Some("valueDisabled"),
    };
    Tab {
        id: "sessions",
        title: "sidebarSessions",
        subtitle: Some("sessionsSubtitle"),
        sections: vec![
            section(
                "sectionSessionHud",
                vec![
                    row(
                        "rowSessionDashboard",
                        button(Command::OpenDashboard, "actionOpenDashboard"),
                    ),
                    row("rowSessionHudMaster", switch("sessionHudEnabled")),
                    row("rowSessionStatusBadge", switch("sessionStatusBadgeEnabled")),
                    row(
                        "rowSessionHudStateLabels",
                        switch("sessionHudShowStateLabels"),
                    )
                    .enabled_when("sessionHudEnabled", hud()),
                    row(
                        "rowSessionHudStateLabelStyle",
                        choice("sessionHudStateLabelStyle", &style),
                    )
                    .enabled_when("sessionHudEnabled", hud())
                    .enabled_when("sessionHudShowStateLabels", json!(true)),
                    row("rowSessionHudElapsed", switch("sessionHudShowElapsed"))
                        .enabled_when("sessionHudEnabled", hud()),
                    row(
                        "rowSessionHudContextUsage",
                        switch("sessionHudShowContextUsage"),
                    )
                    .enabled_when("sessionHudEnabled", hud()),
                    row(
                        "rowSessionHudCleanupDetached",
                        switch("sessionHudCleanupDetached"),
                    )
                    .enabled_when("sessionHudEnabled", hud()),
                    row(
                        "rowSessionHudHideCompletedCodexEphemeral",
                        switch("sessionHudHideCompletedCodexEphemeral"),
                    )
                    .enabled_when("sessionHudEnabled", hud()),
                    row(
                        "rowSessionHudHideActiveCodexEphemeral",
                        switch("sessionHudHideActiveCodexEphemeral"),
                    )
                    .enabled_when("sessionHudEnabled", hud()),
                ],
            ),
            crate::quota::section_rows(),
            section(
                "sectionAdvanced",
                vec![
                    row("rowStaleSession", minutes("sessionStaleMs")),
                    row(
                        "rowStaleWorking",
                        number(
                            "workingStaleMs",
                            Scale::Seconds,
                            (30.0, 86_400.0),
                            "unitSeconds",
                        ),
                    ),
                    row("rowCodexStaleWorking", minutes("codexWorkingStaleMs")),
                    row(
                        "rowStaleDetached",
                        number(
                            "detachedIdleStaleMs",
                            Scale::Seconds,
                            (5.0, 300.0),
                            "unitSeconds",
                        ),
                    ),
                    row(
                        "actionResetSessionCleanup",
                        button(Command::ResetSessionCleanup, "actionResetSessionCleanup"),
                    ),
                ],
            ),
        ],
    }
}

fn permissions() -> Tab {
    let automation = texts(&[
        ("off", "permissionAutomationOff"),
        ("auto-tools", "permissionAutomationAutoTools"),
        ("unattended", "permissionAutomationUnattended"),
    ]);
    Tab {
        id: "permissions",
        title: "sidebarPermissions",
        subtitle: Some("permissionsSubtitle"),
        sections: vec![section(
            "sectionPermissionLocal",
            vec![
                row(
                    "rowPermissionAutomation",
                    choice("permissionAutomationMode", &automation),
                ),
                row(
                    "rowDestructiveActionReminder",
                    switch("destructiveActionReminder"),
                ),
            ],
        )],
    }
}

fn agents() -> Tab {
    Tab {
        id: "agents",
        title: "sidebarAgents",
        subtitle: Some("agentsSubtitle"),
        sections: [section(
            "ownClaudeCode",
            vec![
                row(
                    "rowManageClaudeHooks",
                    switch("manageClaudeHooksAutomatically"),
                ),
                row("rowStartWithClaude", switch("autoStartWithClaude"))
                    .enabled_when("manageClaudeHooksAutomatically", json!(true)),
            ],
        )]
        .into_iter()
        .chain(crate::agents::sections())
        .collect(),
    }
}

fn shortcuts() -> Tab {
    let shortcut = |label, action| row(label, Control::Shortcut { action });
    Tab {
        id: "shortcuts",
        title: "sidebarShortcuts",
        subtitle: Some("shortcutsSubtitle"),
        sections: vec![Section {
            title: None,
            rows: vec![
                shortcut("shortcutLabelTogglePet", "togglePet"),
                shortcut("shortcutLabelQuickSelectSession", "quickSelectSession"),
                shortcut("shortcutLabelPermissionAllow", "permissionAllow"),
                shortcut("shortcutLabelPermissionDeny", "permissionDeny"),
            ],
        }],
    }
}

/// The version and its updates, which the app draws over these.
fn about() -> Tab {
    Tab {
        id: "about",
        title: "sidebarAbout",
        subtitle: Some("aboutTagline"),
        sections: vec![Section {
            title: None,
            rows: vec![
                row("ownUpdateAuto", switch("autoUpdateCheck")),
                row(
                    "ownDisconnectAll",
                    button(Command::DisconnectAll, "ownDisconnectAll"),
                ),
            ],
        }],
    }
}

static TABS: LazyLock<Vec<Tab>> = LazyLock::new(|| {
    vec![
        general(),
        crate::performance::tab(),
        pet(),
        crate::companions::tab(),
        notifications(),
        sessions(),
        permissions(),
        agents(),
        crate::channels::telegram(),
        crate::channels::feishu(),
        crate::channels::slack(),
        crate::channels::phone(),
        crate::channels::discord(),
        crate::animations::theme(),
        crate::animations::animations(),
        shortcuts(),
        crate::recap::tab(),
        crate::hosts::tab(),
        crate::doctor::tab(),
        about(),
    ]
});

pub fn tabs() -> &'static [Tab] {
    &TABS
}

const BY_THEME: &str = "its rows depend on the theme shown, so the app makes them";
const ACCESSORY: &str = "accessories were left for later";
const KEPT: &str = "kept by the app as it runs, not a choice";
const QUOTA: &str = "a row of Sessions the app makes, beside the state of its key";
const RING_LIST: &str = "a row of Sessions for each provider that reported, made by the app";
const REMOTE: &str = "the original moving off its old bridges; this version starts on the new ones";

/// Every key of the schema with no control, and why.
pub fn not_shown() -> &'static [(&'static str, &'static str)] {
    &[
        ("version", "the file's format, not a choice"),
        ("x", KEPT),
        ("y", KEPT),
        ("positionSaved", KEPT),
        ("positionThemeId", KEPT),
        ("positionVariantId", KEPT),
        ("positionDisplay", KEPT),
        ("savedPixelWidth", KEPT),
        ("savedPixelHeight", KEPT),
        ("savedPixelWorkArea", KEPT),
        ("settingsWindowBounds", KEPT),
        ("dashboardWindowBounds", KEPT),
        ("miniMode", KEPT),
        ("miniEdge", KEPT),
        ("preMiniX", KEPT),
        ("preMiniY", KEPT),
        ("openAtLoginHydrated", KEPT),
        (
            "sessionHudPinned",
            "the HUD's pin, changed on the HUD itself",
        ),
        ("tutorialSeen", "set by the guide; General replays it"),
        (
            "permissionAutomationAutoToolsWarningDismissed",
            "the warning's own checkbox",
        ),
        (
            "permissionAutomationUnattendedWarningDismissed",
            "the warning's own checkbox",
        ),
        (
            "autoApproveAllPermissions",
            "never saved; Auto-approve lasts one run",
        ),
        (
            "codexHookHealthLastNotified",
            "remembers the last problem told, not a choice",
        ),
        (
            "customToolDiscoveryPaths",
            "each tool is looked for in its own folder, so there is nowhere else to look",
        ),
        (
            "customApplications",
            "the app lists the registered programs",
        ),
        ("dismissedAgentInstallHints", "set by the hint's own button"),
        (
            "dismissedAgentCleanupHints",
            "the hooks live in the tool's own folder, so none is left when it goes",
        ),
        ("quotaRingShownProviders", RING_LIST),
        ("quotaRingHiddenProviders", RING_LIST),
        ("kimiQuotaCollectionEnabled", QUOTA),
        ("deepseekBalanceCollectionEnabled", QUOTA),
        ("telegramMigrationLastNotified", REMOTE),
        ("feishuApprovalMigrationLastNotified", REMOTE),
        ("tgMigration", REMOTE),
        #[cfg(windows)]
        ("showTray", "on Windows the icon is always there"),
        #[cfg(windows)]
        ("showDock", "only macOS has a Dock"),
        ("remoteSsh", "kept by the app, from the SSH tab"),
        (
            "pendingUpdateVersion",
            "a download is not kept for later here",
        ),
        (
            "dismissedUpdateVersions",
            "set by the box in the notice of an update",
        ),
        (
            "updateBubbleAutoCloseSeconds",
            "the notice of an update waits for its answer",
        ),
        (
            "permissionReviewCommand",
            "the original has no control for it either; set in the file",
        ),
        (
            "permissionReviewTimeoutMs",
            "the original has no control for it either; set in the file",
        ),
        (
            "disableHardwareAcceleration",
            "an Electron switch; native drawing has none",
        ),
        (
            "flashTaskbarOnComplete",
            "flashes the Windows taskbar (Windows stage)",
        ),
        (
            "flashIntervalMs",
            "flashes the Windows taskbar (Windows stage)",
        ),
        (
            "flashDurationMs",
            "flashes the Windows taskbar (Windows stage)",
        ),
        (
            "textScaleByDisplay",
            "per-display text scale, kept by the app as windows move",
        ),
        (
            "fullscreenOverlay",
            "keeps the pet over fullscreen windows of Windows (Windows stage)",
        ),
        ("holidayAccessoryEnabled", ACCESSORY),
        ("petAccessory", ACCESSORY),
        ("petMouthAccessory", ACCESSORY),
        ("theme", BY_THEME),
        ("petTint", BY_THEME),
        ("themeAppearance", BY_THEME),
        ("themeVariant", BY_THEME),
        ("themeOverrides", BY_THEME),
        ("idleVisual", BY_THEME),
        ("sessionAliases", "renamed from the Dashboard"),
    ]
}
