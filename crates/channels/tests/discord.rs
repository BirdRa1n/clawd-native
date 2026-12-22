//! Discord presence, replaying the original's settings and activity text recorded by
//! `tools/record-channels.cjs`, and the IPC link against a fake Discord socket in a temporary
//! folder.

use channels::discord::{
    self, OP_FRAME, OP_HANDSHAKE, OP_PING, OP_PONG, Presence, Seen, Settings, Timing,
};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn recorded() -> Value {
    serde_json::from_str(include_str!("recorded/discord.json")).unwrap()
}

#[test]
fn settings_match_the_original() {
    let file = recorded();
    let settings = &file["settings"];
    assert_eq!(discord::defaults(), settings["defaults"]);
    let mut count = 0;
    for case in settings["cases"].as_array().unwrap() {
        let input = if case["absent"] == true {
            Value::Null
        } else {
            case["input"].clone()
        };
        assert_eq!(discord::normalize(&input), case["normalized"], "{input}");
        assert_eq!(
            discord::validate(&input).is_ok(),
            case["valid"] == true,
            "{input}"
        );
        count += 1;
    }
    assert!(count > 100);
    for id in settings["ids"].as_array().unwrap() {
        let input = json!({"applicationId": id[0]});
        assert_eq!(discord::normalize(&input)["applicationId"], id[1]);
        assert_eq!(discord::validate(&input).is_ok(), id[2] == true, "{id}");
    }
    for ready in settings["ready"].as_array().unwrap() {
        let result = discord::readiness(&ready[0]);
        assert_eq!(result.is_ok(), ready[1] == true, "{ready}");
        match (result, ready[2].as_str()) {
            (Err(discord::NotReady::Disabled), Some("disabled"))
            | (Err(discord::NotReady::NoAppId), Some("no-app-id")) => {}
            (Ok(s), None) => assert_eq!(s.application_id, ready[3].as_str().unwrap()),
            other => panic!("{other:?}"),
        }
    }
}

/// The original's agent registry names, for the agents in the recording.
fn agent_name(session: &Value) -> String {
    if let Some(name) = session["agentName"].as_str() {
        return name.into();
    }
    match session["agentId"].as_str() {
        Some("claude-code") => "Claude Code".into(),
        Some("codex") => "Codex CLI".into(),
        _ => String::new(),
    }
}

fn seen(session: &Value) -> Seen {
    let folder = match session.get("displayFolder") {
        Some(shown) => shown.as_str().unwrap_or_default(),
        None => session["cwd"].as_str().unwrap_or_default(),
    };
    Seen {
        state: session["state"].as_str().unwrap_or_default().into(),
        badge: session["badge"].as_str().unwrap_or_default().into(),
        completion_ack: session["requiresCompletionAck"] == true,
        agent_id: session["agentId"].as_str().unwrap_or_default().into(),
        agent_name: agent_name(session),
        folder: folder.into(),
        headless: session["headless"] == true,
        hidden: session["hiddenFromHud"] == true,
    }
}

#[test]
fn activity_text_and_the_chosen_session_match_the_original() {
    let file = recorded();
    for case in file["activities"].as_array().unwrap() {
        let session = seen(&case["session"]);
        let settings = Settings {
            show_project: case["showProject"] == true,
            ..Settings::default()
        };
        let activity = discord::activity(Some(&session), &settings, None);
        assert_eq!(activity["details"], case["details"], "{case}");
        assert_eq!(activity["state"], case["state"], "{case}");
        assert_eq!(
            discord::coarse(&session.state),
            case["coarse"].as_str().unwrap()
        );
        assert_eq!(
            discord::image_state(Some(&session)),
            case["image"].as_str().unwrap(),
            "{case}"
        );
        assert_eq!(activity["assets"]["large_image"], "clawd");
        let keys: Vec<&String> = activity.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            ["details", "state", "assets"],
            "nothing else is published"
        );
    }
    for pick in file["picks"].as_array().unwrap() {
        let list: Vec<Seen> = pick[0].as_array().unwrap().iter().map(seen).collect();
        let best =
            discord::dominant(&list).map(|b| list.iter().position(|s| std::ptr::eq(s, b)).unwrap());
        assert_eq!(best.map(|i| i as u64), pick[1].as_u64(), "{pick}");
    }
    let frame = discord::encode(1, &json!({"cmd": "SET_ACTIVITY", "nonce": "n"}));
    let hex: String = frame.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, file["frame"].as_str().unwrap());
}

