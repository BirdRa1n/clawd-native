use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSApplication, NSControlStateValueOn};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use std::cell::Cell;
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

/// A question with a button to go ahead, one to cancel, and a box to tick.
#[derive(Clone, Debug, Default)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    /// The box under the text, such as "Don't ask again"; without words there is none.
    pub checkbox: String,
    pub confirm: String,
    pub cancel: String,
}

/// Asks soon, as [`show_alert`] does. `on_answer` gets whether the owner went ahead and whether
/// the box was ticked; it runs once.
pub fn confirm(
    _mtm: MainThreadMarker,
    question: Confirm,
    on_answer: impl FnOnce(bool, bool) + 'static,
) {
    let on_answer = Cell::new(Some(on_answer));
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        let mtm = MainThreadMarker::new().expect("the timer is on the main run loop");
        let Some(on_answer) = on_answer.take() else {
            return;
        };
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(&question.title));
        alert.setInformativeText(&NSString::from_str(&question.text));
        alert.addButtonWithTitle(&NSString::from_str(&question.confirm));
        alert.addButtonWithTitle(&NSString::from_str(&question.cancel));
        alert.setShowsSuppressionButton(!question.checkbox.is_empty());
        let checkbox = (alert.suppressionButton()).filter(|_| !question.checkbox.is_empty());
        if let Some(checkbox) = &checkbox {
            checkbox.setTitle(&NSString::from_str(&question.checkbox));
        }
        NSApplication::sharedApplication(mtm).activate();
        let confirmed = alert.runModal() == NSAlertFirstButtonReturn;
        let ticked = checkbox.is_some_and(|checkbox| checkbox.state() == NSControlStateValueOn);
        on_answer(confirmed, ticked);
    });
    // SAFETY: the timer is only on the main run loop, so the block stays on this thread.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(0.0, false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}
