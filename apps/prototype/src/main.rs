//! Stage 1 prototype: one native pet on macOS.
//!
//! `prototype [asleep|hidden]` starts in that state, for `tools/measure.sh`.

#[cfg(target_os = "macos")]
mod pet;

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The prototype only runs on macOS.");
}

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let pet = pet::Pet::start(mtm)?;
    match std::env::args().nth(1).as_deref() {
        Some("asleep") => pet.sleep()?,
        Some("hidden") => pet.hide(),
        _ => {}
    }
    app.run();
    Ok(())
}
