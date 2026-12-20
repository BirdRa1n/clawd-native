//! Native pet windows. Coordinates are points with the origin at the top left of the
//! primary display and y growing downwards.

mod gesture;
#[cfg(target_os = "macos")]
pub mod macos;
mod placement;
mod process;

pub use gesture::{Gesture, PetInput};
pub use placement::{Saved, hit_rect, load_saved, place, store_saved};
pub use process::{Owner, Process, find_owner};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Converts between top-left and AppKit's bottom-left coordinates. Works both ways.
pub fn flip_y(rect: Rect, primary_height: f64) -> Rect {
    Rect {
        y: primary_height - rect.y - rect.h,
        ..rect
    }
}
