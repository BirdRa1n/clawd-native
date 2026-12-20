use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSApplication};
use objc2_foundation::NSString;

/// Shows a message and waits for the user to close it.
pub fn show_alert(mtm: MainThreadMarker, title: &str, text: &str) {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(text));
    // Otherwise it opens behind the app in front.
    NSApplication::sharedApplication(mtm).activate();
    alert.runModal();
}
