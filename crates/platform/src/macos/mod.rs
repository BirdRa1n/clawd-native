//! macOS windows, drawn by Core Animation.

mod cursor;
mod keyframes;
mod panel;
mod player;

pub use cursor::{CursorMonitor, cursor_position};
pub use keyframes::{KeyframeSpec, to_specs};
pub use panel::PetPanel;

use crate::Rect;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Height of the display that holds the coordinate origin.
fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |screen| screen.frame().size.height)
}

fn to_appkit(rect: Rect, mtm: MainThreadMarker) -> NSRect {
    let flipped = crate::flip_y(rect, primary_height(mtm));
    NSRect::new(
        NSPoint::new(flipped.x, flipped.y),
        NSSize::new(flipped.w, flipped.h),
    )
}
