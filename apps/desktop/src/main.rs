//! The pet. For `tools/measure.sh`, `clawd-native asleep` starts in Do Not Disturb, and
//! `clawd-native show <state> [sessions]` only shows one drawing, without hooks or menu, of
//! the built-in theme in `CLAWD_THEME`.
//!
//! The app runs itself as `clawd-native convert-theme <folder> <out>` to convert an outside theme.

#[cfg(target_os = "macos")]
mod app;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod hooks;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod menu;
#[cfg(target_os = "macos")]
mod pet;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod settings;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod themes;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Only macOS works so far.");
}

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    // First, so that the second process never opens a window.
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_some_and(|mode| mode == "convert-theme") {
        let (Some(folder), Some(out)) = (arguments.next(), arguments.next()) else {
            return Err(std::io::Error::other("usage: convert-theme <folder> <out>"));
        };
        match theme::convert_all(folder.as_ref(), out.as_ref()) {
            Ok(_) => return Ok(()),
            Err(problem) => {
                eprintln!("{problem}");
                std::process::exit(1);
            }
        }
    }

    let mtm = MainThreadMarker::new().expect("main thread");
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    if let ["show", state, sessions @ ..] = &arguments[..] {
        let shown = clawd_core::State::from_name(state).map(|state| clawd_core::Shown {
            state,
            tier: sessions.first().and_then(|n| n.parse().ok()).unwrap_or(1),
        });
        let shown = shown.ok_or_else(|| std::io::Error::other("unknown state"))?;
        let home = std::env::home_dir().ok_or_else(|| std::io::Error::other("no home folder"))?;
        let saved_at = home.join(".clawd-native/pet.json");
        let id = std::env::var("CLAWD_THEME").unwrap_or_default();
        let skin = themes::Skin::built_in(&id).unwrap_or_else(themes::Skin::fallback);
        let _pet = pet::Pet::new(mtm, saved_at, skin, shown)?;
        application.run();
        return Ok(());
    }
    let app = app::App::start(mtm)?;
    if arguments == ["asleep"] {
        app.set_asleep(true);
    }
    application.run();
    Ok(())
}

#[cfg(target_os = "macos")]
fn report(result: std::io::Result<()>) {
    if let Err(error) = result {
        eprintln!("{error}");
    }
}
