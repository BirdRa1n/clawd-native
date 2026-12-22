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

/// The rows the app makes: what shows beside the pet, and the two accounts with a key.
pub const ACCOUNT_WORDS: &[&str] = &[
    "rowQuotaRingProviders",
    "rowQuotaRingProvidersDesc",
    "quotaRingProvidersLimit",
    "quotaRingProviderNoData",
    "kimiQuotaTitle",
    "kimiQuotaDesc",
    "kimiQuotaSecurityWarning",
    "kimiQuotaManualOnly",
    "kimiQuotaApiKeyPlaceholder",
    "kimiQuotaRefresh",
    "kimiQuotaKeyRequired",
    "kimiQuotaStatusUnconfigured",
    "kimiQuotaStatusConfiguredDisabled",
    "kimiQuotaStatusAgentDisabled",
    "kimiQuotaStatusRefreshing",
    "kimiQuotaStatusFresh",
    "kimiQuotaStatusReady",
    "kimiQuotaStatusError",
    "deepseekBalanceTitle",
    "deepseekBalanceDesc",
    "deepseekBalanceSecurity",
    "deepseekBalanceKeyPlaceholder",
    "deepseekBalanceReconnect",
    "deepseekBalanceStatusUnconfigured",
    "deepseekBalanceStatusConfiguredDisabled",
    "deepseekBalanceStatusAgentDisabled",
    "deepseekBalanceStatusRejected",
    "deepseekBalanceStatusRefreshing",
    "deepseekBalanceStatusFresh",
    "deepseekBalanceStatusReady",
    "deepseekBalanceStatusRateLimited",
    "deepseekBalanceStatusPaymentRequired",
    "deepseekBalanceStatusTimeout",
    "deepseekBalanceStatusNetworkError",
    "deepseekBalanceStatusServerError",
    "deepseekBalanceStatusMalformedResponse",
    "deepseekBalanceStatusHttpError",
];

/// The original shows Kimi's failures by their code.
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownAccountKey", "API key", "Chave de API"),
    ("ownAccountState", "State", "Estado"),
    (
        "ownKeyRefused",
        "This does not look like an API key. Nothing was sent.",
        "Isto não parece uma chave de API. Nada foi enviado.",
    ),
    (
        "ownKimiRejected",
        "the key was refused",
        "a chave foi recusada",
    ),
    (
        "ownKimiMembership",
        "the account has no active plan",
        "a conta não tem um plano ativo",
    ),
    (
        "ownKimiForbidden",
        "the account may not read its quota",
        "a conta não pode consultar a cota",
    ),
    (
        "ownKimiLimited",
        "too many requests; try later",
        "pedidos demais; tente mais tarde",
    ),
    (
        "ownKimiTimeout",
        "no answer in time",
        "sem resposta a tempo",
    ),
    ("ownKimiNetwork", "no connection", "sem conexão"),
    (
        "ownKimiServer",
        "the service has a problem",
        "o serviço está com problema",
    ),
    (
        "ownKimiOther",
        "the answer was not understood",
        "a resposta não foi entendida",
    ),
];
