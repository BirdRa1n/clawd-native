//! The pet. For `tools/measure.sh`, `clawd-native asleep` starts in Do Not Disturb, and
//! `clawd-native show <state> [sessions]` only shows one drawing, without hooks or menu, of
//! the built-in theme in `CLAWD_THEME`.
//!
//! The app runs itself as `clawd-native convert-theme <folder> <out>` to convert an outside theme,
//! as `clawd-native apply-update <place>` to put a new version there (`updating.rs`),
//! and on Windows as `clawd-native uninstall` to take itself away (`uninstalling.rs`) and as
//! `clawd-native play-sound <file> <volume> <seconds>` for a sound.

// No console of its own.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "macos"))]
mod accounts;
#[cfg(any(windows, target_os = "macos"))]
mod app;
#[cfg(any(windows, target_os = "macos"))]
mod downloads;
#[cfg(any(windows, target_os = "macos"))]
mod extras;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod hooks;
#[cfg(any(windows, target_os = "macos"))]
mod hud;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod menu;
#[cfg(any(windows, target_os = "macos"))]
mod permissions;
#[cfg(any(windows, target_os = "macos"))]
mod pet;
#[cfg(any(windows, target_os = "macos"))]
mod remote;
#[cfg(any(windows, target_os = "macos"))]
mod roam_area;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod settings;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod sounds;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod themes;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod tools;
#[cfg(windows)]
mod uninstalling;
#[cfg(any(windows, target_os = "macos"))]
mod updating;

use std::time::{Duration, Instant};

