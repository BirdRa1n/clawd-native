//! The Feishu/Lark open platform over HTTPS: the app's tenant token, sending and replacing a card,
//! and finding a person by email. Hosts come only from the platform choice, never from the user.

use crate::http::{Failure, Http, Reply};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const FEISHU: &str = "https://open.feishu.cn";
pub const LARK: &str = "https://open.larksuite.com";

/// Business codes that mean the tenant token went stale.
const STALE_TOKEN: [i64; 3] = [99_991_661, 99_991_663, 99_991_664];

/// Why a call failed, as a stable code safe to log and show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiError {
    pub code: &'static str,
    /// The platform's business code, when it gave one.
    pub business: Option<i64>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.business {
            Some(code) => write!(f, "{} ({code})", self.code),
            None => f.write_str(self.code),
        }
    }
}

fn transport(failure: Failure) -> ApiError {
    ApiError {
        code: match failure {
            Failure::Timeout => "timeout",
            Failure::Network => "network",
            Failure::Malformed => "malformed",
        },
        business: None,
    }
}

/// The original's `safeBusinessErrorCode`.
fn business(code: i64, lookup: bool) -> ApiError {
    ApiError {
        code: match code {
            99_991_672 => "missing-contact-scope",
            1_000_040_351 => "wrong-platform",
            _ if lookup => "lookup-failed",
            _ => "sdk-request-failed",
        },
        business: Some(code),
    }
}

pub struct Api {
    http: Http,
    base: String,
    app_id: String,
    app_secret: String,
    timeout: Duration,
    token: Mutex<Option<(String, Instant)>>,
}

impl Api {
    pub fn new(base: &str, app_id: &str, app_secret: &str, timeout: Duration) -> Self {
        Self {
            http: Http::new(),
            base: base.trim_end_matches('/').into(),
            app_id: app_id.into(),
            app_secret: app_secret.into(),
            timeout,
            token: Mutex::new(None),
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn token(&self) -> Result<String, ApiError> {
        if let Some((token, until)) = self.token.lock().unwrap().as_ref()
            && Instant::now() < *until
        {
            return Ok(token.clone());
        }
        let url = format!(
            "{}/open-apis/auth/v3/tenant_access_token/internal",
            self.base
        );
        let body = json!({"app_id": self.app_id, "app_secret": self.app_secret});
        let reply = (self.http.post_json(&url, &[], &body, self.timeout)).map_err(transport)?;
        let code = reply.json["code"].as_i64();
        let token = reply.json["tenant_access_token"]
            .as_str()
            .unwrap_or_default();
        if code != Some(0) || token.is_empty() {
            return Err(business(code.unwrap_or(-1), false));
        }
        // Renewed well before it runs out.
        let life = reply.json["expire"]
            .as_u64()
            .unwrap_or(7200)
            .saturating_sub(300);
        let until = Instant::now() + Duration::from_secs(life.max(60));
        *self.token.lock().unwrap() = Some((token.into(), until));
        Ok(token.into())
    }

    /// One authorised call, retried once with a fresh token when the platform says it is stale.
    fn call(
        &self,
        method: &str,
        path: &str,
        body: &Value,
        lookup: bool,
    ) -> Result<Value, ApiError> {
        for attempt in 0..2 {
            let token = self.token()?;
            let auth = format!("Bearer {token}");
            let url = format!("{}{path}", self.base);
            let reply: Reply = (self.http)
                .send(
                    method,
                    &url,
                    &[("Authorization", &auth)],
                    body,
                    self.timeout,
                )
                .map_err(transport)?;
            let code = reply.json["code"].as_i64();
            if code == Some(0) {
                return Ok(reply.json);
            }
            if attempt == 0 && code.is_some_and(|c| STALE_TOKEN.contains(&c)) {
                *self.token.lock().unwrap() = None;
                continue;
            }
            if code.is_none() && !reply.ok() {
                return Err(ApiError {
                    code: if lookup {
                        "lookup-failed"
                    } else {
                        "sdk-request-failed"
                    },
                    business: None,
                });
            }
            return Err(business(code.unwrap_or(-1), lookup));
        }
        unreachable!("the loop returns")
    }

    /// Sends a card to a person; returns its message id.
    pub fn send_card(&self, id_type: &str, to: &str, card: &Value) -> Result<String, ApiError> {
        let path = format!("/open-apis/im/v1/messages?receive_id_type={id_type}");
        let body =
            json!({"receive_id": to, "msg_type": "interactive", "content": card.to_string()});
        let reply = self.call("POST", &path, &body, false)?;
        match reply["data"]["message_id"].as_str().map(str::trim) {
            Some(id) if !id.is_empty() => Ok(id.into()),
            _ => Err(ApiError {
                code: "sdk-request-failed",
                business: None,
            }),
        }
    }

    /// Replaces a card already sent.
    pub fn update_card(&self, message: &str, card: &Value) -> Result<(), ApiError> {
        let path = format!("/open-apis/im/v1/messages/{message}");
        self.call("PATCH", &path, &json!({"content": card.to_string()}), false)
            .map(|_| ())
    }

    /// The person's `open_id` for an email, as the original's `lookupOpenIdByEmail`.
    pub fn open_id_by_email(&self, email: &str) -> Result<String, ApiError> {
        let path = "/open-apis/contact/v3/users/batch_get_id?user_id_type=open_id";
        let reply = self.call("POST", path, &json!({"emails": [email]}), true)?;
        (reply["data"]["user_list"].as_array().into_iter().flatten())
            .find_map(|user| {
                user["user_id"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .map(String::from)
            .ok_or(ApiError {
                code: "approver-not-found",
                business: None,
            })
    }

    /// Asks where the long connection goes: its address and the ping interval.
    pub fn endpoint(&self) -> Result<(String, Duration), ApiError> {
        let url = format!("{}/callback/ws/endpoint", self.base);
        let body = json!({"AppID": self.app_id, "AppSecret": self.app_secret});
        let reply = (self.http)
            .post_json(&url, &[("locale", "zh")], &body, self.timeout)
            .map_err(transport)?;
        let code = reply.json["code"].as_i64();
        let address = reply.json["data"]["URL"].as_str().unwrap_or_default();
        if code != Some(0) || address.is_empty() {
            return Err(ApiError {
                code: "ws-connect",
                business: code,
            });
        }
        let ping = reply.json["data"]["ClientConfig"]["PingInterval"]
            .as_u64()
            .unwrap_or(120);
        Ok((address.into(), Duration::from_secs(ping.clamp(5, 600))))
    }
}
