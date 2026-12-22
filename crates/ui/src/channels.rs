//! The channel tabs: Telegram, Feishu / Lark and Slack (the original's *IM channels* of
//! Permissions), the phone (*LAN approval*) and Discord Presence, with the original's words
//! (`src/settings-tab-telegram-approval.js`, `settings-tab-mobile.js`,
//! `settings-tab-discord-presence.js` at e911c8b0). Secrets go to the Keychain, never to the
//! settings; the app draws each channel's state, the pairing code and the device list.

use crate::{Command, Control, Field, Panel, Row, Section, Tab, When, word};
use serde_json::{Value, json};

/// Keychain accounts, as `channels::secrets::account` names them.
pub const SECRETS: [&str; 5] = [
    "telegram-bot-token",
    "slack-webhook-url",
    "slack-bot-token",
    "feishu-app-id",
    "feishu-app-secret",
];

/// Words of this version for the channel tabs: (key, English, Portuguese). The original's own
/// words carry a `{brand}` to fill in, or name its built-in Discord application, which this
/// version does not have.
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    (
        "ownTelegramNotifyOnComplete",
        "Notify when a task finishes",
        "Avisar quando uma tarefa terminar",
    ),
    ("ownOpenId", "open_id", "open_id"),
    ("ownUserId", "user_id", "user_id"),
    ("ownUnionId", "union_id", "union_id"),
    ("ownSeconds5", "5 s", "5 s"),
    ("ownSeconds10", "10 s", "10 s"),
    ("ownSeconds15", "15 s", "15 s"),
    ("ownSeconds30", "30 s", "30 s"),
    ("ownSeconds60", "60 s", "60 s"),
    ("ownFeishuAppSecret", "App Secret", "App Secret"),
    (
        "ownFeishuApprover",
        "Approver email or user ID",
        "E-mail ou ID de usuário de quem aprova",
    ),
    (
        "ownFeishuToggle",
        "Enable Feishu / Lark approval",
        "Ativar aprovação pelo Feishu / Lark",
    ),
    (
        "ownFeishuTestAfterEnable",
        "Can send a test card after enabling and connecting",
        "Dá para enviar um cartão de teste depois de ativar e conectar",
    ),
    (
        "ownFeishuConnectionTimeout",
        "Long connection timeout",
        "Tempo limite da conexão longa",
    ),
    (
        "ownFeishuConnectionTimeoutDesc",
        "If the connection is not up after this delay, show failed; it keeps reconnecting underneath.",
        "Se a conexão não subir nesse prazo, mostra falha; ela continua tentando por baixo.",
    ),
    (
        "ownSlackBotToken",
        "Bot token (optional)",
        "Token do bot (opcional)",
    ),
    (
        "ownSlackTest",
        "Send a test message",
        "Enviar uma mensagem de teste",
    ),
    ("ownSlackEventError", "Errors", "Erros"),
    (
        "ownSlackEventErrorDesc",
        "Notify when a session ends with an error.",
        "Avisar quando uma sessão terminar com erro.",
    ),
    ("ownOff", "Off", "Desligado"),
    ("ownOn", "On", "Ligado"),
    (
        "ownPhoneSubtitle",
        "A phone on the same Wi-Fi can watch sessions and waiting permissions. It cannot approve or deny. The page is plain HTTP on the local network: use it only on networks you trust.",
        "Um celular na mesma rede Wi-Fi pode acompanhar as sessões e as permissões pendentes. Ele não aprova nem nega. A página é HTTP simples na rede local: use só em redes de confiança.",
    ),
    (
        "ownDiscordAppIdDesc",
        "Create an application at discord.com/developers and paste its Application ID. Upload an image named clawd (and clawd-working, clawd-idle and so on for the mirror) under Rich Presence › Art Assets.",
        "Crie um aplicativo em discord.com/developers e cole o Application ID dele. Envie uma imagem chamada clawd (e clawd-working, clawd-idle e assim por diante para o espelho) em Rich Presence › Art Assets.",
    ),
    (
        "ownDiscordMirrorDesc",
        "Use the image named after the pet's current state as your status image. The text keeps the coarse state.",
        "Usa como imagem do status a que tem o nome do estado atual do pet. O texto continua com o estado resumido.",
    ),
];

fn row(label: &'static str, control: Control) -> Row {
    Row {
        label,
        description: word(&format!("{label}Desc")),
        control,
        shows_when: vec![],
        enabled_when: vec![],
    }
}

fn described(mut row: Row, description: &'static str) -> Row {
    row.description = Some(description);
    row
}

fn when(mut row: Row, key: &'static str, is: Value) -> Row {
    row.shows_when.push(When { key, is });
    row
}

fn flag(key: &'static str, field: &'static str) -> Control {
    Control::Field {
        key,
        field,
        kind: Field::Flag,
    }
}

fn text(key: &'static str, field: &'static str, placeholder: &'static str) -> Control {
    Control::Field {
        key,
        field,
        kind: Field::Text {
            placeholder: Some(placeholder),
            mirror: None,
        },
    }
}

