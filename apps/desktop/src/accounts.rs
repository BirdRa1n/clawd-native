//! Asks Kimi and DeepSeek about the account of the owner's key. The key goes only to the provider's own address, in a header, over TLS; it
//! is never written to a file or a message.

use channels::http::{Failure, Http};
use extras::accounts::{Account, deepseek_balance, is_key, kimi_quota};
use serde_json::Value;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(8);

/// What the server said, or the original's name for what went wrong.
fn ask(url: &str, account: Account, key: &str) -> Result<Value, &'static str> {
    if !is_key(key) {
        return Err("invalid-credential-input");
    }
    let bearer = format!("Bearer {key}");
    let headers = [
        ("Authorization", bearer.as_str()),
        ("Accept", "application/json"),
    ];
    let reply = Http::new()
        .get(url, &headers, WAIT)
        .map_err(|failure| match failure {
            Failure::Timeout => "timeout",
            Failure::Network => "network-error",
            Failure::Malformed => "malformed-response",
        })?;
    account.answer(reply.status, &reply.json).cloned()
}

/// The balance now, and nothing kept yet.
pub enum Answer {
    Quota(Value),
    Balance((f64, String)),
}

fn read(account: Account, body: &Value, now_ms: f64) -> Result<Answer, &'static str> {
    match account {
        Account::Kimi => kimi_quota(body, now_ms).map(Answer::Quota),
        Account::DeepSeek => deepseek_balance(body).map(Answer::Balance),
    }
    .ok_or("malformed-response")
}

/// Waits for the network: never on the main thread.
pub fn fetch(account: Account, key: &str) -> Result<Answer, &'static str> {
    let body = ask(account.url(), account, key)?;
    read(account, &body, crate::extras::now_ms())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Answers one request with this, and gives the request back.
    fn stand_in(status: &'static str, body: &'static str) -> (String, JoinHandle<String>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/usages", server.local_addr().unwrap());
        let heard = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut request = Vec::new();
            let mut part = [0; 1024];
            while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                let read = stream.read(&mut part).unwrap();
                request.extend_from_slice(&part[..read]);
            }
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
            String::from_utf8(request).unwrap()
        });
        (url, heard)
    }

    #[test]
    fn the_key_goes_in_the_header_and_the_answer_is_read() {
        let body = r#"{"usage":{"limit":"100","used":"40","resetTime":"2030-01-02T03:04:05Z"}}"#;
        let (url, heard) = stand_in("200 OK", body);
        let answer = ask(&url, Account::Kimi, "sk-stand-in").unwrap();
        let Ok(Answer::Quota(quota)) = read(Account::Kimi, &answer, 1000.0) else {
            panic!("no quota");
        };
        assert_eq!(quota["kimiWeekly"]["usedPercent"], 40);
        let heard = heard.join().unwrap().to_lowercase();
        assert!(heard.starts_with("get /usages http/1.1"));
        assert!(heard.contains("authorization: bearer sk-stand-in"));
    }

    #[test]
    fn a_refusal_has_a_name_and_a_redirect_is_not_followed() {
        let (url, _heard) = stand_in("401 Unauthorized", "{}");
        assert_eq!(
            ask(&url, Account::DeepSeek, "sk-a").err(),
            Some("credential-rejected")
        );
        let moved = "302 Found\r\nLocation: http://127.0.0.1:1/";
        let (url, _heard) = stand_in(moved, "{}");
        assert_eq!(
            ask(&url, Account::DeepSeek, "sk-a").err(),
            Some("http-error")
        );
        // Not a key: no request at all.
        let refused = ask("http://127.0.0.1:1/", Account::Kimi, "a\nb");
        assert_eq!(refused.err(), Some("invalid-credential-input"));
    }
}
