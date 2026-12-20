use anim::{body_offset, eye_offset, shadow};

const EYES: [f64; 2] = [0.0, 0.0];

#[test]
fn centered() {
    assert_eq!(eye_offset([0.0, 0.0], EYES, 3.0), [0.0, 0.0]);
}

#[test]
fn far_right() {
    assert_eq!(eye_offset([1000.0, 0.0], EYES, 3.0), [2.55, 0.0]);
}

#[test]
fn near_is_scaled() {
    assert_eq!(eye_offset([150.0, 0.0], EYES, 3.0), [1.5, 0.0]);
}

#[test]
fn vertical_is_clamped() {
    assert_eq!(eye_offset([0.0, 1000.0], EYES, 3.0), [0.0, 1.5]);
}

#[test]
fn body_follows() {
    let [x, y] = body_offset([2.55, 0.0], 0.33);
    assert!((x - 0.8415).abs() < 0.001);
    assert_eq!(y, 0.0);
}

#[test]
fn shadow_follows_the_body() {
    assert_eq!(shadow(0.0, 0.15, 0.3), (1.0, 0.0));
    assert_eq!(shadow(2.0, 0.25, 0.5), (1.5, 1.0));
    assert_eq!(shadow(-2.0, 0.25, 0.5), (1.5, -1.0));
}
