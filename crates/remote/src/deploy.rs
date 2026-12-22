//! Puts our hooks in the agents of another computer, and takes them away.
//!
//! The agents' files are copied to a temporary folder here, changed by the same installers used
//! on this Mac, and written back only if nobody changed them meanwhile.

use crate::profile::Profile;
use crate::ssh::{self, Reason};
use agents::{claude, install};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const FIND_NODE: &str = include_str!("find-node.sh");
const FILES: &str = include_str!("files.js");
const LIMIT: Duration = Duration::from_secs(60);
const MAX_ANSWER: u64 = 32 * 1024 * 1024;
const ANSWER: &str = "clawd-native-answer:";
const FOLDER: &str = ".clawd-native";
const CLAUDE_FILE: &str = ".claude/settings.json";
const RELAY: &str = include_str!("../../../hooks/clawd-native-relay.js");
/// The tools that can be given a folder of their own, and what names it to them.
const ISOLATED: [(&str, &str, &str); 3] = [
    ("claude-code", "claude", "CLAUDE_CONFIG_DIR"),
    ("codex", "codex", "CODEX_HOME"),
    ("copilot-cli", "copilot", "COPILOT_HOME"),
];

/// The agents that are followed there.
/// Hermes Agent too, by a plugin of its own.
pub const AGENTS: [&str; 6] = [
    "claude-code",
    "codex",
    "gemini-cli",
    "cursor-agent",
    "copilot-cli",
    "qwen-code",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    /// `ssh` did not get there.
    Ssh(Reason),
    NoNode,
    /// An agent's file changed while we worked. Nothing was written.
    Changed(String),
    /// Something else, in the words of whoever failed.
    Other(String),
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Other(error.to_string())
    }
}

/// What was done.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub agents: Vec<&'static str>,
    /// An agent's file that was left alone, and why.
    pub skipped: Vec<(&'static str, String)>,
    /// Where the programs that start the tools with settings of their own are.
    pub starters: Option<PathBuf>,
}

pub struct Remote<'a> {
    /// `/usr/bin/ssh`, except in tests.
    pub program: &'a Path,
    pub profile: &'a Profile,
    /// Also Claude Code's status line, for the owner's limits, unless there is one already.
    pub line: bool,
}

type Files = BTreeMap<PathBuf, Vec<u8>>;

