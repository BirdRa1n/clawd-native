use platform::{Rect, Saved, hit_rect, load_saved, place, store_saved};

const fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect { x, y, w, h }
}

const PRIMARY: Rect = rect(0.0, 0.0, 1440.0, 900.0);
const SECONDARY: Rect = rect(1440.0, 0.0, 2560.0, 1440.0);
const SIZE: [f64; 2] = [128.0, 128.0];
const FAR: Saved = Saved {
    x: 3000.0,
    y: 500.0,
};

#[test]
fn hit_rect_scales() {
    let pet = rect(10.0, 20.0, 128.0, 128.0);
    let body = hit_rect(pet, [0.0, 0.0, 64.0, 64.0], [16.0, 32.0, 32.0, 32.0]);
    assert_eq!(body, rect(42.0, 84.0, 64.0, 64.0));
}

#[test]
fn hit_rect_honours_the_view_box_origin() {
    let pet = rect(0.0, 0.0, 100.0, 100.0);
    let body = hit_rect(pet, [-10.0, -10.0, 50.0, 50.0], [0.0, 0.0, 10.0, 10.0]);
    assert_eq!(body, rect(20.0, 20.0, 20.0, 20.0));
}

#[test]
fn default_corner() {
    assert_eq!(
        place(None, SIZE, &[PRIMARY]),
        rect(1292.0, 752.0, 128.0, 128.0)
    );
}

#[test]
fn missing_display_returns_to_primary() {
    assert_eq!(
        place(Some(FAR), SIZE, &[PRIMARY]),
        rect(1312.0, 500.0, 128.0, 128.0)
    );
}

#[test]
fn secondary_is_kept() {
    assert_eq!(
        place(Some(FAR), SIZE, &[PRIMARY, SECONDARY]),
        rect(3000.0, 500.0, 128.0, 128.0)
    );
}

#[test]
fn pet_larger_than_the_display_shows_its_top_left() {
    let placed = place(Some(FAR), [2000.0, 2000.0], &[PRIMARY]);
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
    };
    assert_eq!(
        place(Some(saved), SIZE, &[PRIMARY, with_dock]),
        rect(2600.0, 1232.0, 128.0, 128.0)
    );
}

#[test]
fn dropping_past_the_outer_edge_stays_on_that_display() {
    let saved = Saved {
        x: 3990.0,
        y: 500.0,
    };
    assert_eq!(
        place(Some(saved), SIZE, &[PRIMARY, SECONDARY]),
        rect(3872.0, 500.0, 128.0, 128.0)
    );
}
