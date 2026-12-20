//! The pet. `clawd-native asleep` starts in Do Not Disturb, for `tools/measure.sh`.

#[cfg(target_os = "macos")]
mod app;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod clips;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod hooks;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod menu;
#[cfg(target_os = "macos")]
mod pet;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("Only macOS works so far.");
}

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let mtm = MainThreadMarker::new().expect("main thread");
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let app = app::App::start(mtm)?;
    if std::env::args().nth(1).as_deref() == Some("asleep") {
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
