use platform::{Rect, Saved, load_saved, pinned_body, place, rest_range, store_saved};

const fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

const PRIMARY: Rect = rect(0.0, 0.0, 1440.0, 900.0);
const SECONDARY: Rect = rect(1440.0, 0.0, 2560.0, 1440.0);
const SIZE: [f64; 2] = [128.0, 128.0];
/// A body that fills its window.
const ALL: Rect = rect(0.0, 0.0, 128.0, 128.0);
const FAR: Saved = Saved {
    x: 3000.0,
    y: 500.0,
    side: 128.0,
};

#[test]
fn default_corner() {
    assert_eq!(
        place(None, SIZE, ALL, &[PRIMARY]),
        rect(1292.0, 752.0, 128.0, 128.0)
    );
}

#[test]
fn a_pinned_pet_goes_past_the_top_and_the_bottom() {
    let body = pinned_body(rect(20.0, 30.0, 88.0, 90.0), 128.0);
    let at = |x, y| {
        let saved = Saved { x, y, side: 128.0 };
        let there = place(Some(saved), SIZE, body, &[PRIMARY]);
        [there.x, there.y]
    };
    // 60% of the window above, 25% below, and the sides as always.
    assert_eq!(at(500.0, -500.0), [500.0, -77.0]);
    assert_eq!(at(500.0, 2_000.0), [500.0, 900.0 - 128.0 + 32.0]);
    assert_eq!(at(-300.0, 400.0), [-20.0, 400.0]);
}

#[test]
fn missing_display_returns_to_primary() {
    assert_eq!(
        place(Some(FAR), SIZE, ALL, &[PRIMARY]),
        rect(1312.0, 500.0, 128.0, 128.0)
    );
}

#[test]
fn secondary_is_kept() {
    assert_eq!(
        place(Some(FAR), SIZE, ALL, &[PRIMARY, SECONDARY]),
        rect(3000.0, 500.0, 128.0, 128.0)
    );
}

#[test]
fn pet_larger_than_the_display_shows_its_top_left() {
    let placed = place(
        Some(FAR),
        [2000.0, 2000.0],
        rect(0.0, 0.0, 2000.0, 2000.0),
        &[PRIMARY],
    );
    assert_eq!((placed.x, placed.y), (0.0, 0.0));
}

#[test]
fn corrupt_file_is_none() {
    let path = std::env::temp_dir().join(format!("clawd-corrupt-{}.json", std::process::id()));
    std::fs::write(&path, "{oops").unwrap();
    let saved = load_saved(&path);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(saved, None);
}

#[test]
fn saved_position_round_trips() {
    let dir = std::env::temp_dir().join(format!("clawd-saved-{}", std::process::id()));
    let path = dir.join("nested/position.json");
    store_saved(&path, &FAR).unwrap();
    store_saved(&path, &FAR).unwrap();
    let saved = load_saved(&path);
    let files = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!((saved, files), (Some(FAR), 1));
}

#[test]
fn dropping_over_the_dock_stays_on_that_display() {
    let with_dock = rect(1440.0, 0.0, 2560.0, 1360.0);
    let saved = Saved {
        x: 2600.0,
        y: 1300.0,
        side: 128.0,
    };
    assert_eq!(
        place(Some(saved), SIZE, ALL, &[PRIMARY, with_dock]),
        rect(2600.0, 1232.0, 128.0, 128.0)
    );
}

#[test]
fn dropping_past_the_outer_edge_stays_on_that_display() {
    let saved = Saved {
        x: 3990.0,
        y: 500.0,
        side: 128.0,
    };
    assert_eq!(
        place(Some(saved), SIZE, ALL, &[PRIMARY, SECONDARY]),
        rect(3872.0, 500.0, 128.0, 128.0)
    );
}

/// 240 points of window, with the body at the bottom.
const ROOMY: [f64; 2] = [240.0, 240.0];
const BODY: Rect = rect(80.0, 130.0, 80.0, 100.0);

#[test]
fn body_can_touch_the_edge() {
    let at = |x, y| place(Some(Saved { x, y, side: 240.0 }), ROOMY, BODY, &[PRIMARY]);
    assert_eq!(at(-80.0, -130.0), rect(-80.0, -130.0, 240.0, 240.0));
    assert_eq!(at(1280.0, 670.0), rect(1280.0, 670.0, 240.0, 240.0));
    assert_eq!(at(-500.0, -500.0), rect(-80.0, -130.0, 240.0, 240.0));
    assert_eq!(at(5000.0, 5000.0), rect(1280.0, 670.0, 240.0, 240.0));
}

#[test]
fn another_window_size_keeps_the_feet_in_place() {
    // Written before the window had room around the body.
    let path = std::env::temp_dir().join(format!("clawd-old-{}.json", std::process::id()));
    std::fs::write(&path, r#"{"x":600.0,"y":400.0}"#).unwrap();
    let saved = load_saved(&path);
    std::fs::remove_file(&path).unwrap();
    let placed = place(saved, ROOMY, BODY, &[PRIMARY]);
    assert_eq!(placed, rect(544.0, 288.0, 240.0, 240.0));
}

#[test]
fn the_default_corner_is_for_the_body() {
    let placed = place(None, ROOMY, BODY, &[PRIMARY]);
    assert_eq!((placed.x + 160.0, placed.y + 230.0), (1420.0, 880.0));
}

#[test]
fn the_body_decides_the_display() {
    // The middle of the window is still on the first display, the body is not.
    let body = rect(200.0, 130.0, 40.0, 100.0);
    let saved = Saved {
        x: 1260.0,
        y: 100.0,
        side: 240.0,
    };
    let placed = place(Some(saved), ROOMY, body, &[PRIMARY, SECONDARY]);
    assert_eq!(placed, rect(1260.0, 100.0, 240.0, 240.0));
}

/// Where gravity's floor and walls are: the places the body rests at against each side of the
/// display it is closest to.
#[test]
fn rest_range_is_on_the_nearest_display() {
    let body = Rect {
        x: 50.0,
        y: 60.0,
        w: 100.0,
        h: 120.0,
    };
    let areas = [
        Rect {
            x: 0.0,
            y: 25.0,
            w: 1440.0,
            h: 875.0,
        },
        Rect {
            x: 1440.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
        },
    ];
    // Body in the middle of the second display.
    let range = rest_range([1900.0, 300.0], body, &areas);
    assert_eq!(range, Some([1390.0, 3210.0, -60.0, 900.0]));
    // Its body half off the first one, in the air.
    let range = rest_range([-80.0, 100.0], body, &areas);
    assert_eq!(range, Some([-50.0, 1290.0, -35.0, 720.0]));
    assert_eq!(rest_range([0.0, 0.0], body, &[]), None);
}
