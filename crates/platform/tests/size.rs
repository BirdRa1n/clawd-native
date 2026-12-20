//! The pet's size. The recorded cases come from `tools/record-size.cjs`.

use platform::{Rect, Saved, Sizing, pet_side, place};
use serde_json::Value;

const LAPTOP: Rect = Rect {
    x: 0.0,
    y: 25.0,
    w: 1440.0,
    h: 875.0,
};
const LARGE: Rect = Rect {
    x: 1440.0,
    y: 0.0,
    w: 2560.0,
    h: 1415.0,
};

#[test]
fn size_matches_the_original() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/size_cases.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let area = &case["area"];
        let n = |key: &str| area[key].as_f64().unwrap();
        let work = Rect {
            x: n("x"),
            y: n("y"),
            w: n("width"),
            h: n("height"),
        };
        let share = case["ratio"].as_f64().unwrap_or(f64::NAN);
        let side = case["side"].as_f64().unwrap();
        assert_eq!(pet_side(share, work), side, "{case}");
    }
}

#[test]
fn portrait_is_lifted() {
    let portrait = Rect {
        x: 0.0,
        y: 0.0,
        w: 1080.0,
        h: 1895.0,
    };
    // 9% of 1895 is 171, lifted 1.6 times.
    assert_eq!(pet_side(9.0, portrait), 274.0);
    // But never wider than 60% of the display.
    let narrow = Rect {
        w: 600.0,
        h: 2000.0,
        ..portrait
    };
    assert_eq!(pet_side(18.0, narrow), 360.0);
}

#[test]
fn keep_size_freezes_points() {
    let mut sizing = Sizing::new(18.0, false);
    assert_eq!(sizing.side(LAPTOP), 259.0);
    assert_eq!(sizing.side(LARGE), 461.0, "follows the display");
    sizing.set_keep(true, LAPTOP);
    assert_eq!(sizing.side(LARGE), 259.0, "the size it had");
    // A new size is taken from the display the pet is on, then kept.
    sizing.set_share(12.0, LARGE);
    assert_eq!(sizing.side(LAPTOP), 307.0);
    sizing.set_keep(false, LAPTOP);
    assert_eq!(sizing.side(LAPTOP), 173.0);
    assert_eq!(sizing.kept(), None);
}

#[test]
fn a_kept_size_larger_than_the_display_is_dropped() {
    let small = Rect {
        x: 0.0,
        y: 0.0,
        w: 800.0,
        h: 600.0,
    };
    let sizing = Sizing::restore(9.0, true, Some(700.0), small);
    assert_eq!(sizing.side(small), 72.0, "back to its share");
    let sizing = Sizing::restore(9.0, true, Some(300.0), small);
    assert_eq!(sizing.side(LARGE), 300.0);
    // Without a saved size, it starts from the display.
    let sizing = Sizing::restore(9.0, true, None, small);
    assert_eq!(sizing.side(LARGE), 72.0);
}

#[test]
fn bad_shares_mean_the_default() {
    for share in [f64::NAN, f64::INFINITY, -3.0, 0.0] {
        assert_eq!(Sizing::new(share, false).side(LAPTOP), 259.0, "{share}");
    }
    // The original's range: up to 30% of the long side.
    assert_eq!(Sizing::new(90.0, false).side(LAPTOP), 432.0);
}

#[test]
fn resize_keeps_the_feet() {
    let body = |side: f64| Rect {
        x: side * 0.25,
        y: side * 0.4,
        w: side * 0.5,
        h: side * 0.5,
    };
    let saved = Saved {
        x: 400.0,
        y: 300.0,
        side: 240.0,
    };
    let grown = place(Some(saved), [480.0, 480.0], body(480.0), &[LAPTOP]);
    // The middle of the lower edge stays at (520, 540).
    assert_eq!((grown.x + grown.w / 2.0, grown.y + grown.h), (520.0, 540.0));
    assert_eq!(grown.w, 480.0);
}
