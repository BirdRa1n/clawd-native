//! Sending the pet to a display.

use platform::{Rect, Sizing, centered, nearest_display};

const LAPTOP: Rect = Rect {
    x: 0.0,
    y: 25.0,
    w: 1440.0,
    h: 875.0,
};
const LARGE: Rect = Rect {
    x: 1440.0,
    y: -300.0,
    w: 2560.0,
    h: 1415.0,
};

#[test]
fn send_to_display_centers() {
    // Sized for the display it goes to, then centered, rounded as the original does.
    let side = Sizing::new(18.0, false).side(LARGE);
    assert_eq!(side, 461.0);
    assert_eq!(centered(LARGE, side), [2490.0, 177.0]);
    // Half points round up.
    let odd = Rect {
        w: 1441.0,
        ..LAPTOP
    };
    assert_eq!(centered(odd, 240.0), [601.0, 343.0]);
}

#[test]
fn bring_back_to_primary() {
    // A kept size stays the same on the primary display.
    let mut sizing = Sizing::new(18.0, false);
    sizing.set_keep(true, LARGE);
    let side = sizing.side(LAPTOP);
    assert_eq!(side, 461.0);
    assert_eq!(centered(LAPTOP, side), [490.0, 232.0]);
}

#[test]
fn the_pet_is_on_the_display_nearest_its_middle() {
    let displays = [LAPTOP, LARGE];
    let frame = |x: f64, y: f64| Rect {
        x,
        y,
        w: 200.0,
        h: 200.0,
    };
    assert_eq!(nearest_display(frame(100.0, 100.0), &displays), Some(0));
    assert_eq!(nearest_display(frame(2000.0, 0.0), &displays), Some(1));
    // Off every display: the one closest to its middle.
    assert_eq!(nearest_display(frame(2000.0, 1500.0), &displays), Some(1));
    assert_eq!(nearest_display(frame(-900.0, 300.0), &displays), Some(0));
    assert_eq!(nearest_display(frame(0.0, 0.0), &[]), None);
}
