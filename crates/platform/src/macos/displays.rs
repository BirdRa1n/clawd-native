use super::from_appkit;
use crate::Rect;
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{NSApplicationDidChangeScreenParametersNotification, NSScreen};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use std::ptr::NonNull;

/// Displays without the menu bar and Dock, primary first.
pub fn work_areas(mtm: MainThreadMarker) -> Vec<Rect> {
    NSScreen::screens(mtm)
        .iter()
        .map(|screen| from_appkit(screen.visibleFrame(), mtm))
        .collect()
}

/// Each display and its work area, primary first.
pub fn screens(mtm: MainThreadMarker) -> Vec<(Rect, Rect)> {
    NSScreen::screens(mtm)
        .iter()
        .map(|screen| {
            let frame = from_appkit(screen.frame(), mtm);
            (frame, from_appkit(screen.visibleFrame(), mtm))
        })
        .collect()
}

/// How often the main display is drawn at most, in hertz.
pub fn refresh_rate(mtm: MainThreadMarker) -> u32 {
    let rate = NSScreen::mainScreen(mtm).map(|screen| screen.maximumFramesPerSecond());
    (rate.and_then(|rate| u32::try_from(rate).ok()))
        .filter(|rate| *rate > 0)
        .unwrap_or(60)
}

/// Reports displays being added, removed or rearranged until dropped.
pub struct DisplayMonitor(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl DisplayMonitor {
    pub fn new(_mtm: MainThreadMarker, on_change: impl Fn() + 'static) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| on_change());
        // SAFETY: AppKit posts this on the main thread, and without a queue the block runs there.
        Self(unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSApplicationDidChangeScreenParametersNotification),
                None,
                None,
                &block,
            )
        })
    }
}

impl Drop for DisplayMonitor {
    fn drop(&mut self) {
        // SAFETY: the token came from this notification center.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver((*self.0).as_ref()) };
    }
}
