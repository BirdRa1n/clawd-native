//! Native pet windows. Coordinates are points with the origin at the top left of the
//! primary display and y growing downwards.

#[cfg(any(windows, test))]
mod display_layout;
pub mod garden;
mod gesture;
pub mod hardware;
#[cfg(target_os = "macos")]
pub mod macos;
mod menu_item;
mod motion;
mod placement;
mod process;
#[cfg(any(windows, target_os = "macos"))]
mod review;
#[cfg(any(windows, target_os = "macos"))]
mod run_command;
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
mod screens;
mod tint;
#[cfg(windows)]
pub mod windows;

pub use gesture::{Gesture, PetInput};
pub use menu_item::MenuItem;
pub use motion::{Motion, Pace, motion, set_motion};
pub use placement::{
    DEFAULT_SHARE, SIZE_STEPS, Saved, Sizing, centered, load_saved, nearest_display, pet_side,
    pinned_body, place, rest_range, store_saved,
};
pub use process::{Owner, Process, find_owner, find_owner_of};
pub use screens::{
    Board, BubbleChoice, BubbleText, Card, CardAction, CardButton, CardWords, Change, Confirm,
    DashboardEvent, Fade, Fold, FormAction, FormButton, FormItem, FormNeeds, FormPage, FormResult,
    HudClick, Input, Page, PageRow, PageSection, Picker, PickerText, Portrait, RingArc, RingCoin,
    RingPaint, Scene, SettingsEvent, Square, Squares, Steps, Thumb,
};
pub use tint::{ColorMatrix, tint_rgba};

/// The windows of this system, behind the same names on each.
#[cfg(target_os = "macos")]
pub use macos as native;
#[cfg(windows)]
pub use windows as native;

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
