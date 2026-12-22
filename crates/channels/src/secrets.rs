//! Where channel secrets live: the macOS Keychain, as generic passwords of the service
//! `clawd-native`. The original keeps them in `.env` files beside its settings; nothing here
//! writes a secret to a file or a log.

use std::collections::HashMap;
use std::sync::Mutex;

/// The Keychain's service name.
pub const SERVICE: &str = "clawd-native";

pub mod account {
    pub const TELEGRAM_TOKEN: &str = "telegram-bot-token";
    pub const SLACK_WEBHOOK: &str = "slack-webhook-url";
    pub const SLACK_TOKEN: &str = "slack-bot-token";
    pub const FEISHU_APP_ID: &str = "feishu-app-id";
    pub const FEISHU_APP_SECRET: &str = "feishu-app-secret";
    /// `feishu` or `lark`: which platform the App ID and secret were saved for.
    pub const FEISHU_PLATFORM: &str = "feishu-credential-platform";
    /// Not of a channel: the keys the quota ring asks two providers with.
    pub const KIMI_KEY: &str = "kimi-code-api-key";
    pub const DEEPSEEK_KEY: &str = "deepseek-api-key";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreError;

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the secret could not be saved")
    }
}

pub trait Secrets: Send + Sync {
    fn get(&self, account: &str) -> Option<String>;
    fn set(&self, account: &str, secret: &str) -> Result<(), StoreError>;
    /// Removing what is not there succeeds.
    fn delete(&self, account: &str) -> Result<(), StoreError>;
}

/// For tests, and for a run without a Keychain.
#[derive(Default)]
pub struct Memory(Mutex<HashMap<String, String>>);

impl Secrets for Memory {
    fn get(&self, account: &str) -> Option<String> {
        self.0.lock().ok()?.get(account).cloned()
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), StoreError> {
        let mut map = self.0.lock().map_err(|_| StoreError)?;
        map.insert(account.into(), secret.into());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), StoreError> {
        let mut map = self.0.lock().map_err(|_| StoreError)?;
        map.remove(account);
        Ok(())
    }
}

/// The login Keychain.
#[cfg(target_os = "macos")]
pub struct Keychain;

#[cfg(target_os = "macos")]
impl Secrets for Keychain {
    fn get(&self, account: &str) -> Option<String> {
        let bytes = security_framework::passwords::get_generic_password(SERVICE, account).ok()?;
        String::from_utf8(bytes).ok()
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), StoreError> {
        security_framework::passwords::set_generic_password(SERVICE, account, secret.as_bytes())
            .map_err(|_| StoreError)
    }

    fn delete(&self, account: &str) -> Result<(), StoreError> {
        match security_framework::passwords::delete_generic_password(SERVICE, account) {
            Ok(()) => Ok(()),
            // errSecItemNotFound
            Err(error) if error.code() == -25300 => Ok(()),
            Err(_) => Err(StoreError),
        }
    }
}

fn utf16_slice(text: &str, from: usize, to: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&units[from.min(units.len())..to.min(units.len())])
}

/// The original's `maskSecret` (Slack, Feishu).
pub fn mask(secret: &str) -> String {
    let text = secret.trim();
    let len = text.encode_utf16().count();
    match len {
        0 => String::new(),
        1..10 => "****".into(),
        _ => format!(
            "{}......{}",
            utf16_slice(text, 0, 4),
            utf16_slice(text, len - 4, len)
        ),
    }
}

/// The original's `maskTelegramBotToken`: the part after the bot id.
pub fn mask_telegram(token: &str) -> String {
    let value = token.trim();
    if value.is_empty() {
        return String::new();
    }
    let secret = match value.find(':') {
        Some(at) if at > 0 => &value[at + 1..],
        _ => value,
    };
    let len = secret.encode_utf16().count();
    if len < 10 {
        return "••••".into();
    }
    format!(
        "{}……{}",
        utf16_slice(secret, 0, 4),
        utf16_slice(secret, len - 4, len)
    )
}
