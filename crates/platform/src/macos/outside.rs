//! What the app asks of the system around it: the clock, folders, Terminal, notices, sounds.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// How far the clock here is from UTC at that moment, as `localtime_r` gives it.
pub fn offset_minutes(epoch_ms: i64) -> i32 {
    let seconds = epoch_ms.div_euclid(1000) as libc::time_t;
    // SAFETY: `localtime_r` only writes the `tm` it is given.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&seconds, &mut tm).is_null() {
            return 0;
        }
        (tm.tm_gmtoff / 60) as i32
    }
}

/// When the Mac last started, from `kern.boottime`, in milliseconds since 1970.
pub fn started_at() -> Option<f64> {
    let mut time = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let mut size = std::mem::size_of::<libc::timeval>();
    let mut name = [libc::CTL_KERN, libc::KERN_BOOTTIME];
    // SAFETY: the buffer is a `timeval` of the size given.
    let done = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            2,
            (&raw mut time).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (done == 0 && time.tv_sec > 0)
        .then(|| time.tv_sec as f64 * 1000.0 + f64::from(time.tv_usec) / 1000.0)
}

/// Shows a folder in the Finder. Returns at once.
pub fn open_folder(folder: &Path) -> std::io::Result<()> {
    let mut open = Command::new("/usr/bin/open");
    // A folder such as `Some.app` would start; it is only shown.
    if folder.extension().is_some() {
        open.arg("-R");
    }
    open.arg(folder).status().map(drop)
}

fn quietly(command: &mut Command) -> std::io::Result<bool> {
    let command = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.status().map(|status| status.success())
}

/// Runs `osascript` with these arguments and waits for it.
pub fn run_script(words: &[String]) -> bool {
    quietly(Command::new("/usr/bin/osascript").args(words)).unwrap_or(false)
}

/// A system notification through AppleScript, until the app is a signed bundle that can ask
/// for its own.
pub fn show_notification(title: &str, body: &str) -> bool {
    let quoted = |text: &str| {
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        format!("\"{}\"", clean.replace('\\', "\\\\").replace('"', "\\\""))
    };
    let script = format!(
        "display notification {} with title {}",
        quoted(body),
        quoted(title)
    );
    run_script(&["-e".into(), script])
}

/// Plays a file to its end or for this long, at a volume from 0 to 1. In its own process: a
/// broken file cannot harm the pet, and its memory goes away.
pub fn play_sound(file: &Path, volume: f64, longest: Duration) -> std::io::Result<()> {
    let mut play = Command::new("/usr/bin/afplay");
    play.args(["-t", &longest.as_secs().to_string()])
        .args(["-v", &volume.clamp(0.0, 1.0).to_string()])
        .arg(file);
    quietly(&mut play).map(drop)
}
