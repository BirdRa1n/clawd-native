//! Remote channels and the phone, as the original's Telegram, Feishu/Lark, Slack, ntfy, mobile
//! preview and Discord presence. Nothing here decides a permission on its own: only an explicit
//! answer of the configured person becomes a [`remote::Decision`].

pub mod completion;
pub mod discord;
mod discord_socket;
pub mod feishu;
pub mod http;
pub mod hub;
pub mod ntfy;
pub mod phone;
pub mod remote;
pub mod secrets;
pub(crate) mod settings_util;
pub mod slack;
pub mod telegram;
pub mod text;

use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The two languages this version speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    English,
    Portuguese,
}

type Words = HashMap<String, String>;

/// The original's words, recorded by `tools/record-channels.cjs`.
static WORDS: LazyLock<(Words, Words)> = LazyLock::new(|| {
    let file: Value = serde_json::from_str(include_str!("strings.json")).expect("recorded");
    let words = |lang: &str| -> Words {
        (file[lang].as_object().into_iter().flatten())
            .map(|(key, text)| (key.clone(), text.as_str().unwrap_or_default().to_owned()))
            .collect()
    };
    (words("en"), words("pt-BR"))
});

/// The original's words for `key`; English when Portuguese has none, the key when neither has.
pub fn word(lang: Lang, key: &'static str) -> &'static str {
    let (en, pt) = &*WORDS;
    let found = match lang {
        Lang::Portuguese => pt.get(key).or_else(|| en.get(key)),
        Lang::English => en.get(key),
    };
    found.map_or(key, String::as_str)
}

/// Replaces `token` once, never reading `$` in the value as the original's string `replace`
/// with a function does.
pub fn fill(template: &str, token: &str, value: &str) -> String {
    template.replacen(token, value, 1)
}

/// Ten random base-36 characters, as the original's card ids.
pub fn random_id() -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut bytes = [0u8; 10];
    if getrandom::fill(&mut bytes).is_err() {
        // A clock is a poor nonce, but a card still needs one; taps are checked by person too.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        bytes = nanos.to_le_bytes()[..10].try_into().unwrap_or_default();
    }
    bytes
        .iter()
        .map(|b| DIGITS[*b as usize % 36] as char)
        .collect()
}
