//! How much of the owner's teasing the pet puts up with.

use clawd_core::{Annoyance, Fall, Outburst, Patience, Temper, Walls};

/// Whether this click or hit is one too many; a warning is not.
fn loses_it(temper: &mut Temper, what: Annoyance, patience: Patience, now: u64) -> bool {
    !matches!(
        temper.annoy(what, patience, now),
        None | Some(Outburst::Warning)
    )
}

#[test]
fn many_clicks_in_a_row_are_too_much() {
    let mut temper = Temper::default();
    let lost: Vec<u64> = (0..12)
        .filter(|at| loses_it(&mut temper, Annoyance::Click, Patience::Usual, at * 500))
        .collect();
    assert_eq!(lost, [11]);
}

#[test]
fn walls_hurt_more_than_clicks() {
    let mut temper = Temper::default();
    let hits = [0, 4_000, 8_000, 12_000]
        .map(|at| loses_it(&mut temper, Annoyance::Wall, Patience::Usual, at));
    assert_eq!(hits, [false, false, false, true]);
}

#[test]
fn it_forgets_with_time() {
    let mut temper = Temper::default();
    assert!((0..100).all(|at| !loses_it(
        &mut temper,
        Annoyance::Click,
        Patience::Usual,
        at * 2_000
    )));
}

#[test]
fn it_loses_it_again_as_easily_as_the_first_time() {
    let mut temper = Temper::default();
    let lost: Vec<u64> = (0..36)
        .filter(|at| loses_it(&mut temper, Annoyance::Click, Patience::Usual, at * 500))
        .collect();
    assert_eq!(lost, [11, 23, 35]);
}

#[test]
fn patience_says_how_much_it_takes() {
    let clicks = |patience| {
        let mut temper = Temper::default();
        (1..100).find(|at| loses_it(&mut temper, Annoyance::Click, patience, at * 500))
    };
    assert_eq!(clicks(Patience::Short), Some(6));
    assert_eq!(clicks(Patience::Usual), Some(12));
    assert_eq!(clicks(Patience::Long), Some(24));
}

#[test]
fn each_tantrum_is_worse_until_it_starts_over() {
    let mut temper = Temper::default();
    let seen: Vec<_> = (0..60)
        .filter_map(|at| {
            Some((
                at,
                temper.annoy(Annoyance::Click, Patience::Usual, at * 500)?,
            ))
        })
        .collect();
    use Outburst::*;
    assert_eq!(
        seen,
        [
            (5, Warning),
            (11, Stomp),
            (17, Warning),
            (23, Drive),
            (29, Warning),
            (35, Steal),
            (41, Warning),
            (47, Explode),
            (53, Warning),
            (59, Stomp),
        ]
    );
}

#[test]
fn left_alone_it_starts_over() {
    let lost = |pause: u64| {
        let mut temper = Temper::default();
        let mut tease = |from: u64| {
            (0..6)
                .filter_map(|at| temper.annoy(Annoyance::Click, Patience::Short, from + at * 100))
                .last()
        };
        assert_eq!(tease(0), Some(Outburst::Stomp));
        tease(500 + pause)
    };
    assert_eq!(lost(119_999), Some(Outburst::Drive));
    assert_eq!(lost(120_000), Some(Outburst::Stomp));
}

#[test]
fn it_warns_once_and_again_after_it_forgot() {
    let mut temper = Temper::default();
    let mut click = |at| temper.annoy(Annoyance::Click, Patience::Usual, at);
    let first: Vec<_> = (0..8).filter_map(|at| click(at * 100)).collect();
    assert_eq!(first, [Outburst::Warning]);
    let later: Vec<_> = (0..8).filter_map(|at| click(60_000 + at * 100)).collect();
    assert_eq!(later, [Outburst::Warning]);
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
