//! Colours applied to pixels.

use platform::tint_rgba;

const HALF: [[f64; 4]; 3] = [
    [0.5, 0.0, 0.0, 0.0],
    [0.0, 0.5, 0.0, 0.0],
    [0.0, 0.0, 0.5, 0.0],
];
const SWAP: [[f64; 4]; 3] = [
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [1.0, 0.0, 0.0, 0.0],
];

#[test]
fn colours_follow_the_steps() {
    let mut pixels = [200, 100, 0, 255, 10, 20, 30, 255];
    tint_rgba(&mut pixels, false, &[HALF]);
    assert_eq!(pixels, [100, 50, 0, 255, 5, 10, 15, 255]);
    tint_rgba(&mut pixels, false, &[SWAP]);
    assert_eq!(pixels, [0, 50, 100, 255, 15, 10, 5, 255]);
}

#[test]
fn alpha_is_kept_and_respected() {
    // Half transparent, premultiplied: the colour is worked out on (200, 100, 0) and stored halved.
    let mut pixels = [100, 50, 0, 128];
    tint_rgba(&mut pixels, true, &[SWAP]);
    assert_eq!(pixels, [0, 50, 100, 128]);
    // Not premultiplied: as it is.
    let mut pixels = [200, 100, 0, 128];
    tint_rgba(&mut pixels, false, &[SWAP]);
    assert_eq!(pixels, [0, 100, 200, 128]);
    // Fully transparent pixels are left alone, whatever they hold.
    let mut pixels = [9, 8, 7, 0];
    tint_rgba(&mut pixels, true, &[SWAP]);
    assert_eq!(pixels, [9, 8, 7, 0]);
}

#[test]
fn no_steps_change_nothing() {
    let mut pixels = [1, 2, 3, 4];
    tint_rgba(&mut pixels, true, &[]);
    assert_eq!(pixels, [1, 2, 3, 4]);
}
