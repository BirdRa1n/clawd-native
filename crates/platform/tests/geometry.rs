use platform::{Rect, flip_y};

#[test]
fn flip_y_round_trip() {
    let rect = Rect {
        x: 10.0,
        y: 20.0,
        w: 100.0,
        h: 50.0,
    };
    let flipped = flip_y(rect, 900.0);
    assert_eq!(flipped.y, 830.0);
    assert_eq!(flip_y(flipped, 900.0), rect);
}
