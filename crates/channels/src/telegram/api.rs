//! The Bot API calls the runner needs, with the original's error classes
//! (`telegram-native-client.js`). The token is only in the address and never in an error.

use crate::http::{Failure, Http};
use serde_json::Value;
use std::time::Duration;

pub const API: &str = "https://api.telegram.org";
const CALL_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorClass {
    Unauthorized,
    Forbidden,
    BadRequest,
    Conflict,
    WebhookConflict,
    RateLimited,
    Network,
    Timeout,
    TokenMissing,
    Unknown,
}

impl ErrorClass {
    /// The original's names, used in status lines and logs.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unauthorized => "401",
            Self::Forbidden => "403",
            Self::BadRequest => "400",
            Self::Conflict => "409_conflict",
            Self::WebhookConflict => "409_webhook",
            Self::RateLimited => "429",
            Self::Network => "network",
            Self::Timeout => "timeout",
            Self::TokenMissing => "token_missing",
            Self::Unknown => "unknown",
        }
    }

    /// Polling cannot go on without the owner changing something.
    pub fn fatal(self) -> bool {
        matches!(
            self,
            Self::Unauthorized | Self::Forbidden | Self::WebhookConflict | Self::TokenMissing
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiError {
    pub class: ErrorClass,
    /// Telegram's description, kept only to tell an HTML parse error apart. Never logged.
    pub description: String,
    pub retry_after: Option<u64>,
}

impl ApiError {
    /// The original's `isTelegramHtmlParseError`.
    pub fn html_parse(&self) -> bool {
        self.class == ErrorClass::BadRequest
            && self
                .description
                .to_lowercase()
                .contains("can't parse entities")
    }
}

fn classify(status: Option<i64>, description: &str) -> ErrorClass {
    match status {
        Some(401) => ErrorClass::Unauthorized,
        Some(403) => ErrorClass::Forbidden,
        Some(400) => ErrorClass::BadRequest,
        Some(429) => ErrorClass::RateLimited,
        Some(409) if description.to_lowercase().contains("webhook") => ErrorClass::WebhookConflict,
        Some(409) => ErrorClass::Conflict,
        _ => ErrorClass::Unknown,
    }
}

#[derive(Clone)]
pub struct Api {
    http: Http,
    base: String,
    token: String,
}

impl Api {
    pub fn new(base: &str, token: &str) -> Self {
        Self {
            http: Http::new(),
            base: base.trim_end_matches('/').to_owned(),
            token: token.to_owned(),
        }
    }

    pub fn call(&self, method: &str, payload: &Value) -> Result<Value, ApiError> {
        self.call_within(method, payload, CALL_TIMEOUT)
    }

    pub fn call_within(
        &self,
        method: &str,
        payload: &Value,
        timeout: Duration,
    ) -> Result<Value, ApiError> {
        let failed = |class| ApiError {
            class,
            description: String::new(),
            retry_after: None,
        };
        if self.token.is_empty() {
            return Err(failed(ErrorClass::TokenMissing));
        }
        let url = format!("{}/bot{}/{method}", self.base, self.token);
        let reply = (self.http.post_json(&url, &[], payload, timeout)).map_err(|f| {
            failed(match f {
                Failure::Timeout => ErrorClass::Timeout,
                _ => ErrorClass::Network,
            })
        })?;
        if reply.json["ok"] == true {
            return Ok(reply.json["result"].clone());
        }
        let description = reply.json["description"].as_str().unwrap_or_default();
        let status = reply.json["error_code"]
            .as_i64()
            .or(Some(i64::from(reply.status)));
        Err(ApiError {
            class: classify(status, description),
            description: description.to_owned(),
            retry_after: reply.json["parameters"]["retry_after"].as_u64(),
        })
    }
}
