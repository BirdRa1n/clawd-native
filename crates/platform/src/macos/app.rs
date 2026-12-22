//! The app itself: its run loop, and its end.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::{NSArgumentDomain, NSMutableDictionary, NSNumber, NSString, NSUserDefaults};

/// Before any window: no icon in the Dock.
pub fn prepare(mtm: MainThreadMarker) {
    prefer_orange();
    let application = NSApplication::sharedApplication(mtm);
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}

/// The system's own controls in orange here, as if the owner had picked it, whatever the accent of
/// the other apps. It is said only to this process, and must be before AppKit reads it.
fn prefer_orange() {
    let defaults = NSUserDefaults::standardUserDefaults();
    // SAFETY: a constant of Foundation.
    let domain = unsafe { NSArgumentDomain };
    let said =
        NSMutableDictionary::dictionaryWithDictionary(&defaults.volatileDomainForName(domain));
    said.insert(
        &*NSString::from_str("AppleAccentColor"),
        &*NSNumber::new_i32(1),
    );
    // SAFETY: the domain holds only property lists.
    unsafe { defaults.setVolatileDomain_forName(&said, domain) };
}

/// In front of the other apps, before opening a window. Without an icon in the Dock the system may
/// refuse the polite way, which waits for the app in front to give up its place.
pub(super) fn come_forward(mtm: MainThreadMarker) {
    let application = NSApplication::sharedApplication(mtm);
    application.activate();
    #[allow(deprecated)]
    application.activateIgnoringOtherApps(true);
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
