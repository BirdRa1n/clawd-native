use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// A release such as 2.1.280.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Finds the first `a.b.c` in a text.
    pub(crate) fn find(text: &str) -> Option<Self> {
        text.split(|c: char| !c.is_ascii_digit() && c != '.')
            .find_map(|word| {
                let mut parts = word.split('.').map(str::parse);
                match (parts.next(), parts.next(), parts.next()) {
                    (Some(Ok(a)), Some(Ok(b)), Some(Ok(c))) => Some(Self(a, b, c)),
                    _ => None,
                }
            })
    }
}

/// Where programs usually are. An app opened from the Finder gets a short `PATH`.
pub fn search_folders(home: &Path) -> Vec<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut folders: Vec<_> = std::env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .collect();
    folders.extend([
        home.join(".local/bin"),
        home.join(".claude/local"),
        "/opt/homebrew/bin".into(),
        "/usr/local/bin".into(),
    ]);
    folders
}

pub(crate) fn version(program: &Path, folders: &[PathBuf]) -> Option<Version> {
    let mut command = Command::new(program);
    command.arg("--version").stdin(Stdio::null());
    // Scripts look for their own interpreter.
    if let Ok(path) = std::env::join_paths(folders) {
        command.env("PATH", path);
    }
    let output = command.output().ok()?;
    Version::find(&String::from_utf8_lossy(&output.stdout))
}

/// Runs a program without input, and stops it when it takes longer than `wait`.
pub(crate) fn run(command: &mut Command, wait: Duration) -> io::Result<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    // Read while it runs: a full pipe would stop it. What it leaves running may keep the pipe
    // open, so these threads are not waited for longer than a moment.
    fn read(from: Option<impl Read + Send + 'static>) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(from) = from {
                let _ = from.take(1024 * 1024).read_to_end(&mut bytes);
            }
            let _ = send.send(bytes);
        });
        receive
    }
    let stdout = read(child.stdout.take());
    let stderr = read(child.stderr.take());
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > wait {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "it took too long and was stopped",
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let moment = Duration::from_secs(2);
    Ok(Output {
        status,
        stdout: stdout.recv_timeout(moment).unwrap_or_default(),
        stderr: stderr.recv_timeout(moment).unwrap_or_default(),
    })
}
