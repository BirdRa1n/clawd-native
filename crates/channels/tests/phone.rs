//! The phone, as the original's `mobile-device-tokens`, `mobile-preview-server`,
//! `mobile-pair-qr` and `permission-mobile-observation` tests, against a server on 127.0.0.1 and
//! a device file in a temporary folder.

use channels::Lang;
use channels::phone::qr;
use channels::phone::server::{Options, request_id};
use channels::phone::store::{MAX_DEVICES, Refused, Store, hash};
use channels::phone::{Phone, Preview, Shown};
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let mut bytes = [0u8; 6];
        getrandom::fill(&mut bytes).unwrap();
        let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let path = std::env::temp_dir().join(format!("clawd-phone-{name}"));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn devices(&self) -> PathBuf {
        self.0.join("mobile-devices.json")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const CID: &str = "c_AAAAAAAAAAAAAAAAAAAAAA";
const OTHER: &str = "c_BBBBBBBBBBBBBBBBBBBBBB";
const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Version/18.0 Mobile/15E148 Safari/604.1";

fn clock() -> (Arc<AtomicU64>, impl Fn() -> u64 + Send + 'static) {
    let now = Arc::new(AtomicU64::new(1_700_000_000_000));
    let read = now.clone();
    (now, move || read.load(Ordering::SeqCst))
}

// ── Device store ──

#[test]
fn a_claim_makes_one_pending_device_and_the_same_page_can_retry_it() {
    let folder = Folder::new();
    let (now, read) = clock();
    let mut store = Store::open(&folder.devices(), read);
    let code = store.pairing().code;
    assert_eq!(code.len(), 8);
    let hyphenated = format!("{}-{}", code[..4].to_lowercase(), &code[4..]);
    let device = store.claim(&hyphenated, CID, IPHONE, true).unwrap();
    assert_eq!(device.state, "pending");
    assert_eq!(device.name, "iPhone · Safari · PWA");
    let token = device.staged.clone().unwrap();
    assert_eq!(token.len(), 32);
    // A claim shows a new code; the old one still answers its own page, even after ten minutes
    // and a restart.
    assert_ne!(store.pairing().code, code);
    now.fetch_add(11 * 60 * 1000, Ordering::SeqCst);
    let read = {
        let now = now.clone();
        move || now.load(Ordering::SeqCst)
    };
    let mut store = Store::open(&folder.devices(), read);
    assert_eq!(
        store
            .claim(&code, CID, IPHONE, true)
            .unwrap()
            .staged
            .unwrap(),
        token
    );
    assert_eq!(
        store.claim(&code, OTHER, IPHONE, true),
        Err(Refused::Rejected)
    );
    assert_eq!(store.devices().len(), 1);
    // The first use promotes it, and the code is no longer bound.
    let (active, promoted) = store.authenticate(&token).unwrap().unwrap();
    assert!(promoted);
    assert_eq!(active.state, "active");
    assert_eq!(active.current_gen, 1);
    assert_eq!(
        store.claim(&code, CID, IPHONE, true),
        Err(Refused::Rejected)
    );
    let (_, again) = store.authenticate(&token).unwrap().unwrap();
    assert!(!again);
    // Once in use the token is kept only as a hash.
    let text = std::fs::read_to_string(folder.devices()).unwrap();
    assert!(!text.contains(&token));
    assert!(text.contains(&hash(&token)));
    assert!(
        store
            .authenticate("0".repeat(32).as_str())
            .unwrap()
            .is_none()
    );
    assert!(store.authenticate("").unwrap().is_none());
}

#[test]
fn wrong_and_expired_codes_are_refused_and_twenty_devices_fill_the_table() {
    let folder = Folder::new();
    let (now, read) = clock();
    let mut store = Store::open(&folder.devices(), read);
    assert_eq!(
        store.claim("00000000", CID, "", false),
        Err(Refused::Rejected)
    );
    let code = store.pairing().code;
    now.fetch_add(10 * 60 * 1000, Ordering::SeqCst);
    assert_eq!(store.claim(&code, CID, "", false), Err(Refused::Rejected));
    assert_ne!(store.pairing().code, code, "an expired code is renewed");
    for i in 0..MAX_DEVICES {
        let cid = format!("c_{i:0>22}");
        let code = store.pairing().code;
        store.claim(&code, &cid, "", false).unwrap();
    }
    let code = store.pairing().code;
    assert_eq!(store.claim(&code, OTHER, "", false), Err(Refused::Full));
    assert_eq!(
        store.pairing().code,
        code,
        "a full table does not use up the code"
    );
}

#[test]
fn the_file_is_owner_only_and_a_damaged_one_is_kept_aside() {
    let folder = Folder::new();
    let (_, read) = clock();
    let mut store = Store::open(&folder.devices(), read);
    let code = store.pairing().code;
    store.claim(&code, CID, "", false).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(folder.devices()).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    }
    let leftovers = std::fs::read_dir(&folder.0).unwrap().filter(|e| {
        e.as_ref()
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp")
    });
    assert_eq!(leftovers.count(), 0);

    std::fs::write(folder.devices(), b"{\"version\": 9}").unwrap();
    let (_, read) = clock();
    let store = Store::open(&folder.devices(), read);
    assert!(store.devices().is_empty());
    let kept: Vec<String> = (std::fs::read_dir(&folder.0).unwrap())
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("corrupt"))
        .collect();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        std::fs::read(folder.0.join(&kept[0])).unwrap(),
        b"{\"version\": 9}"
    );
}

