use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSModalResponseOK, NSOpenPanel};
use objc2_foundation::{NSArray, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use std::cell::Cell;
use std::path::PathBuf;
use std::ptr::NonNull;

/// Asks for one file with this extension soon, and calls `chosen` with it unless the user
/// cancels. Returns at once, as `show_alert` does.
pub fn choose_file(
    _mtm: MainThreadMarker,
    title: &str,
    extension: &str,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let (title, extension) = (title.to_owned(), extension.to_owned());
    let chosen = Cell::new(Some(chosen));
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        let mtm = MainThreadMarker::new().expect("the timer is on the main run loop");
        if let (Some(path), Some(chosen)) = (run_panel(mtm, &title, &extension), chosen.take()) {
            chosen(path);
        }
    });
    // SAFETY: the timer is only on the main run loop, so the block stays on this thread.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(0.0, false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

fn run_panel(mtm: MainThreadMarker, title: &str, extension: &str) -> Option<PathBuf> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    panel.setMessage(Some(&NSString::from_str(title)));
    let types = NSArray::from_retained_slice(&[NSString::from_str(extension)]);
    #[allow(deprecated)]
    panel.setAllowedFileTypes(Some(&types));
    // Otherwise it opens behind the app in front.
    NSApplication::sharedApplication(mtm).activate();
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let url = panel.URL()?;
    Some(PathBuf::from(url.path()?.to_string()))
}
