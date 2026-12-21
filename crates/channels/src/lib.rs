//! Remote channels and the phone, as the original's Telegram, Feishu/Lark, Slack, ntfy, mobile
//! preview and Discord presence. Nothing here decides a permission on its own: only an explicit
//! answer of the configured person becomes a [`remote::Decision`].

pub mod text;