#[test]
fn a_failed_write_changes_nothing() {
    let folder = Folder::new();
    let (_, read) = clock();
    let mut store = Store::open(&folder.devices(), read);
    let code = store.pairing().code;
    // A folder where the file should be: every write fails.
    std::fs::remove_file(folder.devices()).unwrap();
    std::fs::create_dir(folder.devices()).unwrap();
    assert_eq!(store.claim(&code, CID, "", false), Err(Refused::RetryLater));
    assert!(store.devices().is_empty());
    assert_eq!(store.pairing().code, code);
    assert!(store.reset().is_err());
}

#[test]
fn rotation_stages_the_next_token_before_offering_it() {
    let folder = Folder::new();
    let (now, read) = clock();
    let mut store = Store::open(&folder.devices(), read);
    let code = store.pairing().code;
    let device = store.claim(&code, CID, "", false).unwrap();
    let first = device.staged.clone().unwrap();
    assert_eq!(store.rotation(&device.id, 1000), Some((1, first.clone())));
    store.authenticate(&first).unwrap();
    assert_eq!(store.rotation(&device.id, 1000), None);
    now.fetch_add(1000, Ordering::SeqCst);
    let (generation, second) = store.rotation(&device.id, 1000).unwrap();
    assert_eq!(generation, 2);
    assert!(
        std::fs::read_to_string(folder.devices())
            .unwrap()
            .contains(&second)
    );
    // Offered again unchanged until it is used; both stay valid meanwhile.
    assert_eq!(store.rotation(&device.id, 1000), Some((2, second.clone())));
    assert!(!store.authenticate(&first).unwrap().unwrap().1);
    assert!(store.authenticate(&second).unwrap().unwrap().1);
    assert!(
        store.authenticate(&first).unwrap().is_none(),
        "the old token ends"
    );
    assert!(store.revoke(&device.id).unwrap());
    assert!(store.authenticate(&second).unwrap().is_none());
}

// ── QR ──

#[test]
fn the_qr_is_a_plain_svg_with_its_own_background_and_quiet_zone() {
    let url = "http://192.168.1.20:23334/mobile/?pair=K7Q29MXA";
    let svg = qr::svg(url, None, None, None).unwrap();
    let m = qr::matrix(url, 4).unwrap();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("shape-rendering=\"crispEdges\""));
    assert!(svg.contains(&format!("viewBox=\"0 0 {0} {0}\"", m.size)));
    assert!(svg.contains(&format!(
        "<rect width=\"{0}\" height=\"{0}\" fill=\"#ffffff\"/>",
        m.size
    )));
    assert!(
        svg.contains("M4 4h1v1h-1z"),
        "the finder pattern starts after the quiet zone"
    );
    assert!(!svg.contains("M3 "));
    assert_eq!(
        svg.matches("h1v1h-1z").count(),
        m.dark.iter().filter(|d| **d).count()
    );
    assert_eq!(qr::svg(url, Some(4), None, None), Some(svg.clone()));
    assert_ne!(
        qr::svg(
            "http://10.0.0.2:23334/mobile/?pair=AAAAAAAA",
            None,
            None,
            None
        ),
        Some(svg)
    );

    let custom = qr::svg(url, Some(2), Some("#123456"), Some("#fedcba")).unwrap();
    assert!(custom.contains("fill=\"#fedcba\"/>") && custom.contains("fill=\"#123456\""));
    assert!(custom.contains("M2 2h1v1h-1z"));
    let bad = qr::svg(url, None, Some("red\"/><script>"), Some("url(x)")).unwrap();
    assert!(!bad.contains("<script") && bad.contains("#000000") && bad.contains("#ffffff"));
    assert!(qr::svg("", None, None, None).is_none());
    assert!(qr::svg(&"x".repeat(513), None, None, None).is_none());
}

