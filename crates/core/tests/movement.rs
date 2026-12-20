//! The paths the pet's window follows. Follows `animateWindowX`, `animateWindowParabola` in
//! `src/mini.js` and the walk in `src/roam.js` of clawd-on-desk.

use clawd_core::{Mover, Path};

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

#[test]
fn slide_starts_and_ends_exactly() {
    let path = Path::slide([10.0, 20.0], [110.0, 20.0], 1000.0, 100.0);
    assert!(close(path.at(1000.0), [10.0, 20.0]));
    assert!(close(path.at(1100.0), [110.0, 20.0]));
    // Eases out with t * (2 - t): three quarters of the way at half the time.
    assert!(close(path.at(1050.0), [85.0, 20.0]));
    assert!(!path.is_done(1099.0));
    assert!(path.is_done(1100.0));
}

#[test]
fn jump_peaks_at_40() {
    let path = Path::jump([0.0, 500.0], [0.0, 500.0], 0.0);
    assert_eq!(path.duration_ms(), 350.0);
    assert!(close(path.at(175.0), [0.0, 460.0]), "up is a smaller y");
    let path = Path::jump([0.0, 500.0], [200.0, 400.0], 0.0);
    let middle = path.at(175.0);
    assert!(close(middle, [150.0, 425.0 - 40.0]));
    assert!(close(path.at(350.0), [200.0, 400.0]));
}

#[test]
fn walk_takes_its_time() {
    // Free roam: 80 points per second, at least one second.
    let path = Path::walk([0.0, 0.0], [300.0, 400.0], 0.0, 80.0, 1000.0);
    assert_eq!(path.duration_ms(), 6250.0);
    let short = Path::walk([0.0, 0.0], [30.0, 40.0], 0.0, 80.0, 1000.0);
    assert_eq!(short.duration_ms(), 1000.0);
    // Mini mode: 120 points per second, no minimum.
    let crab = Path::walk([0.0, 0.0], [120.0, 0.0], 0.0, 120.0, 0.0);
    assert_eq!(crab.duration_ms(), 1000.0);
}

#[test]
fn a_new_path_starts_where_the_old_one_was() {
    let mut mover = Mover::new([0.0, 0.0]);
    mover.go(|from, now| Path::slide(from, [100.0, 0.0], now, 100.0), 0.0);
    let halfway = mover.frame(50.0).expect("moving");
    mover.go(
        |from, now| Path::slide(from, [0.0, 100.0], now, 100.0),
        50.0,
    );
    assert!(close(mover.position(50.0), halfway));
    assert!(close(mover.frame(150.0).expect("arrives"), [0.0, 100.0]));
    assert_eq!(mover.frame(160.0), None, "stands still");
    assert!(close(mover.position(500.0), [0.0, 100.0]));
}

#[test]
fn late_frames_do_not_overshoot() {
    let mut mover = Mover::new([0.0, 0.0]);
    mover.go(|from, now| Path::jump(from, [50.0, 0.0], now), 0.0);
    assert!(close(
        mover.frame(10_000.0).expect("last frame"),
        [50.0, 0.0]
    ));
    assert!(!mover.is_moving());
    // A clock that goes back gives the start, not a point before it.
    let path = Path::slide([0.0, 0.0], [10.0, 0.0], 100.0, 100.0);
    assert!(close(path.at(0.0), [0.0, 0.0]));
}

#[test]
fn stopping_keeps_the_place() {
    let mut mover = Mover::new([0.0, 0.0]);
    mover.go(|from, now| Path::slide(from, [100.0, 0.0], now, 100.0), 0.0);
    let at = mover.stop(50.0);
    assert!(close(at, [75.0, 0.0]));
    assert!(!mover.is_moving());
    mover.place([5.0, 5.0]);
    assert!(close(mover.position(60.0), [5.0, 5.0]));
    assert_eq!(mover.frame(70.0), None);
}

#[test]
fn going_nowhere_is_not_moving() {
    let mut mover = Mover::new([3.0, 4.0]);
    mover.go(|from, now| Path::slide(from, [3.0, 4.0], now, 100.0), 0.0);
    assert!(!mover.is_moving());
    let bad = Path::slide([0.0, 0.0], [f64::NAN, 0.0], 0.0, 100.0);
    assert!(close(bad.end(), [0.0, 0.0]), "a broken target stays put");
}