impl Remote<'_> {
    /// Writes our scripts and adds the hooks to the agents that are there. `secret` is what the
    /// ingress asks for.
    pub fn install(&self, secret: &str) -> Result<Done, Problem> {
        if secret.len() != 32 || !secret.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Problem::Other("not a secret".into()));
        }
        self.change(Some(secret))
    }

    /// Removes the hooks and our scripts.
    pub fn uninstall(&self) -> Result<Done, Problem> {
        self.change(None)
    }

    fn change(&self, secret: Option<&str>) -> Result<Done, Problem> {
        let node = self.find_node()?;
        let isolated = self.profile.isolated;
        let agents = AGENTS.into_iter().filter(|agent| {
            // The others would go on using the account's own folders.
            !isolated || ISOLATED.iter().any(|(id, ..)| id == agent)
        });
        let agents: Vec<_> = agents.collect();
        let root = self.profile.root();
        let wanted: Vec<_> = agents.iter().map(|agent| file_of(agent)).collect();
        let answer = self.files(&node, &json!({ "root": root, "read": wanted }))?;
        let home = PathBuf::from(answer["home"].as_str().unwrap_or_default());
        if !is_absolute_there(&home) {
            return Err(Problem::Other("no home folder there".into()));
        }
        let stage = Stage::new()?;
        for folder in answer["folders"].as_array().into_iter().flatten() {
            fs::create_dir_all(stage.0.join(inside(folder)?))?;
        }
        let mut before = Files::new();
        for file in answer["files"].as_array().into_iter().flatten() {
            let path = inside(&file["path"])?;
            let text = file["text"].as_str().unwrap_or_default();
            before.insert(path.clone(), text.into());
            let ours = without_secret(text);
            fs::write(stage.0.join(path), ours)?;
        }
        let staged = read_all(&stage.0)?;

        let mut done = Done::default();
        for agent in agents {
            let change = match secret {
                Some(_) => add(agent, &stage.0, &home, &node, self.line),
                None => remove(agent, &stage.0),
            };
            match change {
                Ok(true) => done.agents.push(agent),
                Ok(false) => {}
                Err(error) => done.skipped.push((agent, error.to_string())),
            }
        }
        if let Some(secret) = secret {
            claude::write_script(&stage.0)?;
            install::write_scripts(&stage.0)?;
            let about = json!({ "app": "clawd-native", "port": self.profile.remote_port, "secret": secret });
            fs::write(stage.0.join(FOLDER).join("remote.json"), about.to_string())?;
            let hooks = stage.0.join(FOLDER).join("hooks");
            fs::write(hooks.join("clawd-native-relay.js"), RELAY)?;
            fs::write(
                hooks.join("clawd-native-relay.sh"),
                relay_starter(&home, &node, isolated),
            )?;
            if isolated {
                fs::create_dir_all(stage.0.join("bin"))?;
                for (agent, program, variable) in ISOLATED {
                    if done.agents.contains(&agent) {
                        let folder = home.join(folder_of(agent));
                        let text = starter(&home, program, variable, &folder);
                        fs::write(stage.0.join("bin").join(program), text)?;
                    }
                }
                done.starters = Some(there(&home.join("bin")));
            }
        }

        let after = read_all(&stage.0)?;
        let mut writes = Vec::new();
        for (path, bytes) in &after {
            let bytes = match secret {
                Some(secret) => with_secret(bytes, self.profile.remote_port, secret),
                None => bytes.clone(),
            };
            // What we did not touch stays as it is, unless the address in it moved.
            let same = before.get(path) == Some(&bytes);
            if same || (secret.is_none() && staged.get(path) == Some(&after[path])) {
                continue;
            }
            writes.push(json!({
                "path": there(path),
                "text": String::from_utf8_lossy(&bytes),
                "private": secret.is_some_and(|secret| contains(&bytes, secret)),
                "ours": path.starts_with(FOLDER) || path.starts_with("bin"),
                "runs": path.starts_with("bin"),
                "before": before.get(path).map(|bytes| String::from_utf8_lossy(bytes)),
            }));
        }
        for path in staged.keys().filter(|path| !after.contains_key(*path)) {
            let text = String::from_utf8_lossy(&before[path]);
            writes.push(json!({ "path": there(path), "text": null, "before": text }));
        }
        let answer = self.files(
            &node,
            &json!({ "root": root, "write": writes, "clean": secret.is_none() }),
        )?;
        if let Some(path) = answer["changed"].as_str() {
            return Err(Problem::Changed(path.into()));
        }
        if !isolated {
            self.change_hermes(&node, secret.is_some(), &mut done);
        }
        Ok(done)
    }

    /// Its own command there turns the plugin on or off. A failure does not undo the others.
    fn change_hermes(&self, node: &Path, enable: bool, done: &mut Done) {
        const HERMES: &str = "hermes";
        let (plugin, marker, files) = agents::cli_plugins::hermes_plugin();
        let asked = json!({ "root": "", "hermes": {
            "enable": enable,
            "plugin": plugin,
            "marker": marker,
            "files": files.iter().map(|(name, text)| json!([name, text])).collect::<Vec<_>>(),
        }});
        match self.files(node, &asked) {
            Ok(answer) if answer["done"] == true => done.agents.push(HERMES),
            Ok(answer) => {
                if let Some(error) = answer["failed"].as_str() {
                    done.skipped.push((HERMES, error.into()));
                }
            }
            Err(Problem::Other(error)) => done.skipped.push((HERMES, error)),
            Err(error) => done.skipped.push((HERMES, format!("{error:?}"))),
        }
    }

    fn find_node(&self) -> Result<PathBuf, Problem> {
        let answer = self.run("sh -s", FIND_NODE)?;
        let node = PathBuf::from(answer);
        let text = node.to_string_lossy();
        let odd = |c: char| c.is_control() || c == '\'' || c == '\\';
        // It goes into a command there.
        if !is_absolute_there(&node) || text.contains(odd) {
            return Err(Problem::NoNode);
        }
        Ok(node)
    }

    fn files(&self, node: &Path, asked: &Value) -> Result<Value, Problem> {
        let program = FILES.replacen("ASKED", &asked.to_string(), 1);
        let answer = self.run(&format!("'{}' -", node.display()), &program)?;
        let answer: Value =
            serde_json::from_str(&answer).map_err(|error| Problem::Other(error.to_string()))?;
        match answer["error"].as_str() {
            Some(error) => Err(Problem::Other(error.into())),
            None => Ok(answer),
        }
    }

    /// Runs a command there with this input. Gives what follows our mark in its output: a
    /// login there may say other things first.
    fn run(&self, command: &str, input: &str) -> Result<String, Problem> {
        let mut arguments = ssh::arguments(self.profile, &[]);
        arguments.push(command.into());
        let mut command = Command::new(self.program);
        agents::without_window(&mut command);
        let mut child = command
            .args(arguments)
            .env("LC_ALL", "C")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (stdin, stdout, stderr) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take());
        let input = input.to_owned();
        // A failure here shows as a missing answer.
        std::thread::spawn(move || stdin.map(|mut pipe| pipe.write_all(input.as_bytes())));
        let output = std::thread::spawn(move || read_pipe(stdout));
        let errors = std::thread::spawn(move || read_pipe(stderr));
        let started = Instant::now();
        while child.try_wait()?.is_none() {
            if started.elapsed() > LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Problem::Ssh(Reason::Network));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let code = child.wait()?.code();
        let output = output.join().unwrap_or_default();
        let errors = errors.join().unwrap_or_default();
        if let Some(at) = output.rfind(ANSWER) {
            let answer = &output[at + ANSWER.len()..];
            return Ok(answer.lines().next().unwrap_or_default().trim().into());
        }
        // `ssh`'s own failures.
        if code == Some(255) {
            return Err(Problem::Ssh(ssh::reason(&errors)));
        }
        let last = errors.lines().rfind(|line| !line.trim().is_empty());
        Err(Problem::Other(last.unwrap_or("no answer").trim().into()))
    }
}

