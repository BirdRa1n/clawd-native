//! Clip tracks in the shape Core Animation expects. No AppKit calls here.

use anim::{Easing, Pose, Property, Track};

/// One `CAKeyframeAnimation`: of held values, or of moving ones when it has `curves`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeSpec {
    pub key_path: &'static str,
    /// When each value starts, from 0 to 1, plus the closing 1.
    pub key_times: Vec<f64>,
    pub values: Vec<f64>,
    /// How each value turns into the next, as the control points of a Bézier. Empty when each is
    /// held until the next.
    pub curves: Vec<[f64; 4]>,
    pub duration_s: f64,
    pub repeat: f32,
    pub autoreverses: bool,
}

type Path = (&'static str, fn(&Pose) -> f64, f64);

/// Key path, how to read it from a pose, and its neutral value.
const TRANSFORM: [Path; 5] = [
    ("transform.translation.x", |pose| pose.translate[0], 0.0),
    ("transform.translation.y", |pose| pose.translate[1], 0.0),
    (
        "transform.rotation.z",
        |pose| pose.rotate_deg.to_radians(),
        0.0,
    ),
    ("transform.scale.x", |pose| pose.scale[0], 1.0),
    ("transform.scale.y", |pose| pose.scale[1], 1.0),
];
const OPACITY: [Path; 1] = [("opacity", |pose| pose.opacity, 1.0)];

/// `steps` is one iteration of `track`, from `anim::steps`. `base` is the layer at rest, and
/// `sharing` counts its tracks for the same property.
///
/// As in CSS, a track replaces the whole transform. So a path that stays neutral is only left
/// out when nothing else could show through it.
pub fn to_specs(
    track: &Track,
    steps: &[(f64, Pose)],
    base: &Pose,
    sharing: usize,
) -> Vec<KeyframeSpec> {
    let times = steps.iter().map(|(at, _)| *at).chain([1.0]).collect();
    specs(track, steps, times, &[], base, sharing)
}

/// The same with nothing held but what the drawing holds: it moves at every refresh of the
/// display, which costs the window server a redraw each time.
pub fn to_smooth_specs(track: &Track, base: &Pose, sharing: usize) -> Vec<KeyframeSpec> {
    const LINEAR: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
    let (Some(first), Some(last)) = (track.keys.first(), track.keys.last()) else {
        return Vec::new();
    };
    let mut poses = vec![(0.0, first.pose)];
    let mut curves = Vec::new();
    if first.at > 0.0 {
        poses.push((first.at, first.pose));
        curves.push(LINEAR);
    }
    for pair in track.keys.windows(2) {
        let [from, to] = pair else { continue };
        match from.easing {
            Easing::CubicBezier(curve) => curves.push(curve),
            Easing::Linear => curves.push(LINEAR),
            Easing::StepEnd => {
                // Held, then changed at once: two values at the same moment.
                poses.push((to.at, from.pose));
                curves.extend([LINEAR; 2]);
            }
        }
        poses.push((to.at, to.pose));
    }
    if last.at < 1.0 {
        poses.push((1.0, last.pose));
        curves.push(LINEAR);
    }
    let times = poses.iter().map(|(at, _)| *at).collect();
    specs(track, &poses, times, &curves, base, sharing)
}

fn specs(
    track: &Track,
    steps: &[(f64, Pose)],
    key_times: Vec<f64>,
    curves: &[[f64; 4]],
    base: &Pose,
    sharing: usize,
) -> Vec<KeyframeSpec> {
    let paths: &[Path] = match track.property {
        Property::Transform => &TRANSFORM,
        Property::Opacity => &OPACITY,
    };
    let cycles = track.iterations.map_or(f32::INFINITY, |count| count as f32);
    paths
        .iter()
        .filter(|(_, read, neutral)| {
            let mut poses = steps.iter().map(|(_, pose)| pose).chain([base]);
            sharing > 1 || poses.any(|pose| read(pose) != *neutral)
        })
        .map(|(key_path, read, _)| KeyframeSpec {
            key_path,
            key_times: key_times.clone(),
            values: steps.iter().map(|(_, pose)| read(pose)).collect(),
            curves: curves.to_vec(),
            duration_s: track.duration_ms / 1000.0,
            // With autoreverse, Core Animation counts there and back as one.
            repeat: if track.alternate {
                cycles / 2.0
            } else {
                cycles
            },
            autoreverses: track.alternate,
        })
        .collect()
}