#[test]
fn the_mirror_changes_only_the_image() {
    let session = Seen {
        state: "juggling".into(),
        agent_name: "Claude Code".into(),
        ..Seen::default()
    };
    let on = Settings {
        mirror: true,
        ..Settings::default()
    };
    let off = discord::activity(Some(&session), &Settings::default(), Some("juggling"));
    let mirrored = discord::activity(Some(&session), &on, None);
    assert_eq!(mirrored["assets"]["large_image"], "clawd-juggling");
    assert_eq!(mirrored["state"], off["state"]);
    assert_eq!(mirrored["state"], "Working", "text keeps the coarse state");
    let visual = discord::activity(Some(&session), &on, Some("mini-peek"));
    assert_eq!(visual["assets"]["large_image"], "clawd-mini-peek");
    let unknown = discord::activity(Some(&session), &on, Some("dizzy"));
    assert_eq!(unknown["assets"]["large_image"], "clawd-juggling");
    let nobody = discord::activity(None, &on, None);
    assert_eq!(
        (nobody["details"].as_str(), nobody["state"].as_str()),
        (Some("Clawd"), Some("Idle"))
    );
}

#[test]
fn frames_survive_split_reads() {
    let mut bytes = discord::encode(OP_FRAME, &json!({"a": 1}));
    bytes.extend(discord::encode(OP_PING, &json!({"b": "é"})));
    let mut buffer = Vec::new();
    let mut frames = Vec::new();
    for chunk in bytes.chunks(3) {
        buffer.extend_from_slice(chunk);
        frames.extend(discord::decode(&mut buffer).unwrap());
    }
    assert_eq!(
        frames,
        [(OP_FRAME, json!({"a": 1})), (OP_PING, json!({"b": "é"}))]
    );
    assert!(buffer.is_empty());
    let mut bad = vec![1, 0, 0, 0, 2, 0, 0, 0, b'{', b'x'];
    assert!(discord::decode(&mut bad).is_err());
}

// ── The link ──

#[cfg(unix)]
use std::os::unix::net::{UnixListener as Listener, UnixStream as Stream};

/// What the tests use of a Unix socket, with named pipes.
#[cfg(windows)]
mod pipes {
    use std::cell::Cell;
    use std::ffi::OsStr;
    use std::fs::File;
    use std::io::{Error, ErrorKind, Read, Result, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_UNLIMITED_INSTANCES, PeekNamedPipe,
    };

