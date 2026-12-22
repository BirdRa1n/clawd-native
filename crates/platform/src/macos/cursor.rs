use super::primary_height;
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGAssociateMouseAndMouseCursorPosition, CGWarpMouseCursorPosition};
use std::ptr::NonNull;
use std::rc::Rc;

/// Reports cursor moves anywhere on screen until dropped. Event driven: no moves, no work.
pub struct CursorMonitor {
    tokens: Vec<Retained<AnyObject>>,
}

impl CursorMonitor {
    /// `on_move` receives top-left screen coordinates on the main thread, and whether a button
    /// was down.
    pub fn new(mtm: MainThreadMarker, on_move: impl Fn([f64; 2], bool) + 'static) -> Self {
        let report = Rc::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit keeps the event alive while the monitor runs.
            let kind = unsafe { event.as_ref() }.r#type();
            on_move(cursor_position(mtm), kind != NSEventType::MouseMoved);
        });
        let mask = NSEventMask::MouseMoved
            | NSEventMask::LeftMouseDragged
            | NSEventMask::RightMouseDragged
            | NSEventMask::OtherMouseDragged;

        // The global monitor skips our own windows, the local one covers them.
        let elsewhere = {
            let report = report.clone();
            RcBlock::new(move |event: NonNull<NSEvent>| report(event))
        };
        let ours = RcBlock::new(move |event: NonNull<NSEvent>| {
            report(event);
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

/// Whether Command is down now.
pub fn command_is_held() -> bool {
    NSEvent::modifierFlags_class().contains(objc2_app_kit::NSEventModifierFlags::Command)
}

/// Whether a button of the mouse is down now.
pub fn mouse_is_pressed() -> bool {
    NSEvent::pressedMouseButtons() != 0
}

/// Puts the cursor there, from the top left of the primary display. Needs no permission.
pub fn move_cursor([x, y]: [f64; 2]) {
    CGWarpMouseCursorPosition(CGPoint::new(x, y));
    // Otherwise the mouse does nothing for a quarter of a second.
    CGAssociateMouseAndMouseCursorPosition(true);
}

pub fn cursor_position(mtm: MainThreadMarker) -> [f64; 2] {
    let point = NSEvent::mouseLocation();
    [point.x, primary_height(mtm) - point.y]
}
