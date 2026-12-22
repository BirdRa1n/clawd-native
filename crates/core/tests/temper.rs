//! How much of the owner's teasing the pet puts up with.

use clawd_core::{Annoyance, Fall, Temper, Walls};

#[test]
fn many_clicks_in_a_row_are_too_much() {
    let mut temper = Temper::default();
    let lost: Vec<u64> = (0..12)
        .filter(|at| temper.annoy(Annoyance::Click, at * 500))
        .collect();
    assert_eq!(lost, [11]);
}

#[test]
fn walls_hurt_more_than_clicks() {
    let mut temper = Temper::default();
    let hits = [0, 4_000, 8_000, 12_000].map(|at| temper.annoy(Annoyance::Wall, at));
    assert_eq!(hits, [false, false, false, true]);
}

#[test]
fn it_forgets_with_time() {
    let mut temper = Temper::default();
    assert!((0..100).all(|at| !temper.annoy(Annoyance::Click, at * 2_000)));
}

#[test]
fn it_rests_after_losing_it() {
    let mut temper = Temper::default();
    let mut lose = |from: u64| (0..4).any(|at| temper.annoy(Annoyance::Wall, from + at * 100));
    assert!(lose(0));
    assert!(!lose(10_000));
    assert!(!lose(59_000));
    // Nothing of the rest counts.
    assert!(lose(61_000));
}

#[test]
fn a_throw_counts_the_walls_it_hits() {
    let walls = Walls {
        min_x: 0.0,
        max_x: 300.0,
        min_y: 0.0,
    };
    let mut fall = Fall::throw([150.0, 100.0], [2_000.0, 0.0], 800.0, Some(walls), 0.0).unwrap();
    let mut now = 0.0;
    while !fall.is_over() {
        now += 16.0;
        fall.step(now);
    }
    assert!(fall.wall_hits() >= 1);
    let mut drop = Fall::drop([150.0, 100.0], 800.0, 0.0).unwrap();
    drop.step(16.0);
    assert_eq!(drop.wall_hits(), 0);
}
