use super::primary_height;
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask};
use std::ptr::NonNull;
use std::rc::Rc;

/// Reports cursor moves anywhere on screen until dropped. Event driven: no moves, no work.
pub struct CursorMonitor {
    tokens: Vec<Retained<AnyObject>>,
}

impl CursorMonitor {
    /// `on_move` receives top-left screen coordinates on the main thread.
    pub fn new(mtm: MainThreadMarker, on_move: impl Fn([f64; 2]) + 'static) -> Self {
        let report = Rc::new(move || on_move(cursor_position(mtm)));
        let mask = NSEventMask::MouseMoved
            | NSEventMask::LeftMouseDragged
            | NSEventMask::RightMouseDragged
            | NSEventMask::OtherMouseDragged;

        // The global monitor skips our own windows, the local one covers them.
        let elsewhere = {
            let report = report.clone();
            RcBlock::new(move |_: NonNull<NSEvent>| report())
        };
        let ours = RcBlock::new(move |event: NonNull<NSEvent>| {
            report();
            event.as_ptr()
        });
        // SAFETY: the block returns the event it was given, untouched.
        let local = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &ours) };
        let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &elsewhere);
        Self {
            tokens: global.into_iter().chain(local).collect(),
        }
    }
}

impl Drop for CursorMonitor {
    fn drop(&mut self) {
        for token in &self.tokens {
            // SAFETY: the tokens came from the monitor calls above and are removed once.
            unsafe { NSEvent::removeMonitor(token) };
        }
    }
}

pub fn cursor_position(mtm: MainThreadMarker) -> [f64; 2] {
    let point = NSEvent::mouseLocation();
    [point.x, primary_height(mtm) - point.y]
}
