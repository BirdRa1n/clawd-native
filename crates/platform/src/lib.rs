//! Native pet windows. Coordinates are points with the origin at the top left of the
//! primary display and y growing downwards.

mod gesture;
#[cfg(target_os = "macos")]
pub mod macos;
mod menu_item;
mod placement;
mod process;
mod tint;

pub use gesture::{Gesture, PetInput};
pub use menu_item::MenuItem;
pub use placement::{
    DEFAULT_SHARE, SIZE_STEPS, Saved, Sizing, centered, load_saved, nearest_display, pet_side,
    pinned_body, place, rest_range, store_saved,
};
pub use process::{Owner, Process, find_owner, find_owner_of};
pub use tint::{ColorMatrix, tint_rgba};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