    /// One end that a client can take.
    fn free_end(path: &Path) -> Result<File> {
        let name: Vec<u16> = OsStr::new(path).encode_wide().chain([0]).collect();
        // SAFETY: the name ends in zero, and the handle is checked before it is owned.
        unsafe {
            let (all, size) = (PIPE_UNLIMITED_INSTANCES, 65536);
            let pipe = CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                0,
                all,
                size,
                size,
                0,
                null(),
            );
            if pipe == INVALID_HANDLE_VALUE {
                return Err(Error::last_os_error());
            }
            Ok(File::from_raw_handle(pipe))
        }
    }

    pub struct Listener(PathBuf, Cell<Option<File>>);

    impl Listener {
        pub fn bind(path: impl AsRef<Path>) -> Result<Self> {
            let path = path.as_ref().to_owned();
            let end = free_end(&path)?;
            Ok(Self(path, Cell::new(Some(end))))
        }

        pub fn accept(&self) -> Result<(Stream, ())> {
            let end = self.1.take().unwrap();
            // SAFETY: the handle is open while `end` lives.
            let taken = unsafe { ConnectNamedPipe(end.as_raw_handle(), null_mut()) } != 0;
            let error = Error::last_os_error();
            if !taken && error.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
                return Err(error);
            }
            self.1.set(Some(free_end(&self.0)?));
            Ok((Stream(end, None), ()))
        }
    }

    pub struct Stream(File, Option<Duration>);

    impl Stream {
        pub fn set_read_timeout(&mut self, wait: Option<Duration>) -> Result<()> {
            self.1 = wait;
            Ok(())
        }
    }

    impl Read for Stream {
        fn read(&mut self, into: &mut [u8]) -> Result<usize> {
            let started = Instant::now();
            loop {
                let mut count = 0;
                let pipe = self.0.as_raw_handle();
                // SAFETY: the handle is open, and what is null is not asked for.
                let asked = unsafe {
                    PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut count, null_mut())
                };
                match (asked, count) {
                    (0, _) => return Ok(0),
                    (_, 0) if self.1.is_some_and(|wait| started.elapsed() >= wait) => {
                        return Err(ErrorKind::TimedOut.into());
                    }
                    (_, 0) => std::thread::sleep(Duration::from_millis(5)),
                    _ => return self.0.read(into),
                }
            }
        }
    }

    impl Write for Stream {
        fn write(&mut self, bytes: &[u8]) -> Result<usize> {
            self.0.write(bytes)
        }

        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }
}
#[cfg(windows)]
use pipes::{Listener, Stream};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).unwrap();
        let name: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        // Short: a socket path has a small length limit.
        let path = std::env::temp_dir().join(format!("cd-{name}"));
        // On Windows only the name of a pipe.
        #[cfg(windows)]
        let path = PathBuf::from(r"\\.\pipe").join(path.file_name().unwrap());
        #[cfg(unix)]
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Peer(Stream, Vec<u8>);

