use anim::{Easing, ImageRef, Key, Layer, Pose, Property, Track, largest_scale, reach, steps};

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
    let steps = steps(&breathe, 40.0, 0.125, 24.0);
    // 2.4 units of travel in moves of at least 0.125.
    assert!((10..=20).contains(&steps.len()), "{}", steps.len());
    for pair in steps.windows(2) {
        let moved = (pair[0].1.scale[1] - pair[1].1.scale[1]).abs() * 40.0;
        assert!((0.125..0.25).contains(&moved), "{moved}");
    }
}

#[test]
fn fast_motion_is_capped_at_the_frame_rate() {
    let linear = Easing::Linear;
    let fast = track(1000.0, &[(0.0, 1.0, linear), (1.0, 5.0, linear)]);
    assert_eq!(steps(&fast, 40.0, 0.125, 24.0).len(), 24);
}

#[test]
fn jumps_keep_their_exact_time() {
    let hold = Easing::StepEnd;
    let blink = track(
        4000.0,
        &[(0.0, 1.0, hold), (0.953, 0.1, hold), (1.0, 1.0, hold)],
    );
    let steps = steps(&blink, 5.0, 0.125, 24.0);
    let times: Vec<f64> = steps.iter().map(|(at, _)| *at).collect();
    assert_eq!(times, [0.0, 0.953]);
}

#[test]
fn finite_tracks_end_on_the_last_pose() {
    let linear = Easing::Linear;
    let mut once = track(1000.0, &[(0.0, 1.0, linear), (1.0, 5.0, linear)]);
    once.iterations = Some(1.0);
    let steps = steps(&once, 40.0, 0.125, 24.0);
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