#[cfg(not(any(windows, target_os = "macos")))]
fn main() -> std::io::Result<()> {
    if !convert_theme()? {
        eprintln!("Only macOS and Windows have windows so far.");
    }
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> std::io::Result<()> {
    use platform::native::{self, MainThreadMarker};

    #[cfg(windows)]
    use_console_of_parent();
    // First, so that the second process never opens a window.
    if convert_theme()? {
        return Ok(());
    }

    #[cfg(windows)]
    {
        let arguments: Vec<_> = std::env::args_os().skip(1).collect();
        if let [first, rest @ ..] = &arguments[..]
            && first == native::PLAYER
        {
            return native::be_player(rest).map_err(std::io::Error::other);
        }
    }

    // The new version, about to take the place of the old one.
    if std::env::args_os()
        .nth(1)
        .is_some_and(|mode| mode == updating::MODE)
    {
        let target = std::env::args_os().nth(2);
        let target = target.ok_or_else(|| std::io::Error::other("no place to update"))?;
        return updating::apply(target.as_ref());
    }

    #[cfg(windows)]
    if uninstalling::was_asked()? {
        return Ok(());
    }

    // For `packaging/`.
    if std::env::args().nth(1).as_deref() == Some("drawings-folder") {
        println!("{}", themes::drawings_folder().display());
        return Ok(());
    }

    if std::env::args().nth(1).as_deref() == Some("bundle-pet") {
        let out = std::env::args_os().nth(2);
        let out = out.ok_or_else(|| std::io::Error::other("usage: bundle-pet <folder>"))?;
        downloads::bundle_pet(out.as_ref()).map_err(std::io::Error::other)?;
        println!("{}", out.display());
        return Ok(());
    }

    let mtm = MainThreadMarker::new().expect("main thread");
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    if let ["show", state, sessions @ ..] = &arguments[..] {
        native::prepare(mtm);
        let shown = clawd_core::State::from_name(state).map(|state| clawd_core::Shown {
            state,
            tier: sessions.first().and_then(|n| n.parse().ok()).unwrap_or(1),
            hint: None,
        });
        let shown = shown.ok_or_else(|| std::io::Error::other("unknown state"))?;
        let home = std::env::home_dir().ok_or_else(|| std::io::Error::other("no home folder"))?;
        let saved_at = home.join(".clawd-native/pet.json");
        let id = std::env::var("CLAWD_THEME").unwrap_or_default();
        let skin = themes::Skin::built_in(&id).unwrap_or_else(themes::Skin::fallback);
        let side = |work| platform::pet_side(platform::DEFAULT_SHARE, work);
        let _pet = pet::Pet::new(mtm, saved_at, skin, shown, false, side)?;
        native::run(mtm);
        return Ok(());
    }
    // The address that opened it, as Windows gives it.
    #[cfg(windows)]
    let link = match arguments[..] {
        [link] if link.starts_with("clawd://") => Some(link),
        _ => None,
    };
    // One pet at a time: two would both answer to the same agents. Held until the end.
    let own = own_folder()?;
    let _only = match updates::only_one(&own)? {
        Some(lock) => lock,
        None => {
            // Windows starts the program again; macOS tells the one that runs by itself.
            #[cfg(windows)]
            if arguments.is_empty() || link.is_some() {
                native::tell_running_copy(link);
                return Ok(());
            }
            eprintln!("clawd-native is already running");
            return Ok(());
        }
    };
    native::prepare(mtm);
    // What starting leaves behind goes now, not when the app ends.
    let app = native::pool(|| app::App::start(mtm))?;
    updating::started(&own);
    if arguments == ["asleep"] {
        app.set_asleep(true);
    }
    // For measuring and looking at the window without the menu; it closes after
    // these seconds, if given, and shows this tab, such as `agents`.
    if let ["settings", seconds @ ..] = &arguments[..] {
        native::pool(|| app.open_settings_at(seconds.get(1).copied()));
        if let Some(seconds) = seconds.first().and_then(|n| n.parse().ok()) {
            app.close_settings_after(std::time::Duration::from_secs(seconds));
        }
    }
    // One part of a tantrum: `warning`, `stomp`, `drive`, `steal`, `explode` or `sulk`.
    #[cfg(debug_assertions)]
    if let ["tantrum", part] = arguments[..]
        && !app.play_tantrum(part)
    {
        return Err(std::io::Error::other("unknown part of a tantrum"));
    }
    // The same for the Dashboard.
    if let ["dashboard", seconds @ ..] = &arguments[..] {
        native::pool(|| app.open_dashboard());
        if let Some(seconds) = seconds.first().and_then(|n| n.parse().ok()) {
            app.close_dashboard_after(std::time::Duration::from_secs(seconds));
        }
    }
    if arguments.is_empty() {
        app.offer_guide();
    }
    #[cfg(windows)]
    if link.is_some() {
        native::tell_running_copy(link);
    }
    if let ["guide", step @ ..] = &arguments[..] {
        let step = step.first().and_then(|step| step.parse().ok());
        app.open_guide_at(step.unwrap_or(0));
    }
    native::run(mtm);
    Ok(())
}

/// What it says goes to the console it was started from, if any.
#[cfg(windows)]
fn use_console_of_parent() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // The usual start has nothing to say, and must not end with that console.
    if std::env::args_os().len() > 1 {
        // SAFETY: a plain call, which fails without a console there.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

/// The second process that converts a theme. Whether this is one.
fn convert_theme() -> std::io::Result<bool> {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_none_or(|mode| mode != "convert-theme") {
        return Ok(false);
    }
    let (Some(folder), Some(out)) = (arguments.next(), arguments.next()) else {
        let usage = "usage: convert-theme <folder> <out> [seconds] [--dark] [--only <file>]...";
        return Err(std::io::Error::other(usage));
    };
    let rest: Vec<_> = arguments.collect();
    let dark = rest.iter().any(|argument| argument == "--dark");
    let only: Vec<String> = (rest.windows(2).filter(|pair| pair[0] == "--only"))
        .filter_map(|pair| pair[1].to_str().map(String::from))
        .collect();
    // Not the name of a drawing.
    let first = rest.first().and_then(|text| text.to_str());
    let seconds = first.and_then(|text| text.parse().ok());
    limit_conversion(seconds.map_or(themes::CONVERSION_LIMIT, Duration::from_secs));
    let (folder, out) = (folder.as_ref(), out.as_ref());
    let converted = if only.is_empty() {
        theme::convert_look(folder, out, dark).map(drop)
    } else {
        theme::convert_only(folder, out, dark, &only)
    };
    match converted {
        Ok(()) => Ok(true),
        Err(problem) => {
            eprintln!("{problem}");
            std::process::exit(1);
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn own_folder() -> std::io::Result<std::path::PathBuf> {
    let home = std::env::home_dir().ok_or_else(|| std::io::Error::other("no home folder"))?;
    let folder = home.join(".clawd-native");
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// Ends this process when the conversion takes too long or too much memory. The app may be gone by
/// then, so it cannot be the only one to look.
fn limit_conversion(time: Duration) {
    const LOOK_EVERY: Duration = Duration::from_millis(50);
    const MAX_MEMORY: u64 = 1024 * 1024 * 1024;
    let start = Instant::now();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(LOOK_EVERY);
            let problem = if memory_in_use() > MAX_MEMORY {
                "the conversion needs too much memory"
            } else if start.elapsed() >= time {
                "the conversion took too long"
            } else {
                continue;
            };
            eprintln!("{problem}");
            std::process::exit(1);
        }
    });
}

/// In bytes, with what the system compressed or moved to disk.
#[cfg(target_os = "macos")]
fn memory_in_use() -> u64 {
    // SAFETY: zeros are a valid value, and the call writes the version it is asked for.
    unsafe {
        let mut usage: libc::rusage_info_v0 = std::mem::zeroed();
        let result = libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V0,
            (&raw mut usage).cast(),
        );
        if result == 0 {
            usage.ri_phys_footprint
        } else {
            0
        }
    }
}

/// In bytes, with what the system moved to disk.
#[cfg(windows)]
fn memory_in_use() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: zeros are a valid value, and the size given is that of `usage`.
    unsafe {
        let mut usage: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        match GetProcessMemoryInfo(GetCurrentProcess(), &mut usage, size) {
            0 => 0,
            _ => usage.PagefileUsage as u64,
        }
    }
}

/// Not measured on Linux yet: there only the time is limited.
#[cfg(not(any(target_os = "macos", windows)))]
fn memory_in_use() -> u64 {
    0
}

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn report(result: std::io::Result<()>) {
    if let Err(error) = result {
        eprintln!("{error}");
    }
}
