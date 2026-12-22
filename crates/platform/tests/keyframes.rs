#![cfg(target_os = "macos")]

use anim::{Easing, Key, Pose, Property, Track};
use platform::macos::{KeyframeSpec, to_smooth_specs, to_specs};

fn fade() -> Track {
    let gone = Pose {
        opacity: 0.0,
        ..Pose::IDENTITY
    };
    let key = |at, pose| Key {
        at,
        pose,
        easing: Easing::StepEnd,
    };
    Track {
        property: Property::Opacity,
        delay_ms: 0.0,
        duration_ms: 2000.0,
        iterations: None,
        alternate: false,
        fill_forwards: false,
        fill_backwards: false,
        keys: vec![
            key(0.0, Pose::IDENTITY),
            key(0.5, gone),
            key(1.0, Pose::IDENTITY),
        ],
    }
}

fn only(track: &Track) -> KeyframeSpec {
    let mut specs = to_specs(track, &anim::steps(track, 1.0, 0.1), &Pose::IDENTITY, 1);
    assert_eq!(specs.len(), 1);
    specs.remove(0)
}

#[test]
fn infinite_repeat() {
    let spec = only(&fade());
    assert_eq!((spec.repeat, spec.duration_s), (f32::INFINITY, 2.0));
}

#[test]
fn discrete_times_have_one_more_entry_than_values() {
    let spec = only(&fade());
    assert_eq!(spec.values, [1.0, 0.0]);
    assert_eq!(spec.key_times, [0.0, 0.5, 1.0]);
}

#[test]
fn only_changed_paths() {
    assert_eq!(only(&fade()).key_path, "opacity");
}

#[test]
fn constant_turn_is_kept() {
    // CSS replaces the whole transform, so a constant that is not neutral still counts.
    let turned = |x| Pose {
        translate: [x, 0.0],
        rotate_deg: 180.0,
        ..Pose::IDENTITY
    };
    let mut track = fade();
    track.property = Property::Transform;
    let specs = to_specs(
        &track,
        &[(0.0, turned(0.0)), (0.5, turned(4.0))],
        &Pose::IDENTITY,
        1,
    );
    let paths: Vec<_> = specs.iter().map(|spec| spec.key_path).collect();
    assert_eq!(paths, ["transform.translation.x", "transform.rotation.z"]);
    assert!((specs[1].values[0] - std::f64::consts::PI).abs() < 1e-9);
}

#[test]
fn alternate_counts_both_directions() {
    let mut track = fade();
    track.alternate = true;
    track.iterations = Some(3.0);
    let spec = to_specs(
        &track,
        &[(0.0, Pose::IDENTITY), (0.5, track.keys[1].pose)],
        &Pose::IDENTITY,
        1,
    )
    .remove(0);
    assert_eq!((spec.autoreverses, spec.repeat), (true, 1.5));
}

#[test]
fn own_transform_is_replaced_while_playing() {
    let mut track = fade();
    track.property = Property::Transform;
    let up = Pose {
        translate: [0.0, 4.0],
        ..Pose::IDENTITY
    };
    let tilted = Pose {
        rotate_deg: 30.0,
        ..Pose::IDENTITY
    };
    let specs = to_specs(&track, &[(0.0, up)], &tilted, 1);
    let rotation = specs.iter().find(|s| s.key_path == "transform.rotation.z");
    assert_eq!(rotation.expect("a rotation back to zero").values, [0.0]);
}

#[test]
fn several_transform_tracks_cover_every_path() {
    let mut track = fade();
    track.property = Property::Transform;
    assert_eq!(
        to_specs(&track, &[(0.0, Pose::IDENTITY)], &Pose::IDENTITY, 2).len(),
        5
    );
}

#[test]
fn smooth_motion_keeps_its_curves_and_its_jumps() {
    let at = |at, x, easing| Key {
        at,
        pose: Pose {
            translate: [x, 0.0],
            ..Pose::IDENTITY
        },
        easing,
    };
    let bend = [0.4, 0.0, 0.6, 1.0];
    let track = Track {
        property: Property::Transform,
        keys: vec![
            at(0.0, 0.0, Easing::CubicBezier(bend)),
            at(0.5, 4.0, Easing::StepEnd),
            at(0.75, 9.0, Easing::Linear),
        ],
        ..fade()
    };
    let specs = to_smooth_specs(&track, &Pose::IDENTITY, 1);
    let [spec] = &specs[..] else {
        panic!("{specs:?}")
    };
    let straight = [0.0, 0.0, 1.0, 1.0];
    // 4 is held until 0.75, then it is 9 at once; the last pose stays to the end.
    assert_eq!(spec.values, [0.0, 4.0, 4.0, 9.0, 9.0]);
    assert_eq!(spec.key_times, [0.0, 0.5, 0.75, 0.75, 1.0]);
    assert_eq!(spec.curves, [bend, straight, straight, straight]);
    assert!(only(&fade()).curves.is_empty(), "the others are held");
}
