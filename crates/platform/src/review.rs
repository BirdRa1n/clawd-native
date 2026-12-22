//! Runs the owner's own check of a request (see [`clawd_core::review`]).

use clawd_core::review::{Command, Ended, MAX_OUTPUT, MAX_RUNNING, Verdict};
use std::io::{Read, Write};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

static RUNNING: AtomicUsize = AtomicUsize::new(0);

/// A check under way. Dropping it stops the program and everything it started; `done` is then
/// never called.
#[derive(Debug)]
pub struct Review {
    stopped: Arc<AtomicBool>,
    /// The program, until it was waited for: its number may be another's afterwards.
    child: Arc<Mutex<Option<Group>>>,
}

impl Drop for Review {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Ok(child) = self.child.lock() {
            child.as_ref().inspect(|child| child.kill());
        }
    }
}

/// The program and everything it starts, which ends with it.
#[derive(Debug)]
struct Group {
    child: Child,
    #[cfg(windows)]
    job: crate::windows::Job,
}

#[cfg(unix)]
impl Group {
    /// The program leads a group of its own.
    fn start(command: &mut std::process::Command) -> std::io::Result<Self> {
        use std::os::unix::process::CommandExt;
        let child = command.process_group(0).spawn()?;
        Ok(Self { child })
    }

    fn kill(&self) {
        if let Ok(pid) = i32::try_from(self.child.id()) {
            // SAFETY: only sends a signal, to the group of a child not yet waited for.
            unsafe { libc::killpg(pid, libc::SIGKILL) };
        }
    }
}

#[cfg(windows)]
impl Group {
    fn start(command: &mut std::process::Command) -> std::io::Result<Self> {
        let (child, job) = crate::windows::Job::start(command)?;
        Ok(Self { child, job })
    }

    fn kill(&self) {
        self.job.kill();
    }
}

/// Starts the check. `done` gets its verdict on another thread.
pub fn review(
    command: Command,
    payload: Option<String>,
    done: impl FnOnce(Verdict) + Send + 'static,
) -> Review {
    let stopped = Arc::new(AtomicBool::new(false));
    let child = Arc::new(Mutex::new(None));
    let handle = Review {
        stopped: stopped.clone(),
        child: child.clone(),
    };
    thread::spawn(move || {
        let busy = RUNNING.fetch_add(1, Ordering::SeqCst) >= MAX_RUNNING;
        let verdict = match payload.filter(|_| !busy) {
            Some(payload) => run(&command, payload, &stopped, &child),
            None => Verdict::new(Ended::Failed, ""),
        };
        RUNNING.fetch_sub(1, Ordering::SeqCst);
        if !stopped.load(Ordering::SeqCst) {
            done(verdict);
        }
    });
    handle
}

fn run(
    command: &Command,
    payload: String,
    stopped: &AtomicBool,
    running: &Mutex<Option<Group>>,
) -> Verdict {
    let failed = || Verdict::new(Ended::Failed, "");
    let deadline = Instant::now() + Duration::from_millis(command.timeout_ms);
    let Ok(mut slot) = running.lock() else {
        return failed();
    };
    if stopped.load(Ordering::SeqCst) {
        return failed();
    }
    let mut program = std::process::Command::new(&command.parts[0]);
    program
        .args(&command.parts[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // What the owner's program says there may be secret, and decides nothing.
        .stderr(Stdio::null());
    let Ok(mut group) = Group::start(&mut program) else {
        return failed();
    };
    let (stdin, stdout) = (group.child.stdin.take(), group.child.stdout.take());
    *slot = Some(group);
    drop(slot);
    thread::spawn(move || {
        // One that does not read it all may still decide.
        let _ = stdin.map(|mut stdin| stdin.write_all(payload.as_bytes()));
    });
    let (send, output) = channel();
    thread::spawn(move || {
        let mut kept = Vec::new();
        if let Some(mut stdout) = stdout {
            let mut part = [0; 8192];
            while let Ok(read @ 1..) = stdout.read(&mut part) {
                let room = MAX_OUTPUT - kept.len();
                kept.extend_from_slice(&part[..read.min(room)]);
            }
        }
        let _ = send.send(kept);
    });
    // As the original, it has ended when it closed its output, too.
    let left = deadline.saturating_duration_since(Instant::now());
    let output = output.recv_timeout(left).ok();
    let status = loop {
        let Ok(mut slot) = running.lock() else {
            return failed();
        };
        let Some(group) = slot.as_mut() else {
            return failed();
        };
        let late = output.is_none() || Instant::now() >= deadline;
        match group.child.try_wait() {
            Ok(Some(status)) if output.is_some() => {
                *slot = None;
                break Some(status);
            }
            Ok(None) if !late => {}
            _ => {
                group.kill();
                let _ = group.child.wait();
                *slot = None;
                break None;
            }
        }
        drop(slot);
        thread::sleep(Duration::from_millis(5));
    };
    let code = status.and_then(|status| status.code());
    let output = String::from_utf8_lossy(output.as_deref().unwrap_or_default()).into_owned();
    Verdict::new(code.map_or(Ended::Failed, Ended::Exit), &output)
}
