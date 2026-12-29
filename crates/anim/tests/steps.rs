use anim::{
    Clip, Easing, ImageRef, Key, Layer, Pose, Property, TICKS_PER_SECOND, Track, fade,
    largest_scale, on_ticks, on_ticks_of, reach, redraws_per_second, rest_after, steps, steps_of,
};

fn track(duration_ms: f64, keys: &[(f64, f64, Easing)]) -> Track {
    let pose = |y| Pose {
        scale: [1.0, y],
        ..Pose::IDENTITY
    };
    Track {
        property: Property::Transform,
        delay_ms: 0.0,
        duration_ms,
        iterations: None,
        alternate: false,
        fill_forwards: false,
        fill_backwards: false,
        keys: keys
            .iter()
            .map(|(at, y, easing)| Key {
                at: *at,
                pose: pose(*y),
                easing: *easing,
            })
            .collect(),
    }
}

#[test]
fn slow_motion_takes_few_steps() {
    // Breathing: the top, 40 units from the pivot, travels 1.2 units up and down.
    let linear = Easing::Linear;
    let breathe = track(
        3200.0,
        &[(0.0, 1.0, linear), (0.5, 1.03, linear), (1.0, 1.0, linear)],
    );
    let steps = steps(&breathe, 40.0, 0.125);
    // 2.4 units of travel in moves of at least 0.125.
    assert!((10..=20).contains(&steps.len()), "{}", steps.len());
    for pair in steps.windows(2) {
        let moved = (pair[0].1.scale[1] - pair[1].1.scale[1]).abs() * 40.0;
        assert!((0.125..0.5).contains(&moved), "{moved}");
    }
}

#[test]
fn fast_motion_is_capped_at_the_clock() {
    let linear = Easing::Linear;
    let fast = track(1000.0, &[(0.0, 1.0, linear), (1.0, 5.0, linear)]);
    assert_eq!(steps(&fast, 40.0, 0.125).len(), 24);
}

#[test]
fn a_motion_that_plays_once_uses_every_frame() {
    let linear = Easing::Linear;
    let once = Track {
        iterations: Some(1.0),
        ..track(1000.0, &[(0.0, 1.0, linear), (1.0, 5.0, linear)])
    };
    assert_eq!(steps(&once, 40.0, 0.01).len(), 60);
    // Jumps have nothing in between to show, so they stay on the clock of the loops.
    let hold = Easing::StepEnd;
    let jumps = Track {
        iterations: Some(1.0),
        ..track(1010.0, &[(0.0, 1.0, hold), (1.0, 5.0, hold)])
    };
    let clip = on_ticks(&clip(vec![jumps]));
    assert_eq!(first(&clip).duration_ms, 24.0 * TICK_MS);
}

#[test]
fn jumps_keep_their_exact_time() {
    let hold = Easing::StepEnd;
    let blink = track(
        4000.0,
        &[(0.0, 1.0, hold), (0.953, 0.1, hold), (1.0, 1.0, hold)],
    );
    let steps = steps(&blink, 5.0, 0.125);
    let times: Vec<f64> = steps.iter().map(|(at, _)| *at).collect();
    assert_eq!(times, [0.0, 0.953]);
}

#[test]
fn finite_tracks_end_on_the_last_pose() {
    let linear = Easing::Linear;
    let mut once = track(1000.0, &[(0.0, 1.0, linear), (1.0, 5.0, linear)]);
    once.iterations = Some(1.0);
    let steps = steps(&once, 40.0, 0.125);
    let (at, pose) = steps.last().unwrap();
    assert!(*at < 1.0);
    assert_eq!(pose.scale[1], 5.0);
}

fn layer(scale: f64, children: Vec<Layer>) -> Layer {
    Layer {
        id: None,
        image: None,
        origin: [0.0, 0.0],
        base: Pose {
            scale: [scale, scale],
            ..Pose::IDENTITY
        },
        tracks: Vec::new(),
        children,
    }
}

#[test]
fn reach_follows_nested_transforms() {
    let mut picture = layer(2.0, Vec::new());
    picture.base.translate = [10.0, 0.0];
    picture.image = Some(ImageRef {
        file: String::new(),
        rect: [0.0, 0.0, 3.0, 0.0],
    });
    // The far corner is at 10 + 2 * 3.
    let mut group = layer(1.0, vec![picture]);
    assert_eq!(reach(&group), 16.0);
    group.origin = [16.0, 0.0];
    assert_eq!(reach(&group), 6.0);
}

#[test]
fn largest_scale_counts_the_animation() {
    let mut growing = layer(0.0, Vec::new());
    let linear = Easing::Linear;
    growing.tracks = vec![track(1000.0, &[(0.0, 0.0, linear), (1.0, 4.0, linear)])];
    assert_eq!(largest_scale(&growing), 4.0);
}

const TICK_MS: f64 = 1000.0 / TICKS_PER_SECOND;
// The pet in a 128-point window on a 2x display, 64 units wide.
const PIXELS_PER_UNIT: f64 = 4.0;

/// One picture, 20 units from its pivot, per track.
fn clip(tracks: Vec<Track>) -> Clip {
    let parts = tracks.into_iter().map(|track| {
        let mut part = layer(1.0, Vec::new());
        part.image = Some(ImageRef {
            file: String::new(),
            rect: [0.0, 0.0, 0.0, 20.0],
        });
        part.tracks = vec![track];
        part
    });
    Clip {
        version: 1,
        anchors: Default::default(),
        view_box: [0.0, 0.0, 64.0, 64.0],
        duration_ms: 0.0,
        root: layer(1.0, parts.collect()),
    }
}

fn first(clip: &Clip) -> &Track {
    &clip.root.children[0].tracks[0]
}

