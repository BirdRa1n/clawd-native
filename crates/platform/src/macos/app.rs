//! The app itself: its run loop, and its end.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

/// Before any window: no icon in the Dock.
pub fn prepare(mtm: MainThreadMarker) {
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}

/// Runs until [`quit`].
pub fn run(mtm: MainThreadMarker) {
    NSApplication::sharedApplication(mtm).run();
}

/// Ends the process without running `Drop`.
pub fn quit(mtm: MainThreadMarker) {
    NSApplication::sharedApplication(mtm).terminate(None);
}

/// What `work` leaves behind goes when it ends, not when the app does.
pub fn pool<T>(work: impl FnOnce() -> T) -> T {
    objc2::rc::autoreleasepool(|_| work())
}
