use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{
    NSArray, NSFileManager, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, NSURL,
};
use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

/// Asks for one file with one of these extensions soon, and calls `chosen` with it unless the user
/// cancels. Returns at once, as `show_alert` does.
pub fn choose_file(
    _mtm: MainThreadMarker,
    title: &str,
    extensions: &'static [&'static str],
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let title = title.to_owned();
    soon(move |mtm| run_panel(mtm, &title, Some(extensions)), chosen);
}

/// As `choose_file`, for a program, its `.app` or its folder.
pub fn choose_program(_mtm: MainThreadMarker, title: &str, chosen: impl FnOnce(PathBuf) + 'static) {
    let title = title.to_owned();
    soon(move |mtm| run_panel(mtm, &title, None), chosen);
}

/// As `choose_file`, for where to write one, with this name to begin with. The panel itself
/// asks before replacing a file.
pub fn choose_where_to_save(
    _mtm: MainThreadMarker,
    title: &str,
    name: &str,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let (title, name) = (title.to_owned(), name.to_owned());
    let ask = move |mtm| {
        let panel = NSSavePanel::savePanel(mtm);
        panel.setMessage(Some(&NSString::from_str(&title)));
        panel.setNameFieldStringValue(&NSString::from_str(&name));
        NSApplication::sharedApplication(mtm).activate();
        if panel.runModal() != NSModalResponseOK {
            return None;
        }
        Some(PathBuf::from(panel.URL()?.path()?.to_string()))
    };
    soon(ask, chosen);
}

/// Moves a file or folder to the Trash, where the user can get it back.
pub fn move_to_trash(path: &Path) -> io::Result<()> {
    let path = path.to_str().ok_or(io::ErrorKind::InvalidFilename)?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
}

fn soon(
    ask: impl Fn(MainThreadMarker) -> Option<PathBuf> + 'static,
    chosen: impl FnOnce(PathBuf) + 'static,
) {
    let chosen = Cell::new(Some(chosen));
    let block = RcBlock::new(move |_: NonNull<NSTimer>| {
        let mtm = MainThreadMarker::new().expect("the timer is on the main run loop");
        if let (Some(path), Some(chosen)) = (ask(mtm), chosen.take()) {
            chosen(path);
        }
    });
    // SAFETY: the timer is only on the main run loop, so the block stays on this thread.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(0.0, false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

/// Without extensions it takes any file, and folders too.
fn run_panel(mtm: MainThreadMarker, title: &str, extensions: Option<&[&str]>) -> Option<PathBuf> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(extensions.is_none());
    panel.setAllowsMultipleSelection(false);
    panel.setMessage(Some(&NSString::from_str(title)));
    if let Some(extensions) = extensions {
        let types: Vec<_> = extensions.iter().map(|e| NSString::from_str(e)).collect();
        let types = NSArray::from_retained_slice(&types);
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&types));
    }
    // Otherwise it opens behind the app in front.
    NSApplication::sharedApplication(mtm).activate();
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let url = panel.URL()?;
    Some(PathBuf::from(url.path()?.to_string()))
}
