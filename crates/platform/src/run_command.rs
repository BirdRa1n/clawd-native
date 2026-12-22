use clawd_core::focus::{Command, Output};
use std::io::Read;
use std::process::Stdio;
use std::thread;
use std::time::{Duration, Instant};

/// Runs a command after its delay, and kills it at its timeout. Blocks.
pub fn run_command(command: &Command) -> Output {
    thread::sleep(Duration::from_millis(command.delay_ms));
    let mut program = std::process::Command::new(&command.program);
    if let Some(start) = command.without {
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with(start) {
                program.env_remove(name);
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window of its own.
        program.creation_flags(0x0800_0000);
    }
    let child = program
        .args(&command.args)
        .envs(command.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return Output::default();
    };
    let mut stdout = child.stdout.take().expect("piped");
    // Read while it runs, so that a full pipe never holds it.
    let reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + Duration::from_millis(command.timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    Output {
        ok: status.is_some_and(|status| status.success()),
        stdout: reader.join().unwrap_or_default(),
    }
}
