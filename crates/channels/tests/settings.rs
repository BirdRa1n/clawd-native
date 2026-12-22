//! The channels' settings rules against the original's, recorded by `tools/record-channels.cjs`.

use channels::{slack, telegram};
use serde_json::Value;

fn recorded(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn input(case: &Value) -> Option<&Value> {
    (case["absent"] != true).then_some(&case["input"])
}

#[test]
fn telegram_settings_as_the_original() {
    let file = recorded(include_str!("recorded/telegram-settings.json"));
    assert_eq!(telegram::settings::defaults(), file["defaults"]);
    for case in file["cases"].as_array().unwrap() {
        let value = input(case);
        assert_eq!(
            telegram::settings::normalize(value),
            case["normalized"],
            "{}",
            case["input"]
        );
        assert_eq!(
            telegram::settings::validate(value),
            case["valid"] == true,
            "{}",
            case["input"]
        );
    }
    for token in file["tokens"].as_array().unwrap() {
        let text = token[0].as_str().unwrap();
        assert_eq!(
            telegram::settings::valid_token(text).is_some(),
            token[1] == true,
            "{text}"
        );
        assert_eq!(
            channels::secrets::mask_telegram(text),
            token[2].as_str().unwrap(),
            "{text}"
        );
    }
    for key in file["keys"].as_array().unwrap() {
        let text = key[0].as_str().unwrap();
        assert_eq!(
            telegram::settings::session_key(text),
            key[1].as_str().unwrap(),
            "{text:?}"
        );
        assert_eq!(
            telegram::settings::valid_user_id(text),
            key[2] == true,
            "{text:?}"
        );
    }
}

#[test]
fn slack_settings_as_the_original() {
    let file = recorded(include_str!("recorded/slack-settings.json"));
    assert_eq!(slack::settings::defaults(), file["defaults"]);
    for case in file["cases"].as_array().unwrap() {
        let value = input(case);
        assert_eq!(
            slack::settings::normalize(value),
            case["normalized"],
            "{}",
            case["input"]
        );
        assert_eq!(
            slack::settings::validate(value),
            case["valid"] == true,
            "{}",
            case["input"]
        );
    }
    for webhook in file["webhooks"].as_array().unwrap() {
        let text = webhook[0].as_str().unwrap();
        assert_eq!(
            slack::settings::valid_webhook(text),
            webhook[1] == true,
            "{text}"
        );
    }
    for token in file["botTokens"].as_array().unwrap() {
        let text = token[0].as_str().unwrap();
        assert_eq!(
            slack::settings::valid_bot_token(text),
            token[1] == true,
            "{text:?}"
        );
    }
    for case in file["transports"].as_array().unwrap() {
        let secrets = slack::settings::Credentials {
            webhook: case["secrets"]["webhookUrl"].as_str().map(str::to_owned),
            bot_token: case["secrets"]["botToken"].as_str().map(str::to_owned),
        };
        let config = &case["config"];
        let transport = slack::settings::transport(config, &secrets).map(|t| t.name());
        assert_eq!(transport, case["transport"].as_str(), "{case}");
        let ready = slack::settings::readiness(config, &secrets);
        assert_eq!(ready.is_ok(), case["ready"] == true, "{case}");
        if let Err(reason) = ready {
            assert_eq!(Some(reason), case["readyReason"].as_str(), "{case}");
        }
    }
}

#[test]
fn feishu_settings_as_the_original() {
    use channels::feishu::settings::{
        Credentials, Recipient, normalize, readiness, recipient, validate,
    };
    let file = recorded(include_str!("recorded/feishu-settings.json"));
    assert_eq!(channels::feishu::settings::defaults(), file["defaults"]);
    for case in file["cases"].as_array().unwrap() {
        let value = input(case);
        assert_eq!(normalize(value), case["normalized"], "{}", case["input"]);
        assert_eq!(validate(value), case["valid"] == true, "{}", case["input"]);
    }
    for case in file["ready"].as_array().unwrap() {
        let s = |k: &str| case["secrets"][k].as_str().unwrap().to_owned();
        let credentials = Credentials {
            app_id: s("appId"),
            app_secret: s("appSecret"),
            platform: s("credentialPlatform"),
        };
        let got = readiness(&case["config"], &credentials);
        match got {
            Ok(_) => assert_eq!(case["ready"], true, "{case}"),
            Err(reason) => assert_eq!(case["reason"], reason, "{case}"),
        }
    }
    for case in file["recipients"].as_array().unwrap() {
        let r = &case["result"];
        let expected = match r["kind"].as_str().unwrap() {
            "empty" => Recipient::Empty,
            "email" => Recipient::Email(r["email"].as_str().unwrap().into()),
            "manual" => Recipient::Manual {
                id_type: r["idType"].as_str().unwrap().into(),
                id: r["approverId"].as_str().unwrap().into(),
            },
            _ => Recipient::Invalid(match r["code"].as_str().unwrap() {
                "invalid-id-type" => "invalid-id-type",
                "invalid-approver-id" => "invalid-approver-id",
                _ => "invalid-email",
            }),
        };
        let got = recipient(
            case["value"].as_str().unwrap(),
            case["idType"].as_str().unwrap(),
        );
        assert_eq!(got, expected, "{case}");
    }
}
