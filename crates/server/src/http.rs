//! The little HTTP that hooks need: one small request per connection.

use crate::APP;
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::time::{Duration, Instant};

const MAX_HEAD: usize = 8 * 1024;
const MAX_BODY: usize = 16 * 1024;
/// For the whole request, so slow clients cannot add up.
const TIME_LIMIT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Ok,
    NoContent,
    BadRequest,
    Forbidden,
    NotFound,
    MethodNotAllowed,
    TooLarge,
    UnsupportedType,
    HeadTooLarge,
}

impl Status {
    fn line(self) -> &'static str {
        match self {
            Self::Ok => "200 OK",
            Self::NoContent => "204 No Content",
            Self::BadRequest => "400 Bad Request",
            Self::Forbidden => "403 Forbidden",
            Self::NotFound => "404 Not Found",
            Self::MethodNotAllowed => "405 Method Not Allowed",
            Self::TooLarge => "413 Content Too Large",
            Self::UnsupportedType => "415 Unsupported Media Type",
            Self::HeadTooLarge => "431 Request Header Fields Too Large",
        }
    }
}

/// The paths there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    State,
    Permission,
}

impl Route {
    fn max_body(self) -> usize {
        match self {
            Self::State => MAX_BODY,
            Self::Permission => clawd_core::permission::MAX_BODY,
        }
    }
}

pub(crate) struct Request {
    pub method: String,
    pub route: Route,
    /// Only for `POST`.
    pub body: Option<Vec<u8>>,
}

enum Failure {
    Answer(Status),
    /// Nobody to answer to.
    Gone,
}

impl From<io::Error> for Failure {
    fn from(_: io::Error) -> Self {
        Self::Gone
    }
}

/// `respond` may wait, watching the connection; `None` closes it without an answer.
pub(crate) fn serve(
    mut stream: TcpStream,
    secret: Option<&str>,
    respond: impl FnOnce(&Request, &TcpStream) -> Option<(Status, String)>,
) {
    let deadline = Instant::now() + TIME_LIMIT;
    let (status, body) = match read(&mut stream, secret, deadline) {
        Ok(request) => match respond(&request, &stream) {
            Some(answer) => answer,
            None => {
                let _ = stream.shutdown(Shutdown::Both);
                return;
            }
        },
        Err(Failure::Answer(status)) => (status, String::new()),
        Err(Failure::Gone) => return,
    };
    // After a long wait, the time to read is long gone; writing gets its own.
    let deadline = Instant::now() + TIME_LIMIT;
    let head = format!(
        "HTTP/1.1 {}\r\nx-clawd-native-server: {APP}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status.line(),
        body.len()
    );
    let _ = stream.set_write_timeout(Some(TIME_LIMIT));
    if stream.write_all((head + &body).as_bytes()).is_err() {
        return;
    }
    let _ = stream.shutdown(Shutdown::Write);
    // Closing with unread data would make the client lose the answer.
    let mut rest = [0; 4096];
    let mut left = 64 * 1024;
    while let Ok(count @ 1..) = read_some(&mut stream, &mut rest, deadline)
        && left > count
    {
        left -= count;
    }
}

fn read(
    stream: &mut TcpStream,
    secret: Option<&str>,
    deadline: Instant,
) -> Result<Request, Failure> {
    let mut data = Vec::new();
    let mut chunk = [0; 4096];
    let end = loop {
        if let Some(end) = data.windows(4).position(|bytes| bytes == b"\r\n\r\n") {
            break end;
        }
        if data.len() > MAX_HEAD {
            return Err(Failure::Answer(Status::HeadTooLarge));
        }
        match read_some(stream, &mut chunk, deadline)? {
            0 => return Err(Failure::Gone),
            count => data.extend_from_slice(&chunk[..count]),
        }
    };
    let head =
        std::str::from_utf8(&data[..end]).map_err(|_| Failure::Answer(Status::BadRequest))?;
    let (method, route, length) = check(head, secret).map_err(Failure::Answer)?;
    let method = method.to_owned();
    let Some(length) = length else {
        return Ok(Request {
            method,
            route,
            body: None,
        });
    };
    let mut body = data.split_off(end + 4);
    while body.len() < length {
        match read_some(stream, &mut chunk, deadline)? {
            0 => return Err(Failure::Gone),
            count => body.extend_from_slice(&chunk[..count]),
        }
    }
    body.truncate(length);
    Ok(Request {
        method,
        route,
        body: Some(body),
    })
}

