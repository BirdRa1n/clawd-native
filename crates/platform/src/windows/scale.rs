//! The size of the words in the bubbles, the HUD and the rings.

use std::cell::Cell;

thread_local! {
    static SCALE: Cell<f64> = const { Cell::new(1.0) };
}

/// For what is made or shown from now on; 1 is the usual size.
pub fn set_text_scale(scale: f64) {
    SCALE.set(scale.clamp(0.8, 1.6));
}

pub(super) fn text_scale() -> f64 {
    SCALE.get()
}

pub(super) fn scaled(points: f64) -> f64 {
    points * text_scale()
}