fn swing(duration_ms: f64, delay_ms: f64) -> Track {
    let linear = Easing::Linear;
    let keys = [(0.0, 1.0, linear), (0.5, 3.0, linear), (1.0, 1.0, linear)];
    Track {
        delay_ms,
        ..track(duration_ms, &keys)
    }
}

#[test]
fn parts_change_together() {
    let parts = clip(vec![
        swing(500.0, -250.0),
        swing(1600.0, 0.0),
        swing(1800.0, 130.0),
    ]);
    assert!(redraws_per_second(&parts, PIXELS_PER_UNIT) > 20.0);
    let redraws = redraws_per_second(&on_ticks(&parts), PIXELS_PER_UNIT);
    assert!(redraws <= TICKS_PER_SECOND, "{redraws}");
}

#[test]
fn short_loops_keep_moving() {
    let hold = Easing::StepEnd;
    let shake = track(
        100.0,
        &[(0.0, 1.0, hold), (0.5, 3.0, hold), (1.0, 1.0, hold)],
    );
    let clip = on_ticks(&clip(vec![shake]));
    assert_eq!(first(&clip).duration_ms, 2.0 * TICK_MS);
    assert_eq!(steps(first(&clip), 20.0, 0.125).len(), 2);
}

#[test]
fn short_blinks_are_not_lost() {
    let hold = Easing::StepEnd;
    // Closed for 24 ms, between two ticks.
    let keys = [
        (0.0, 1.0, hold),
        (0.951, 0.1, hold),
        (0.957, 1.0, hold),
        (1.0, 1.0, hold),
    ];
    let clip = on_ticks(&clip(vec![track(4000.0, &keys)]));
    let poses: Vec<f64> = steps(first(&clip), 20.0, 0.125)
        .iter()
        .map(|(_, pose)| pose.scale[1])
        .collect();
    assert_eq!(poses, [1.0, 0.1, 1.0]);
}

#[test]
fn one_time_ends_in_its_last_pose() {
    let linear = Easing::Linear;
    for duration in [30.0, 350.0, 1010.0] {
        let once = Track {
            iterations: Some(1.0),
            fill_forwards: true,
            ..track(duration, &[(0.0, 1.0, linear), (1.0, 5.0, linear)])
        };
        let clip = on_ticks(&clip(vec![once]));
        let steps = steps(first(&clip), 20.0, 0.125);
        assert_eq!(steps.last().unwrap().1.scale[1], 5.0, "{duration}");
    }
}

#[test]
fn still_clip_costs_nothing() {
    let linear = Easing::Linear;
    let still = track(1000.0, &[(0.0, 1.0, linear), (1.0, 1.0, linear)]);
    assert_eq!(
        redraws_per_second(&on_ticks(&clip(vec![still])), PIXELS_PER_UNIT),
        0.0
    );
    assert_eq!(redraws_per_second(&clip(Vec::new()), PIXELS_PER_UNIT), 0.0);
}

#[test]
fn more_poses_than_ticks_are_spread_out() {
    let keys: Vec<_> = (0..=48)
        .map(|n| (f64::from(n) / 48.0, f64::from(n), Easing::StepEnd))
        .collect();
    let turn = clip(vec![track(1000.0, &keys)]);
    let poses: Vec<f64> = steps(first(&on_ticks(&turn)), 40.0, 0.1)
        .iter()
        .map(|(_, pose)| pose.scale[1])
        .collect();
    assert_eq!(poses.len(), 24);
    assert!(poses[23] >= 45.0, "it gets to the end: {poses:?}");
}

#[test]
fn fade_uses_the_clock() {
    assert_eq!(fade(0.0, true), None);
    let appears = fade(250.0, true).unwrap();
    assert_eq!(appears.duration_ms, 250.0);
    let opacity: Vec<_> = steps(&appears, 0.0, 1.0)
        .into_iter()
        .map(|(at, pose)| ((at * 15.0).round(), pose.opacity))
        .collect();
    // 15 frames: invisible, starting slowly, and there.
    assert_eq!(opacity[0], (0.0, 0.0));
    let middle = opacity.iter().find(|(frame, _)| *frame >= 5.0).unwrap();
    assert!(middle.1 < 1.0 / 3.0, "{opacity:?}");
    assert_eq!(opacity.last().unwrap(), &(14.0, 1.0));
    let leaves = fade(1_000.0, false).unwrap();
    assert!(steps(&leaves, 0.0, 1.0).len() <= 60);
    assert_eq!(steps(&leaves, 0.0, 1.0).last().unwrap().1.opacity, 0.0);
}

#[test]
fn rests_at_the_start_of_a_loop() {
    let after = |tracks, duration_ms| {
        rest_after(&Clip {
            duration_ms,
            ..clip(tracks)
        })
    };
    assert_eq!(after(Vec::new(), 0.0), None, "it never moves");
    assert_eq!(after(Vec::new(), 4_000.0), Some(8_000.0));
    assert_eq!(after(Vec::new(), 1_000.0), Some(5_000.0));
    assert_eq!(after(Vec::new(), 20_000.0), Some(20_000.0));
}

#[test]
fn the_owner_can_pick_the_clock_of_the_loops() {
    let sway = [
        (0.0, 0.0, Easing::Linear),
        (0.5, 90.0, Easing::Linear),
        (1.0, 0.0, Easing::Linear),
    ];
    let clip = clip(vec![track(1000.0, &sway)]);
    for loops in [12.0, 24.0, 30.0, 60.0] {
        let clip = on_ticks_of(&clip, loops);
        let held = steps_of(first(&clip), loops, 40.0, 0.1).len();
        assert_eq!(held as f64, loops);
    }
}
