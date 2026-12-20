use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSApplication};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use std::ptr::NonNull;

/// Shows a message soon, until the user closes it. Returns before that: waiting inside the main
/// queue would hold back everything else sent to it.
pub fn show_alert(_mtm: MainThreadMarker, title: &str, text: &str) {
    let (title, text) = (title.to_owned(), text.to_owned());
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        let mtm = MainThreadMarker::new().expect("the timer is on the main run loop");
        run_alert(mtm, &title, &text);
    });
    // SAFETY: the timer is only on the main run loop, so the block stays on this thread.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(0.0, false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

fn run_alert(mtm: MainThreadMarker, title: &str, text: &str) {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(text));
    // Otherwise it opens behind the app in front.
    NSApplication::sharedApplication(mtm).activate();
    alert.runModal();
}
