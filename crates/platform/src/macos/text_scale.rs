//! How large the words of bubbles, questions and the HUD are: the owner's *Text size*.

use std::cell::Cell;

thread_local! {
    static SCALE: Cell<f64> = const { Cell::new(1.0) };
}

/// For what is made or drawn from now on; 1 is the usual size. The Settings window has its own.
pub fn set_text_scale(scale: f64) {
    SCALE.set(if scale.is_finite() {
        scale.clamp(0.8, 1.6)
    } else {
        1.0
    });
}

pub(super) fn text_scale() -> f64 {
    SCALE.get()
}

/// These points at the chosen size.
pub(super) fn scaled(points: f64) -> f64 {
    points * SCALE.get()
}