fn pick(key: &'static str, field: &'static str, options: &[(Value, &'static str)]) -> Control {
    Control::Field {
        key,
        field,
        kind: Field::Choice(options.to_vec()),
    }
}

fn secret(account: &'static str, placeholder: &'static str) -> Control {
    Control::Secret {
        account,
        placeholder,
    }
}

fn button(command: Command, label: &'static str) -> Control {
    Control::Button { command, label }
}

fn section(title: Option<&'static str>, rows: Vec<Row>) -> Section {
    Section { title, rows }
}

pub(crate) fn telegram() -> Tab {
    let recipient = Control::Field {
        key: "tgApproval",
        field: "allowedTgUserId",
        kind: Field::Text {
            placeholder: Some("telegramApprovalRecipientPlaceholder"),
            // Private chats have the same id: the session key follows the user id.
            mirror: Some("targetSessionKey"),
        },
    };
    let output = [
        (json!("off"), "telegramApprovalCompletionOutput_off"),
        (json!("full"), "telegramApprovalCompletionOutput_full"),
    ];
    Tab {
        id: "telegram",
        title: "telegramApprovalChannelName",
        subtitle: Some("permissionsChannelsIntro"),
        sections: vec![
            section(
                Some("settingsGroupConnection"),
                vec![
                    row(
                        "telegramApprovalChannelName",
                        Control::Panel(Panel::Status("telegram")),
                    ),
                    described(
                        row(
                            "telegramApprovalBotToken",
                            secret(SECRETS[0], "telegramApprovalBotTokenPlaceholder"),
                        ),
                        "telegramApprovalTokenConfiguredDesc",
                    ),
                    row("telegramApprovalRecipientLabel", recipient),
                    row("telegramApprovalToggle", flag("tgApproval", "enabled")),
                    row(
                        "telegramApprovalTestAfterEnable",
                        button(Command::TestTelegram, "telegramApprovalSendTest"),
                    ),
                ],
            ),
            section(
                Some("settingsGroupNotifications"),
                vec![
                    row(
                        "ownTelegramNotifyOnComplete",
                        flag("tgApproval", "notifyOnComplete"),
                    ),
                    row(
                        "telegramApprovalCompletionOutput",
                        pick("tgApproval", "completionOutputMode", &output),
                    ),
                    row(
                        "telegramApprovalDirectSend",
                        flag("tgApproval", "r3DirectSendEnabled"),
                    ),
                ],
            ),
        ],
    }
}

/// What the app says when it cannot find Feishu's approver by email.
pub const LOOKUP_WORDS: [&str; 8] = [
    "feishuApprovalLookupInvalidEmail",
    "feishuApprovalLookupMissingCredentials",
    "feishuApprovalLookupInvalidAppId",
    "feishuApprovalLookupCredentialProvenanceUnknown",
    "feishuApprovalLookupCredentialPlatformMismatch",
    "feishuApprovalLookupMissingContactScope",
    "feishuApprovalLookupApproverNotFound",
    "feishuApprovalLookupFailed",
];

pub(crate) fn feishu() -> Tab {
    let platforms = [
        (json!("feishu"), "feishuApprovalBrandFeishu"),
        (json!("lark"), "feishuApprovalBrandLark"),
    ];
    let ids = [
        (json!("open_id"), "ownOpenId"),
        (json!("user_id"), "ownUserId"),
        (json!("union_id"), "ownUnionId"),
    ];
    let timeouts: Vec<(Value, &'static str)> = [5, 10, 15, 30, 60]
        .iter()
        .zip([
            "ownSeconds5",
            "ownSeconds10",
            "ownSeconds15",
            "ownSeconds30",
            "ownSeconds60",
        ])
        .map(|(seconds, label)| (json!(seconds), label))
        .collect();
    Tab {
        id: "feishu",
        title: "feishuApprovalChannelName",
        subtitle: Some("permissionsChannelsIntro"),
        sections: vec![
            section(
                Some("settingsGroupConnection"),
                vec![
                    row(
                        "feishuApprovalChannelName",
                        Control::Panel(Panel::Status("feishu")),
                    ),
                    row(
                        "feishuApprovalPlatformLabel",
                        pick("feishuApproval", "platform", &platforms),
                    ),
                    described(
                        row(
                            "feishuApprovalSecretsConfiguredLabel",
                            secret(SECRETS[3], "feishuApprovalAppIdPlaceholder"),
                        ),
                        "feishuApprovalSecretsConfiguredDesc",
                    ),
                    row(
                        "ownFeishuAppSecret",
                        secret(SECRETS[4], "feishuApprovalAppSecretPlaceholder"),
                    ),
                    described(
                        row(
                            "feishuApprovalIdTypeLabel",
                            pick("feishuApproval", "idType", &ids),
                        ),
                        "feishuApprovalIdTypeUserIdNote",
                    ),
                    described(
                        row(
                            "ownFeishuApprover",
                            text(
                                "feishuApproval",
                                "approverId",
                                "feishuApprovalApproverPlaceholder",
                            ),
                        ),
                        "feishuApprovalApiExplorerGuideManual",
                    ),
                    row("ownFeishuToggle", flag("feishuApproval", "enabled")),
                    row(
                        "ownFeishuTestAfterEnable",
                        button(Command::TestFeishu, "feishuApprovalSendTest"),
                    ),
                ],
            ),
            section(
                Some("settingsGroupAdvanced"),
                vec![row(
                    "ownFeishuConnectionTimeout",
                    pick("feishuApproval", "connectionTimeoutSeconds", &timeouts),
                )],
            ),
        ],
    }
}

pub(crate) fn slack() -> Tab {
    Tab {
        id: "slack",
        title: "slackNotifyChannelName",
        subtitle: Some("permissionsChannelsIntro"),
        sections: vec![
            section(
                Some("settingsGroupConnection"),
                vec![
                    row(
                        "slackNotifyChannelName",
                        Control::Panel(Panel::Status("slack")),
                    ),
                    described(
                        row(
                            "slackNotifySecretsLabel",
                            secret(SECRETS[1], "slackNotifyWebhookPlaceholder"),
                        ),
                        "slackNotifyRevokeNote",
                    ),
                    row(
                        "ownSlackBotToken",
                        secret(SECRETS[2], "slackNotifyBotTokenPlaceholder"),
                    ),
                    described(
                        row(
                            "slackNotifyChannelIdLabel",
                            text(
                                "slackNotify",
                                "channelId",
                                "slackNotifyChannelIdPlaceholder",
                            ),
                        ),
                        "slackNotifyChannelIdHint",
                    ),
                    row("slackNotifyToggle", flag("slackNotify", "enabled")),
                    row(
                        "ownSlackTest",
                        button(Command::TestSlack, "slackNotifySendTest"),
                    ),
                ],
            ),
            section(
                Some("settingsGroupNotifications"),
                vec![
                    row("slackNotifyEventDone", flag("slackNotify", "notifyOnDone")),
                    row("ownSlackEventError", flag("slackNotify", "notifyOnError")),
                    row(
                        "slackNotifyEventPermission",
                        flag("slackNotify", "notifyOnPermission"),
                    ),
                    row(
                        "slackNotifyOutputMode",
                        pick(
                            "slackNotify",
                            "outputMode",
                            &[(json!("off"), "ownOff"), (json!("full"), "ownOn")],
                        ),
                    ),
                ],
            ),
        ],
    }
}

pub(crate) fn phone() -> Tab {
    let switch = |key| Control::Switch {
        key,
        inverted: false,
    };
    Tab {
        id: "phone",
        title: "mobileChannelName",
        subtitle: Some("ownPhoneSubtitle"),
        sections: vec![
            section(
                Some("mobileGroupPhoneShows"),
                vec![
                    row("mobileToggle", switch("mobilePreviewEnabled")),
                    when(
                        row(
                            "mobilePermissionToggle",
                            switch("mobilePermissionPreviewEnabled"),
                        ),
                        "mobilePreviewEnabled",
                        json!(true),
                    ),
                ],
            ),
            section(
                Some("mobileGroupPairing"),
                vec![
                    when(
                        described(
                            row("mobileConnPairCode", Control::Panel(Panel::Pairing)),
                            "mobileConnQrHint",
                        ),
                        "mobilePreviewEnabled",
                        json!(true),
                    ),
                    when(
                        row(
                            "mobileRefreshPairCode",
                            button(Command::RefreshPairingCode, "mobileRefreshPairCode"),
                        ),
                        "mobilePreviewEnabled",
                        json!(true),
                    ),
                ],
            ),
            section(
                Some("mobileGroupDevices"),
                vec![
                    row("mobileGroupDevices", Control::Panel(Panel::Devices)),
                    described(
                        row(
                            "mobileReset",
                            button(Command::ResetPhoneAccess, "mobileReset"),
                        ),
                        "mobileResetConfirm",
                    ),
                ],
            ),
        ],
    }
}

pub(crate) fn discord() -> Tab {
    Tab {
        id: "discord",
        title: "sidebarDiscordPresence",
        subtitle: Some("discordPresenceSubtitle"),
        sections: vec![section(
            Some("discordPresenceActivityTitle"),
            vec![
                described(
                    row(
                        "discordPresenceAppIdLabel",
                        text(
                            "discordPresence",
                            "applicationId",
                            "discordPresenceAppIdPlaceholder",
                        ),
                    ),
                    "ownDiscordAppIdDesc",
                ),
                described(
                    row(
                        "discordPresenceEnableLabel",
                        flag("discordPresence", "enabled"),
                    ),
                    "discordPresenceDesktopRequiredNote",
                ),
                row(
                    "discordPresencePrivacyProject",
                    flag("discordPresence", "privacyShowProject"),
                ),
                described(
                    row(
                        "discordPresenceMirrorAnimation",
                        flag("discordPresence", "mirrorPetAnimation"),
                    ),
                    "ownDiscordMirrorDesc",
                ),
            ],
        )],
    }
}