fn read_pipe(pipe: Option<impl Read>) -> String {
    let mut bytes = Vec::new();
    if let Some(pipe) = pipe {
        let _ = pipe.take(MAX_ANSWER).read_to_end(&mut bytes);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Our copy of the home folder there. Only the owner can look into it.
struct Stage(PathBuf);

impl Stage {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("clawd-native-remote-{}-{number}", std::process::id());
        let path = std::env::temp_dir().join(name);
        // Fails if someone made it first.
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut maker = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
        maker.create(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A path of the other computer, which has `/` between its folders whatever this one has.
fn there(path: &Path) -> PathBuf {
    if cfg!(windows) {
        path.to_string_lossy().replace('\\', "/").into()
    } else {
        path.into()
    }
}

/// Windows would want a drive.
fn is_absolute_there(path: &Path) -> bool {
    path.to_str().is_some_and(|text| {
        // A name may have this sign there, and here it could not be told from a folder.
        text.starts_with('/') && !(cfg!(windows) && text.contains('\\'))
    })
}

fn quoted(path: &Path) -> String {
    format!(
        "'{}'",
        there(path).display().to_string().replace('\'', "'\\''")
    )
}

/// Starts the relay with the Node.js found when the hooks went in. Without it the forwarding
/// goes on by itself.
fn relay_starter(home: &Path, node: &Path, isolated: bool) -> String {
    let script = home.join(FOLDER).join("hooks/clawd-native-relay.js");
    let (node, script) = (quoted(node), quoted(&script));
    let sessions = if isolated {
        format!(" {}", quoted(&home.join(".codex/sessions")))
    } else {
        String::new()
    };
    format!(
        "# Made by clawd-native. Runs while its connection lives.\n\
         [ -x {node} ] && exec {node} {script} \"$1\"{sessions}\n\
         [ \"$1\" = 0 ] && {{ echo {}; exec cat; }}\n\
         echo '{}' >&2\nexit 1\n",
        ssh::READY,
        ssh::OLD_HOOKS
    )
}

/// Starts the account's own program with a folder of settings that is only this profile's.
fn starter(home: &Path, program: &str, variable: &str, folder: &Path) -> String {
    let (bin, folder) = (quoted(&home.join("bin")), quoted(folder));
    format!(
        "#!/bin/sh\n# Made by clawd-native: {program} with settings, login and hooks of its own.\n\
         PATH=$(printf %s \"$PATH\" | tr : '\\n' | grep -vxF {bin} | paste -sd : -)\n\
         export PATH\n{variable}={folder}\nexport {variable}\nexec {program} \"$@\"\n"
    )
}

fn folder_of(agent: &str) -> &'static str {
    install::find(agent).map_or(".claude", |integration| integration.folder)
}

fn file_of(agent: &str) -> &'static str {
    install::find(agent).map_or(CLAUDE_FILE, |integration| integration.file)
}

/// A path that the other computer named, which must stay in its home folder.
fn inside(value: &Value) -> Result<PathBuf, Problem> {
    let path = PathBuf::from(value.as_str().unwrap_or_default());
    if cfg!(windows) && path.to_string_lossy().contains(['\\', ':']) {
        return Err(Problem::Other(
            "a path from there that Windows cannot keep".into(),
        ));
    }
    let mut parts = path.components().peekable();
    if parts.peek().is_none() || !parts.all(|part| matches!(part, Component::Normal(_))) {
        return Err(Problem::Other("a strange path from there".into()));
    }
    Ok(path)
}

fn is_elsewhere(agent: &str) -> bool {
    // It would move the copy's folder to this Mac's own.
    let moved = |name| std::env::var_os(name).is_some();
    (agent == "codex" && moved("CODEX_HOME")) || (agent == "kimi-cli" && moved("KIMI_CODE_HOME"))
}

fn add(
    agent: &'static str,
    stage: &Path,
    home: &Path,
    node: &Path,
    line: bool,
) -> io::Result<bool> {
    if is_elsewhere(agent) {
        return Err(io::Error::other(
            "its folder is set to another one on this Mac",
        ));
    }
    let Some(integration) = install::find(agent) else {
        let claude_home = stage.join(".claude");
        if !claude_home.is_dir() {
            return Ok(false);
        }
        let hook = claude::Hook {
            node: node.into(),
            script: there(&claude::script_path(home)),
            version: None,
            start: None,
        };
        claude::install(&claude_home, &hook)?;
        let other = claude::status_line(&claude_home)? == claude::StatusLine::Other;
        if line && !other {
            claude::install_status_line_for(&claude_home, stage, home, node)?;
        } else if !line {
            claude::uninstall_status_line(&claude_home, stage)?;
        }
        return Ok(true);
    };
    if !stage.join(integration.folder).is_dir() {
        return Ok(false);
    }
    let command = install::Command {
        node: node.into(),
        script: there(&install::script_path(home)),
        agent: integration.agent,
    };
    match integration.install(stage, &command)? {
        Some(warning) => Err(io::Error::other(warning)),
        None => Ok(true),
    }
}

fn remove(agent: &str, stage: &Path) -> io::Result<bool> {
    if is_elsewhere(agent) {
        return Err(io::Error::other(
            "its folder is set to another one on this Mac",
        ));
    }
    match install::find(agent) {
        None if stage.join(CLAUDE_FILE).is_file() => {
            let claude_home = stage.join(".claude");
            // First: the file is given back as it was only when nothing else of ours is in it.
            claude::uninstall_status_line(&claude_home, stage)?;
            claude::uninstall(&claude_home)?;
        }
        Some(integration) if stage.join(integration.folder).is_dir() => {
            integration.uninstall(stage)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn contains(bytes: &[u8], text: &str) -> bool {
    String::from_utf8_lossy(bytes).contains(text)
}

/// The app's address, which the installers know, becomes the tunnel's.
fn with_secret(bytes: &[u8], port: u16, secret: &str) -> Vec<u8> {
    let plain = format!("\"{}\"", install::PERMISSION_URL);
    let guarded = format!("\"http://127.0.0.1:{port}/permission/{secret}\"");
    match std::str::from_utf8(bytes) {
        Ok(text) => text.replace(&plain, &guarded).into(),
        Err(_) => bytes.into(),
    }
}

/// And back, whatever its port and secret were.
fn without_secret(text: &str) -> String {
    const START: &str = "\"http://127.0.0.1:";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(START) {
        let (before, found) = rest.split_at(at);
        out.push_str(before);
        let inner = &found[START.len()..];
        let is_ours = inner.split_once('"').is_some_and(|(address, _)| {
            address
                .split_once("/permission/")
                .is_some_and(|(port, secret)| {
                    (port.parse()).is_ok_and(|port: u16| crate::profile::PORTS.contains(&port))
                        && secret.len() == 32
                        && secret.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
        });
        if is_ours {
            let end = inner.find('"').unwrap_or_default();
            out.push_str(&format!("\"{}\"", install::PERMISSION_URL));
            rest = &inner[end + 1..];
        } else {
            out.push_str(START);
            rest = inner;
        }
    }
    out.push_str(rest);
    out
}

fn read_all(root: &Path) -> io::Result<Files> {
    fn walk(root: &Path, folder: &Path, out: &mut Files) -> io::Result<()> {
        for item in fs::read_dir(folder)? {
            let path = item?.path();
            if path.is_dir() {
                walk(root, &path, out)?;
            } else if let Ok(inner) = path.strip_prefix(root) {
                out.insert(inner.into(), fs::read(&path)?);
            }
        }
        Ok(())
    }
    let mut out = Files::new();
    walk(root, root, &mut out)?;
    Ok(out)
}

/// A new secret for a profile: 32 hex digits from the system.
pub fn new_secret() -> io::Result<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Whether only its owner can read a file. For tests.
#[cfg(unix)]
#[doc(hidden)]
pub fn is_private(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|it| it.permissions().mode() & 0o077 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever this computer is, the other one is a Unix one.
    #[test]
    fn what_goes_there_has_the_paths_of_there() {
        let stage = Stage::new().unwrap();
        for folder in [".claude", ".codex", ".gemini", ".cursor", ".qwen"] {
            fs::create_dir_all(stage.0.join(folder)).unwrap();
        }
        let (home, node) = (Path::new("/home/a b"), Path::new("/usr/bin/node"));
        for agent in [
            "claude-code",
            "codex",
            "gemini-cli",
            "cursor-agent",
            "qwen-code",
        ] {
            if !is_elsewhere(agent) {
                assert!(add(agent, &stage.0, home, node, true).unwrap(), "{agent}");
            }
        }
        let mut all = String::new();
        for (path, bytes) in read_all(&stage.0).unwrap() {
            let path = there(&path).display().to_string();
            assert!(!path.contains('\\'), "{path}");
            if !path.starts_with(FOLDER) {
                all += &String::from_utf8_lossy(&bytes);
            }
        }
        assert!(all.contains("/home/a b/.clawd-native/hooks/clawd-native-hook.js"));
        assert!(all.contains("/home/a b/.clawd-native/hooks/clawd-native-agent-hook.js"));
        let odd = [
            "b\\\\.clawd",
            "native\\\\hooks",
            "hooks\\\\clawd",
            "powershell",
        ];
        assert!(!odd.iter().any(|odd| all.contains(odd)), "{all}");

        let relay = relay_starter(home, node, true);
        assert!(relay.contains("'/home/a b/.clawd-native/hooks/clawd-native-relay.js'"));
        assert!(relay.contains("'/home/a b/.codex/sessions'"));
        let own = starter(home, "claude", "CLAUDE_CONFIG_DIR", &home.join(".claude"));
        assert!(own.contains("grep -vxF '/home/a b/bin'"));
        assert!(own.contains("CLAUDE_CONFIG_DIR='/home/a b/.claude'"));
    }

    #[test]
    fn a_path_of_there_needs_no_drive() {
        assert!(is_absolute_there(Path::new("/home/me")));
        assert!(!is_absolute_there(Path::new("home/me")));
        assert!(!is_absolute_there(Path::new("")));
        assert!(!is_absolute_there(Path::new(r"C:\Users\me")));
    }
}
