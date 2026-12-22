use clawd_core::{Hold, Roam, Way, roam_target};

const WORK: [f64; 4] = [0.0, 25.0, 1440.0, 875.0];
const PET: f64 = 240.0;

fn window(x: f64, y: f64) -> [f64; 4] {
    [x, y, PET, PET]
}

/// Gives these numbers in turn, then the last one forever.
fn numbers(list: &[f64]) -> impl FnMut() -> f64 + '_ {
    let mut i = 0;
    move || {
        let n = list[i.min(list.len() - 1)];
        i += 1;
        n
    }
}

#[test]
fn first_walk_after_8_s() {
    let mut roam = Roam::new();
    // Off by default.
    assert!(!roam.allow(Hold::Free, 0));
    assert_eq!(roam.next_wake(), None);
    roam.set_on(true);
    roam.allow(Hold::Free, 1_000);
    assert_eq!(roam.next_wake(), Some(9_000));
    assert!(!roam.is_due(8_999));
    assert!(roam.is_due(9_000));
    roam.start(Some([500.0, 300.0]), 9_000);
    assert!(roam.is_walking());
    assert_eq!(roam.next_wake(), None);
    roam.arrived(14_000);
    // 4 s between walks.
    assert_eq!(roam.next_wake(), Some(18_000));
    // No place to go: it tries again later.
    roam.start(None, 18_000);
    assert_eq!(roam.next_wake(), Some(22_000));
    // A drag holds it without starting over.
    roam.allow(Hold::Held, 20_000);
    roam.allow(Hold::Free, 21_000);
    assert_eq!(roam.next_wake(), Some(25_000));
}

#[test]
fn work_ends_the_walk() {
    let mut roam = Roam::new();
    roam.set_on(true);
    roam.allow(Hold::Free, 0);
    roam.start(Some([500.0, 300.0]), 8_000);
    // Anything else stops it at once, and the next walk waits the full 8 s again.
    assert!(roam.allow(Hold::Blocked, 9_000));
    assert!(!roam.is_walking());
    assert_eq!(roam.next_wake(), None);
    assert!(!roam.allow(Hold::Blocked, 9_500));
    roam.allow(Hold::Free, 10_000);
    assert_eq!(roam.next_wake(), Some(18_000));
    // Turning it off stops a walk too.
    roam.start(Some([500.0, 300.0]), 18_000);
    assert!(roam.set_on(false));
    assert!(!roam.is_walking());
    assert_eq!(roam.next_wake(), None);
}

#[test]
fn targets_stay_inside() {
    // 15% away from the edges of the work area: x from 216 to 984, y from 156 to 529.
    let inside = |[x, y]: [f64; 2]| (216.0..=984.0).contains(&x) && (156.0..=529.0).contains(&y);
    for random in [0.0, 0.3, 0.5, 0.99] {
        let to = roam_target(
            window(600.0, 300.0),
            WORK,
            Way::Free,
            None,
            numbers(&[random, 1.0 - random]),
        );
        let to = to.expect("a place to go");
        assert!(inside(to), "{to:?}");
    }
    // Close to where it is: tried again, then the farthest corner.
    let to = roam_target(
        window(600.0, 300.0),
        WORK,
        Way::Free,
        None,
        numbers(&[0.5, 0.4]),
    );
    assert_eq!(
        to,
        Some([216.0, 529.0]),
        "the first of the farthest corners"
    );
    let to = roam_target(
        window(600.0, 300.0),
        WORK,
        Way::Free,
        None,
        numbers(&[0.5, 0.4, 0.0, 0.0]),
    );
    assert_eq!(to, Some([216.0, 156.0]));
}

#[test]
fn small_screens_have_no_target() {
    let small = [0.0, 0.0, 300.0, 300.0];
    assert_eq!(
        roam_target(window(0.0, 0.0), small, Way::Free, None, numbers(&[0.5])),
        None
    );
    assert_eq!(
        roam_target(window(0.0, 0.0), small, Way::Floor, None, numbers(&[0.5])),
        None
    );
    let bad = [0.0, 0.0, f64::NAN, 900.0];
    assert_eq!(
        roam_target(window(0.0, 0.0), bad, Way::Free, None, numbers(&[0.5])),
        None
    );
}

#[test]
fn sideways_with_gravity() {
    let to = roam_target(
        window(600.0, 700.0),
        WORK,
        Way::Floor,
        None,
        numbers(&[0.0]),
    )
    .unwrap();
    // The height stays, even outside the band.
    assert_eq!(to, [216.0, 700.0]);
    // Too close every time: the farther end.
    let to = roam_target(
        window(600.0, 700.0),
        WORK,
        Way::Floor,
        None,
        numbers(&[0.5]),
    )
    .unwrap();
    assert_eq!(to, [216.0, 700.0]);
}
