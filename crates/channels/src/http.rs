//! A small blocking HTTP client for the channels: JSON in and out, a deadline per request, no
//! redirects (a redirect would carry a token to a host nobody checked), and failures that never
//! carry the address or the body, so they are safe to log.

use serde_json::Value;
use std::io::Read;
use std::time::Duration;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// The most read from one answer.
const MAX_BODY: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    Timeout,
    /// Refused, dropped, unreachable, or TLS.
    Network,
    /// The answer could not be read.
    Malformed,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::Timeout => "timeout",
            Self::Network => "network",
            Self::Malformed => "malformed",
        })
    }
}

#[derive(Clone, Debug)]
pub struct Reply {
    pub status: u16,
    /// `Null` when the body is not JSON.
    pub json: Value,
    pub text: String,
    pub retry_after: Option<Duration>,
}

impl Reply {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

#[derive(Clone)]
pub struct Http {
    agent: Agent,
}

impl Default for Http {
    fn default() -> Self {
        Self::new()
    }
}

impl Http {
    pub fn new() -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let config = Agent::config_builder()
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent("clawd-native")
            .tls_config(tls)
            .build();
        Self {
            agent: config.into(),
        }
    }

    pub fn get(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<Reply, Failure> {
        let mut request = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(timeout))
            .build();
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        read(request.call())
    }

    pub fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &Value,
        timeout: Duration,
    ) -> Result<Reply, Failure> {
        self.send("POST", url, headers, body, timeout)
    }

    pub fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &Value,
        timeout: Duration,
    ) -> Result<Reply, Failure> {
        let builder = match method {
            "PATCH" => self.agent.patch(url),
            "PUT" => self.agent.put(url),
            _ => self.agent.post(url),
        };
        let mut request = builder
            .config()
            .timeout_global(Some(timeout))
            .build()
            .header("Content-Type", "application/json; charset=utf-8");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        read(request.send(body.to_string()))
    }
}

fn read(result: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Reply, Failure> {
    let mut response = result.map_err(|error| match error {
        ureq::Error::Timeout(_) => Failure::Timeout,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut => Failure::Timeout,
        _ => Failure::Network,
    })?;
    let status = response.status().as_u16();
    let retry_after = (response.headers().get("retry-after"))
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    let mut text = String::new();
    let read = response
        .body_mut()
        .as_reader()
        .take(MAX_BODY)
        .read_to_string(&mut text);
    if let Err(error) = read {
        return Err(match error.kind() {
            std::io::ErrorKind::TimedOut => Failure::Timeout,
            std::io::ErrorKind::InvalidData => Failure::Malformed,
            _ => Failure::Network,
        });
    }
    let json = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok(Reply {
        status,
        json,
        text,
        retry_after,
    })
}