impl Peer {
    fn frame(&mut self) -> (i32, Value) {
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(frame) = discord::decode(&mut self.1).unwrap().into_iter().next() {
                return frame;
            }
            assert!(Instant::now() < until, "no frame");
            let mut chunk = [0u8; 4096];
            match self.0.read(&mut chunk) {
                Ok(0) => panic!("closed"),
                Ok(n) => self.1.extend_from_slice(&chunk[..n]),
                Err(_) => {}
            }
        }
    }

    /// Nothing more within `wait`.
    fn quiet(&mut self, wait: Duration) -> bool {
        self.0.set_read_timeout(Some(wait)).unwrap();
        let mut chunk = [0u8; 64];
        let result = !matches!(self.0.read(&mut chunk), Ok(n) if n > 0);
        self.0
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        result
    }

    fn send(&mut self, op: i32, data: &Value) {
        self.0.write_all(&discord::encode(op, data)).unwrap();
    }

    fn ready(&mut self) -> Value {
        let (op, hello) = self.frame();
        assert_eq!(op, OP_HANDSHAKE);
        self.send(
            OP_FRAME,
            &json!({"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1}}),
        );
        hello
    }

    fn activity(&mut self) -> Value {
        loop {
            let (op, data) = self.frame();
            if op == OP_FRAME && data["cmd"] == "SET_ACTIVITY" {
                assert_eq!(data["args"]["pid"], std::process::id());
                assert!(data["nonce"].as_str().is_some_and(|n| n.len() == 32));
                return data["args"]["activity"].clone();
            }
        }
    }
}

fn accept(listener: &Listener) -> Peer {
    #[cfg_attr(unix, allow(unused_mut))]
    let (mut stream, _) = listener.accept().unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    Peer(stream, Vec::new())
}

fn timing() -> Timing {
    Timing {
        interval: Duration::from_millis(400),
        ready: Duration::from_millis(500),
        retry: Duration::from_millis(50),
        retry_max: Duration::from_millis(200),
    }
}

fn settings(id: &str) -> Settings {
    Settings {
        enabled: true,
        application_id: id.into(),
        show_project: false,
        mirror: false,
    }
}

fn working(name: &str) -> Seen {
    Seen {
        state: "working".into(),
        agent_name: name.into(),
        folder: "/home/me/secret".into(),
        ..Seen::default()
    }
}

#[test]
fn it_finds_the_socket_says_hello_and_shows_the_busiest_session() {
    let folder = Folder::new();
    let listener = Listener::bind(folder.0.join("discord-ipc-1")).unwrap();
    let paths = vec![
        folder.0.join("discord-ipc-0"),
        folder.0.join("discord-ipc-1"),
    ];
    let presence = Presence::start(settings("12345678901234567"), paths, timing());
    presence.sessions(vec![
        Seen {
            state: "idle".into(),
            ..Seen::default()
        },
        working("Claude Code"),
    ]);
    let mut peer = accept(&listener);
    let hello = peer.ready();
    assert_eq!(hello, json!({"v": 1, "client_id": "12345678901234567"}));
    let activity = peer.activity();
    assert_eq!(activity["details"], "Claude Code");
    assert_eq!(activity["state"], "Working");
    assert!(
        !activity.to_string().contains("secret"),
        "no folder without consent"
    );
    let start = activity["timestamps"]["start"].as_u64().unwrap();
    assert!(start > 0);

    // Two quick changes: only the last goes, after the interval.
    presence.sessions(vec![Seen {
        state: "thinking".into(),
        ..working("Claude Code")
    }]);
    presence.sessions(vec![Seen {
        state: "error".into(),
        ..working("Claude Code")
    }]);
    let sent_at = Instant::now();
    let next = peer.activity();
    assert_eq!(next["state"], "Waiting for input");
    assert!(
        sent_at.elapsed() >= Duration::from_millis(250),
        "{:?}",
        sent_at.elapsed()
    );
    assert_eq!(next["timestamps"]["start"], start);
    // The same activity again sends nothing.
    presence.sessions(vec![Seen {
        state: "error".into(),
        ..working("Claude Code")
    }]);
    assert!(peer.quiet(Duration::from_millis(700)));

    peer.send(OP_PING, &json!({"x": 1}));
    assert_eq!(peer.frame(), (OP_PONG, json!({"x": 1})));

    drop(presence);
    assert_eq!(peer.activity(), Value::Null, "quitting clears the presence");
}

#[test]
fn a_dropped_link_reconnects_and_shows_the_same_presence() {
    let folder = Folder::new();
    let path = folder.0.join("discord-ipc-0");
    let listener = Listener::bind(&path).unwrap();
    let presence = Presence::start(settings("12345678901234567"), vec![path], timing());
    presence.sessions(vec![working("Codex CLI")]);
    let mut peer = accept(&listener);
    peer.ready();
    let first = peer.activity();
    drop(peer);
    let mut again = accept(&listener);
    again.ready();
    let replayed = again.activity();
    assert_eq!(replayed, first);
}

#[test]
fn no_ready_means_retry_and_a_new_application_id_reconnects() {
    let folder = Folder::new();
    let path = folder.0.join("discord-ipc-0");
    let listener = Listener::bind(&path).unwrap();
    let presence = Presence::start(settings("12345678901234567"), vec![path], timing());
    let mut silent = accept(&listener);
    assert_eq!(silent.frame().0, OP_HANDSHAKE);
    // No READY: the link gives up and dials again.
    let mut peer = accept(&listener);
    peer.ready();
    peer.activity();
    presence.configure(settings("76543210987654321"));
    let mut fresh = accept(&listener);
    assert_eq!(fresh.ready()["client_id"], "76543210987654321");
    fresh.activity();
    drop(silent);
}

#[test]
fn without_discord_it_keeps_trying_quietly() {
    let folder = Folder::new();
    let path = folder.0.join("discord-ipc-0");
    let presence = Presence::start(settings("12345678901234567"), vec![path.clone()], timing());
    presence.sessions(vec![working("Claude Code")]);
    std::thread::sleep(Duration::from_millis(300));
    let listener = Listener::bind(&path).unwrap();
    let mut peer = accept(&listener);
    peer.ready();
    assert_eq!(peer.activity()["state"], "Working");
}

#[test]
fn candidate_paths_cover_ten_sockets_in_each_place() {
    let paths = discord::socket_paths();
    if cfg!(windows) {
        assert_eq!(paths.len(), 10);
        assert_eq!(paths[9], PathBuf::from(r"\\?\pipe\discord-ipc-9"));
        return;
    }
    assert_eq!(paths.len(), 30);
    assert!(paths[0].ends_with("discord-ipc-0") && paths[9].ends_with("discord-ipc-9"));
    assert!(
        paths[10]
            .to_string_lossy()
            .contains("app/com.discordapp.Discord")
    );
}
