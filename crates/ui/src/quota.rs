//! The quota ring and its reminders on the Sessions tab, as upstream
//! `settings-tab-sessions.js` `buildQuotaRingGroup`.

use crate::tabs::{button, choice, row, section, switch, texts};
use crate::{Command, Section};
use serde_json::{Value, json};

fn alerts_on() -> Value {
    json!(true)
}

pub(crate) fn section_rows() -> Section {
    let mode = texts(&[
        ("used", "quotaRingDisplayUsed"),
        ("remaining", "quotaRingDisplayRemaining"),
    ]);
    // A preset is both what is saved and what is shown.
    let presets = [
        (json!([10]), "quotaPreset10"),
        (json!([20, 10]), "quotaPreset20_10"),
        (json!([30, 20, 10]), "quotaPreset30_20_10"),
        (json!([50, 20, 10]), "quotaPreset50_20_10"),
    ];
    section(
        "sectionQuotaRing",
        vec![
            row("rowQuotaRingEnabled", switch("sessionHudShowQuota")),
            row(
                "rowQuotaRingDisplayMode",
                choice("quotaRingDisplayMode", &mode),
            ),
            // Only matters with more than one machine reporting; the original shows it only once
            // it is on.
            row("rowQuotaMergeSources", switch("quotaMergeSources"))
                .shows_when("quotaMergeSources", json!(true)),
            row("quotaEnabled", switch("quotaAlertsEnabled")).described("quotaDescription"),
            row("quotaThresholds", choice("quotaAlertThresholds", &presets))
                .described("quotaThresholdHelp")
                .shows_when("quotaAlertsEnabled", alerts_on()),
            row("quotaRecovery", switch("quotaRecoveryAlertsEnabled"))
                .shows_when("quotaAlertsEnabled", alerts_on()),
            row(
                "notificationTest",
                button(Command::TestNotification, "notificationTestSend"),
            )
            .described("notificationTestDescMac")
            .shows_when("quotaAlertsEnabled", alerts_on()),
            // The original keeps this on the Claude Code card of Agents; it is here until that
            // card has its own quota block.
            row(
                "rowClaudeQuotaCollection",
                switch("claudeQuotaCollectionEnabled"),
            ),
        ],
    )
}

/// Asked before Claude Code's status line changes, when the owner has one.
pub const LINE_WORDS: [&str; 2] = [
    "claudeStatuslineCoexistTitle",
    "claudeStatuslineCoexistDetail",
];

/// What the ring itself says, beside the names of the providers.
pub const RING_WORDS: [&str; 4] = [
    "quotaRingBalance",
    "quotaRingRemainingWord",
    "quotaRingReset",
    "dashboardQuotaSourceLocal",
];
