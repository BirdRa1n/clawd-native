use anim::{Clip, Easing, ImageRef, Key, Layer, Pose, Property, Track, sample};

fn at(x: f64) -> Pose {
    Pose {
        translate: [x, 0.0],
        ..Pose::IDENTITY
    }
}

fn slide(easing: Easing) -> Track {
    Track {
        property: Property::Transform,
        delay_ms: 0.0,
        duration_ms: 1000.0,
        iterations: None,
        alternate: false,
        fill_forwards: false,
        fill_backwards: false,
        keys: vec![
            Key {
                at: 0.0,
                pose: at(0.0),
                easing,
            },
            Key {
                at: 1.0,
                pose: at(10.0),
                easing: Easing::Linear,
            },
        ],
    }
}

fn base() -> Pose {
    at(-7.0)
}

fn x(track: &Track, t_ms: f64) -> f64 {
    sample(track, &base(), t_ms).translate[0]
}

#[test]
fn linear_midpoint() {
    assert_eq!(
        sample(&slide(Easing::Linear), &base(), 500.0).translate,
        [5.0, 0.0]
    );
}

#[test]
fn step_end_holds() {
    assert_eq!(x(&slide(Easing::StepEnd), 999.0), 0.0);
}

#[test]
fn infinite_wraps() {
    assert_eq!(x(&slide(Easing::Linear), 1250.0), 2.5);
}

#[test]
fn alternate_reverses() {
    let track = Track {
        alternate: true,
        ..slide(Easing::Linear)
    };
    assert_eq!(x(&track, 1250.0), 7.5);
}

#[test]
fn delay_uses_base() {
    let track = Track {
        delay_ms: 300.0,
        ..slide(Easing::Linear)
    };
    assert_eq!(sample(&track, &base(), 100.0), base());
}

#[test]
fn forwards_keeps_last() {
    let track = Track {
        iterations: Some(1.0),
        fill_forwards: true,
        fill_backwards: false,
        ..slide(Easing::Linear)
    };
    assert_eq!(x(&track, 5000.0), 10.0);
}

#[test]
fn without_forwards_returns_base() {
    let track = Track {
        iterations: Some(1.0),
        ..slide(Easing::Linear)
    };
    assert_eq!(sample(&track, &base(), 5000.0), base());
}

#[test]
fn ease_in_out_is_symmetric() {
    let track = slide(Easing::CubicBezier([0.42, 0.0, 0.58, 1.0]));
    assert!((x(&track, 500.0) - 5.0).abs() < 0.001);
    // Not linear: it must lag behind early on.
    assert!(x(&track, 200.0) < 1.5);
}

#[test]
fn opacity_track_leaves_transform_alone() {
    let mut track = Track {
        property: Property::Opacity,
        ..slide(Easing::Linear)
    };
    track.keys[1].pose.opacity = 0.0;
    let pose = sample(&track, &base(), 500.0);
    assert_eq!((pose.translate, pose.opacity), ([-7.0, 0.0], 0.5));
}

#[test]
fn json_round_trip() {
    let clip = Clip {
        version: 1,
        anchors: Default::default(),
        view_box: [0.0, 0.0, 64.0, 64.0],
        duration_ms: 1000.0,
        root: Layer {
            id: Some("body-js".into()),
            image: Some(ImageRef {
                file: "0.png".into(),
                rect: [1.0, 2.0, 3.0, 4.0],
            }),
            origin: [32.0, 64.0],
            base: base(),
            tracks: vec![slide(Easing::CubicBezier([0.42, 0.0, 0.58, 1.0]))],
            children: vec![],
        },
    };
    let json = serde_json::to_string(&clip).unwrap();
    assert_eq!(serde_json::from_str::<Clip>(&json).unwrap(), clip);
}