// ── Server ──

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn start(folder: &Folder, rotation: Duration) -> Phone {
    let mut options = Options::new(folder.devices(), Lang::English);
    options.port = 0;
    options.rotation = rotation;
    options.pair_timeout = Duration::from_secs(5);
    Phone::start(options).unwrap()
}

fn get(phone: &Phone, path: &str) -> (String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", phone.port())).unwrap();
    write!(stream, "GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").unwrap();
    (head.to_owned(), body.to_owned())
}

fn ws(phone: &Phone, query: &str) -> Socket {
    let url = format!("ws://127.0.0.1:{}/ws?{query}", phone.port());
    let (socket, _) = tungstenite::connect(url).unwrap();
    if let MaybeTlsStream::Plain(stream) = socket.get_ref() {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
    }
    socket
}

/// The next text message, skipping pings.
fn next(socket: &mut Socket) -> Value {
    loop {
        match socket.read().expect("a message") {
            Message::Text(text) => return serde_json::from_str(&text).unwrap(),
            Message::Close(frame) => panic!("closed: {frame:?}"),
            _ => {}
        }
    }
}

/// How the server closed the socket.
fn closed(socket: &mut Socket) -> (u16, String) {
    loop {
        match socket.read() {
            Ok(Message::Close(Some(frame))) => {
                return (u16::from(frame.code), frame.reason.to_string());
            }
            Ok(Message::Close(None)) => return (1005, String::new()),
            Ok(_) => {}
            Err(error) => panic!("no close frame: {error}"),
        }
    }
}

/// Pairs through the page's two steps and returns the data socket and its token.
fn paired(phone: &Phone, cid: &str) -> (Socket, String) {
    let code = phone.info().pair_code;
    let mut pairing = ws(phone, &format!("pair={code}&proto=2&cid={cid}"));
    let rotate = next(&mut pairing);
    assert_eq!(rotate["type"], "token_rotate");
    assert_eq!(rotate["gen"], 1);
    let token = rotate["newToken"].as_str().unwrap().to_owned();
    pairing
        .send(Message::Text(r#"{"type":"token_rotate_ack"}"#.into()))
        .unwrap();
    let mut data = ws(phone, &format!("token={token}&proto=2&cid={cid}"));
    assert_eq!(next(&mut data)["type"], "snapshot");
    assert_eq!(next(&mut data)["type"], "permission_snapshot");
    assert_eq!(closed(&mut pairing).0, 1000, "the pairing socket is done");
    (data, token)
}

fn preview(id: &str, state: &str) -> Preview {
    Preview {
        session_id: id.into(),
        agent_id: "claude-code".into(),
        title: "Fix auth bug".into(),
        basename: "project".into(),
        state: state.into(),
        updated_at: 1,
        recent: vec![("PreToolUse".into(), 1, "working".into())],
    }
}

#[test]
fn the_page_is_served_and_nothing_else() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    let (head, body) = get(&phone, "/mobile/");
    assert!(head.starts_with("HTTP/1.1 200"));
    assert!(head.contains("text/html") && head.contains("no-cache"));
    assert!(body.contains("<html lang=\"en\">") && !body.contains("__"));
    assert!(
        get(&phone, "/mobile/app.js")
            .0
            .contains("application/javascript")
    );
    assert!(get(&phone, "/").0.contains("Location: /mobile/"));
    assert!(
        get(&phone, "/mobile/../Cargo.toml")
            .0
            .starts_with("HTTP/1.1 404")
    );
    assert!(
        get(&phone, "/mobile-devices.json")
            .0
            .starts_with("HTTP/1.1 404")
    );
    let (_, info) = get(&phone, "/api/connection-info");
    let info: Value = serde_json::from_str(&info).unwrap();
    assert_eq!(info["status"], "ok");
    assert_eq!(info["port"], phone.port());
    let code = phone.info().pair_code.replace('-', "");
    assert!(
        !info.to_string().contains(&code),
        "the code is only for Settings"
    );
    let shown = phone.info();
    assert_eq!(shown.pair_code.len(), 9);
    assert!(shown.pair_url.ends_with(&format!("/mobile/?pair={code}")));
}

#[test]
fn bad_tokens_and_bad_pairing_are_refused() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    assert_eq!(
        closed(&mut ws(&phone, "token=00112233445566778899aabbccddeeff")),
        (1008, "invalid-token".into())
    );
    assert_eq!(closed(&mut ws(&phone, "")).0, 1008);
    let code = phone.info().pair_code;
    assert_eq!(
        closed(&mut ws(&phone, &format!("pair={code}&cid={CID}"))).0,
        4004,
        "needs proto=2"
    );
    assert_eq!(
        closed(&mut ws(&phone, &format!("pair={code}&proto=2&cid=bad"))).0,
        4004
    );
    assert_eq!(
        closed(&mut ws(&phone, &format!("pair=ZZZZZZZZ&proto=2&cid={CID}"))),
        (4004, "pair-rejected".into())
    );
    assert!(phone.devices().is_empty());
}