fn read_some(stream: &mut TcpStream, chunk: &mut [u8], deadline: Instant) -> io::Result<usize> {
    let left = deadline.saturating_duration_since(Instant::now());
    // Zero would mean no limit.
    stream.set_read_timeout(Some(left.max(Duration::from_millis(1))))?;
    if left.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    stream.read(chunk)
}

/// Checks everything before the body. Returns the method, the path and, for `POST`, the body's
/// length.
///
/// These requests come from hooks, never from a web page: a page can send one to localhost, but
/// its browser adds `Origin` or a foreign `Host`.
fn check<'a>(
    head: &'a str,
    secret: Option<&str>,
) -> Result<(&'a str, Route, Option<usize>), Status> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(path), Some("HTTP/1.1" | "HTTP/1.0"), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(Status::BadRequest);
    };
    let (mut host, mut kind, mut length) = (None, None, None);
    let mut has_origin = false;
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(Status::BadRequest)?;
        if name.is_empty() || name.contains([' ', '\t']) {
            return Err(Status::BadRequest);
        }
        let slot = match name.to_ascii_lowercase().as_str() {
            "host" => &mut host,
            "content-type" => &mut kind,
            "content-length" => &mut length,
            "origin" => {
                has_origin = true;
                continue;
            }
            "transfer-encoding" => return Err(Status::BadRequest),
            _ => continue,
        };
        // Two of them could be read in two ways.
        if slot.replace(value.trim()).is_some() {
            return Err(Status::BadRequest);
        }
    }
    if has_origin || !host.is_some_and(is_local) {
        return Err(Status::Forbidden);
    }
    let path = match secret {
        None => path,
        // Whoever does not know it learns nothing, not even which addresses exist.
        Some(secret) => match path.rsplit_once('/') {
            Some((path, given)) if same(given, secret) => path,
            _ => return Err(Status::NotFound),
        },
    };
    let route = match path {
        "/state" => Route::State,
        "/permission" => Route::Permission,
        _ => return Err(Status::NotFound),
    };
    match method {
        "GET" if route == Route::State => Ok((method, route, None)),
        "POST" => {
            let kind = kind
                .unwrap_or_default()
                .split(';')
                .next()
                .unwrap_or_default();
            if !kind.trim().eq_ignore_ascii_case("application/json") {
                return Err(Status::UnsupportedType);
            }
            let digits = length.filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()));
            let length = digits.and_then(|text| text.parse::<usize>().ok());
            match length.ok_or(Status::BadRequest)? {
                length if length > route.max_body() => Err(Status::TooLarge),
                length => Ok((method, route, Some(length))),
            }
        }
        _ => Err(Status::MethodNotAllowed),
    }
}

/// Takes the same time wherever they differ.
fn same(given: &str, secret: &str) -> bool {
    let differences = (given.bytes().zip(secret.bytes())).fold(0, |all, (a, b)| all | (a ^ b));
    !secret.is_empty() && given.len() == secret.len() && std::hint::black_box(differences) == 0
}

fn is_local(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    ["127.0.0.1", "localhost", "[::1]"]
        .iter()
        .filter_map(|name| host.strip_prefix(name))
        .any(|rest| match rest.strip_prefix(':') {
            Some(port) => port.parse::<u16>().is_ok_and(|port| port > 0),
            None => rest.is_empty(),
        })
}
