//! How much of the owner's teasing the pet puts up with.

use clawd_core::{Annoyance, Fall, Patience, Temper, Walls};

#[test]
fn many_clicks_in_a_row_are_too_much() {
    let mut temper = Temper::default();
    let lost: Vec<u64> = (0..12)
        .filter(|at| temper.annoy(Annoyance::Click, Patience::Usual, at * 500))
        .collect();
    assert_eq!(lost, [11]);
}

#[test]
fn walls_hurt_more_than_clicks() {
    let mut temper = Temper::default();
    let hits =
        [0, 4_000, 8_000, 12_000].map(|at| temper.annoy(Annoyance::Wall, Patience::Usual, at));
    assert_eq!(hits, [false, false, false, true]);
}

#[test]
fn it_forgets_with_time() {
    let mut temper = Temper::default();
    assert!((0..100).all(|at| !temper.annoy(Annoyance::Click, Patience::Usual, at * 2_000)));
}

#[test]
fn it_loses_it_again_as_easily_as_the_first_time() {
    let mut temper = Temper::default();
    let lost: Vec<u64> = (0..36)
        .filter(|at| temper.annoy(Annoyance::Click, Patience::Usual, at * 500))
        .collect();
    assert_eq!(lost, [11, 23, 35]);
}

#[test]
fn patience_says_how_much_it_takes() {
    let clicks = |patience| {
        let mut temper = Temper::default();
        (1..100).find(|at| temper.annoy(Annoyance::Click, patience, at * 500))
    };
    assert_eq!(clicks(Patience::Short), Some(6));
    assert_eq!(clicks(Patience::Usual), Some(12));
    assert_eq!(clicks(Patience::Long), Some(24));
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