#[test]
fn twenty_wrong_codes_from_one_address_stop_the_next_attempt() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    for _ in 0..20 {
        assert_eq!(
            closed(&mut ws(&phone, &format!("pair=ZZZZZZZZ&proto=2&cid={CID}"))).0,
            4004
        );
    }
    let code = phone.info().pair_code;
    assert_eq!(
        closed(&mut ws(&phone, &format!("pair={code}&proto=2&cid={CID}"))),
        (4003, "retry-later".into())
    );
}

#[test]
fn a_paired_phone_gets_snapshots_then_changes() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    phone.sessions(&[preview("abc", "working")]);
    let (mut data, token) = paired(&phone, CID);
    assert_eq!(phone.devices().len(), 1);
    assert!(!phone.devices()[0].pending);

    let mut second = ws(&phone, &format!("token={token}&proto=2&cid={CID}"));
    let snapshot = next(&mut second);
    assert_eq!(snapshot["version"], "v1");
    assert!(snapshot["timestamp"].as_u64().unwrap() > 0);
    assert_eq!(
        snapshot["features"]["permissionPreview"],
        serde_json::json!({"supported": true, "enabled": false})
    );
    let session = &snapshot["sessions"]["abc"];
    assert_eq!(session["title"], "Fix auth bug");
    assert_eq!(session["basename"], "project");
    assert_eq!(session["recentEvents"][0]["event"], "PreToolUse");
    let permissions = next(&mut second);
    assert_eq!(permissions["permissions"], serde_json::json!([]));
    assert_eq!(permissions["feature"]["enabled"], false);

    phone.sessions(&[preview("abc", "thinking")]);
    let state = next(&mut data);
    assert_eq!(state["type"], "state");
    assert_eq!(state["data"]["state"], "thinking");
    assert_eq!(
        next(&mut second)["type"],
        "state",
        "same-device connections coexist"
    );
    phone.sessions(&[preview("abc", "thinking")]);
    phone.sessions(&[]);
    let gone = next(&mut data);
    assert_eq!(
        gone["type"], "session_deleted",
        "an unchanged session sends nothing"
    );
    assert_eq!(gone["sessionId"], "abc");
}

