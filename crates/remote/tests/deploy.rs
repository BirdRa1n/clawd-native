//! Hooks put on "another computer": a made-up `ssh` that runs the command in a temporary home.

use remote::deploy::{Problem, Remote, is_private, new_secret};
use remote::profile::Profile;
use remote::ssh::Reason;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::{Command, Stdio};

const SECRET: &str = "0123456789abcdef0123456789abcdef";

struct There {
    folder: PathBuf,
    home: PathBuf,
    profile: Profile,
}

impl Drop for There {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl There {
    /// `before` runs there ahead of each command.
    fn new(name: &str, before: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("clawd-deploy-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        // A name that a careless command would break.
        fs::create_dir_all(folder.join("a home")).unwrap();
        let folder = fs::canonicalize(folder).unwrap();
        let home = folder.join("a home");
        let program = folder.join("ssh");
        let text = format!(
            "#!/bin/sh\nfor command; do :; done\nunset CODEX_HOME\nexport HOME='{0}'\ncd \"$HOME\"\necho 'Welcome!'\n{before}\nexec sh -c \"$command\"\n",
            home.display()
        );
        fs::write(&program, text).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        let profile = json!({ "id": "a", "label": "x", "host": "box", "remoteForwardPort": 23435 });
        let profile = Profile::parse(&profile).unwrap();
        Self {
            folder,
            home,
            profile,
        }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.home.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn with<T>(&self, act: impl Fn(&Remote) -> T) -> T {
        let program = self.folder.join("ssh");
        act(&Remote {
            program: &program,
            profile: &self.profile,
        })
    }
}

fn read(path: &PathBuf) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn hooks_go_in_and_every_file_comes_back() {
    let there = There::new("whole", "");
    let claude_text = "{\"model\": \"opus\",   \"note\": \"é 'x' $HOME `ls`\"}";
    let claude = there.write(".claude/settings.json", claude_text);
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o644)).unwrap();
    let codex = there.write(".codex/config.toml", "model = \"x\"\n");
    // A link, as people who keep their settings elsewhere have.
    let real = there.write("dotfiles/gemini.json", "{\"theme\": 1}");
    fs::create_dir_all(there.home.join(".gemini")).unwrap();
    symlink(&real, there.home.join(".gemini/settings.json")).unwrap();

    let done = there.with(|remote| remote.install(SECRET)).unwrap();
    assert_eq!(done.agents, ["claude-code", "codex", "gemini-cli"]);
    assert!(done.skipped.is_empty());
    let text = read(&claude);
    assert!(text.contains(&format!("http://127.0.0.1:23435/permission/{SECRET}")));
    assert!(!text.contains("23433"));
    assert!(
        text.contains(
            there
                .home
                .join(".clawd-native/hooks/clawd-native-hook.js")
                .to_str()
                .unwrap()
        )
    );
    assert!(is_private(&claude));
    assert!(read(&codex).contains("hooks = true"));
    assert!(read(&real).contains("clawd-native-agent-hook.js"));
    assert!(there.home.join(".gemini/settings.json").is_symlink());
    let about = there.home.join(".clawd-native/remote.json");
    let value: Value = serde_json::from_str(&read(&about)).unwrap();
    assert_eq!(value["port"], 23435);
    assert!(is_private(&about));

    // Again with another secret: one address, not two.
    let other = new_secret().unwrap();
    assert_ne!(other, new_secret().unwrap());
    there.with(|remote| remote.install(&other)).unwrap();
    assert!(!read(&claude).contains(SECRET));
    assert_eq!(read(&claude).matches("/permission/").count(), 1);

    there.with(|remote| remote.uninstall()).unwrap();
    assert_eq!(read(&claude), claude_text);
    assert_eq!(read(&codex), "model = \"x\"\n");
    assert_eq!(read(&real), "{\"theme\": 1}");
    assert!(!there.home.join(".clawd-native").exists());
    let left: Vec<_> = fs::read_dir(there.home.join(".claude")).unwrap().collect();
    assert_eq!(left.len(), 1, "{left:?}");
}

#[test]
fn a_file_we_cannot_read_is_skipped_and_the_others_go_on() {
    let there = There::new("broken", "");
    let claude = there.write(".claude/settings.json", "{ // mine\n}");
    there.write(".qwen/settings.json", "{}");
    let done = there.with(|remote| remote.install(SECRET)).unwrap();
    assert_eq!(done.agents, ["qwen-code"]);
    assert_eq!(done.skipped[0].0, "claude-code");
    assert_eq!(read(&claude), "{ // mine\n}");
}

#[test]
fn a_file_changed_meanwhile_is_not_written_over() {
    // The third command is the one that writes.
    let before = "echo x >> ../count\n[ $(wc -l < ../count) -eq 3 ] && echo '{\"new\": 1}' > .claude/settings.json";
    let there = There::new("race", before);
    let claude = there.write(".claude/settings.json", "{}");
    let found = there.with(|remote| remote.install(SECRET));
    assert_eq!(found, Err(Problem::Changed(".claude/settings.json".into())));
    assert_eq!(read(&claude), "{\"new\": 1}\n");
    assert!(!there.home.join(".clawd-native").exists());
}

#[test]
fn failures_are_told_apart() {
    let there = There::new(
        "refused",
        "echo 'Permission denied (publickey).' >&2; exit 255",
    );
    let found = there.with(|remote| remote.install(SECRET));
    assert_eq!(found, Err(Problem::Ssh(Reason::Refused)));
    let there = There::new("nonode", "echo clawd-native-answer:; exit 0");
    assert_eq!(
        there.with(|remote| remote.install(SECRET)),
        Err(Problem::NoNode)
    );
    assert!(there.with(|remote| remote.install("short")).is_err());
}

/// The installed scripts, run there, reach the tunnel's end with the secret.
#[test]
fn the_hooks_there_use_the_tunnel() {
    let mut there = There::new("post", "");
    there.write(".claude/settings.json", "{}");
    let listener = (23434..=23437)
        .find_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
        .expect("a free port");
    there.profile.remote_port = listener.local_addr().unwrap().port();
    there.with(|remote| remote.install(SECRET)).unwrap();
    for arguments in [
        vec!["clawd-native-hook.js", "UserPromptSubmit"],
        vec!["clawd-native-agent-hook.js", "gemini-cli", "BeforeAgent"],
    ] {
        let script = there.home.join(".clawd-native/hooks").join(arguments[0]);
        let mut child = Command::new("node")
            .arg(script)
            .args(&arguments[1..])
            .env("HOME", &there.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let input = br#"{"session_id":"s1","cwd":"/w/api"}"#;
        child.stdin.take().unwrap().write_all(input).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        let mut head = [0; 512];
        let count = stream.read(&mut head).unwrap();
        let head = String::from_utf8_lossy(&head[..count]).into_owned();
        assert!(
            head.starts_with(&format!("POST /state/{SECRET} HTTP/1.1")),
            "{head}"
        );
        drop(stream);
        child.wait().unwrap();
    }
}