#[test]
fn permissions_are_shown_only_with_consent_and_phones_cannot_decide() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    let (mut data, token) = paired(&phone, CID);
    let shown = Shown {
        request_id: request_id(),
        agent_id: "claude-code".into(),
        tool_name: "Bash".into(),
        summary: "Run the project tests".into(),
        folder: "clawd".into(),
        presented_at: 5,
    };
    assert_eq!(shown.request_id.len(), 32);
    phone.permission_shown(shown.clone());
    // Turning it on reconnects every phone for snapshots made under the new consent.
    phone.set_permissions_shown(true);
    assert_eq!(
        closed(&mut data),
        (4001, "Permission preview consent changed".into())
    );
    let mut data = ws(&phone, &format!("token={token}&proto=2&cid={CID}"));
    assert_eq!(
        next(&mut data)["features"]["permissionPreview"]["enabled"],
        true
    );
    let snapshot = next(&mut data);
    let record = &snapshot["permissions"][0];
    let keys: Vec<&String> = record.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "requestId",
            "agentId",
            "toolName",
            "summary",
            "folder",
            "presentedAt"
        ]
    );
    assert_eq!(record["summary"], "Run the project tests");

    // A phone's answer is ignored.
    let id = shown.request_id.clone();
    let answer =
        format!(r#"{{"type":"permission_response","requestId":"{id}","behavior":"allow"}}"#);
    data.send(Message::Text(answer.into())).unwrap();
    let other = Shown {
        request_id: request_id(),
        ..shown.clone()
    };
    phone.permission_shown(other.clone());
    let upsert = next(&mut data);
    assert_eq!(upsert["type"], "permission_request");
    assert_eq!(upsert["permission"]["requestId"], other.request_id.as_str());
    phone.permission_gone(&id, "resolved", true);
    let dismissed = next(&mut data);
    assert_eq!(dismissed["type"], "permission_dismissed");
    assert_eq!(dismissed["requestId"], id.as_str());
    assert_eq!(dismissed["reason"], "resolved");
    assert_eq!(dismissed["decided"], true);

    phone.set_permissions_shown(false);
    let off = next(&mut data);
    assert_eq!(off["type"], "permission_snapshot");
    assert_eq!(off["feature"]["enabled"], false);
    assert_eq!(off["permissions"], serde_json::json!([]));
}

#[test]
fn a_new_token_is_offered_and_its_first_use_ends_the_old_sockets() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::ZERO);
    let (mut data, first) = paired(&phone, CID);
    let rotate = next(&mut data);
    assert_eq!(rotate["type"], "token_rotate");
    assert_eq!(rotate["gen"], 2);
    let second = rotate["newToken"].as_str().unwrap().to_owned();
    assert_ne!(second, first);
    let mut legacy_style = ws(&phone, &format!("token={first}&cid={CID}"));
    assert_eq!(next(&mut legacy_style)["type"], "snapshot");
    let mut fresh = ws(&phone, &format!("token={second}&proto=2&cid={CID}"));
    assert_eq!(next(&mut fresh)["type"], "snapshot");
    assert_eq!(closed(&mut data), (4002, "token-rotated".into()));
    assert_eq!(
        closed(&mut ws(&phone, &format!("token={first}&proto=2"))).0,
        1008
    );
}

#[test]
fn revoking_and_resetting_close_the_phones() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    let (mut one, token) = paired(&phone, CID);
    let (mut two, _) = paired(&phone, OTHER);
    let id = phone.devices()[0].id.clone();
    phone.revoke(&id).unwrap();
    assert_eq!(closed(&mut one), (1008, "device-revoked".into()));
    assert_eq!(
        closed(&mut ws(&phone, &format!("token={token}&proto=2"))).0,
        1008
    );
    let code = phone.info().pair_code;
    phone.reset().unwrap();
    assert_eq!(closed(&mut two), (1008, "access-reset".into()));
    assert!(phone.devices().is_empty());
    assert_ne!(phone.info().pair_code, code);
}

#[test]
fn more_than_sixty_messages_a_minute_close_the_socket() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    let (mut data, _) = paired(&phone, CID);
    for _ in 0..61 {
        data.send(Message::Text(r#"{"type":"token_rotate_ack"}"#.into()))
            .unwrap();
    }
    assert_eq!(closed(&mut data), (4003, "rate-limit".into()));
    assert_eq!(
        phone.devices().len(),
        1,
        "an acknowledgement changes nothing"
    );
}

#[test]
fn large_frames_are_refused() {
    let folder = Folder::new();
    let phone = start(&folder, Duration::from_secs(3600));
    let (mut data, _) = paired(&phone, CID);
    let _ = data.send(Message::Text("x".repeat(5000).into()));
    let (code, _) = closed(&mut data);
    assert_eq!(CloseCode::from(code), CloseCode::Size);
}
