//! Animation clip format and sampling. Pure: no platform code.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub version: u32,
    /// x, y, width, height in SVG units.
    pub view_box: [f64; 4],
    pub duration_ms: f64,
    pub root: Layer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: Option<String>,
    pub image: Option<ImageRef>,
    /// Pivot for rotation and scale, in the parent's viewBox units.
    pub origin: [f64; 2],
    pub base: Pose,
    pub tracks: Vec<Track>,
    /// Drawn above `image`, in order.
    pub children: Vec<Layer>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageRef {
    pub file: String,
    /// x, y, width, height in viewBox units.
    pub rect: [f64; 4],
}

/// Applied as translate, then rotate, then scale, around the layer origin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub translate: [f64; 2],
    pub scale: [f64; 2],
    pub rotate_deg: f64,
    pub opacity: f64,
}

impl Pose {
    pub const IDENTITY: Pose = Pose {
        translate: [0.0, 0.0],
        scale: [1.0, 1.0],
        rotate_deg: 0.0,
        opacity: 1.0,
    };
}

/// Which part of the pose a track drives. CSS animates these independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Property {
    Transform,
    Opacity,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub property: Property,
    pub delay_ms: f64,
    pub duration_ms: f64,
    /// `None` repeats forever.
    pub iterations: Option<f64>,
    pub alternate: bool,
    pub fill_forwards: bool,
    pub keys: Vec<Key>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// Position in the iteration, from 0 to 1.
    pub at: f64,
    pub pose: Pose,
    /// Easing from this key to the next one.
    pub easing: Easing,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Easing {
    Linear,
    CubicBezier([f64; 4]),
    StepEnd,
}

impl Easing {
    fn apply(self, t: f64) -> f64 {
        match self {
            Easing::Linear => t,
            Easing::StepEnd => {
                if t < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
            Easing::CubicBezier([x1, y1, x2, y2]) => {
                let bezier = |a: f64, b: f64, s: f64| {
                    let r = 1.0 - s;
                    3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
                };
                // x(s) is monotonic because CSS limits x1 and x2 to 0..=1.
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..40 {
                    let mid = (lo + hi) / 2.0;
                    if bezier(x1, x2, mid) < t {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                bezier(y1, y2, (lo + hi) / 2.0)
            }
        }
    }
}

/// Pose at `t_ms` after the clip started. Parts the track does not drive come from `base`.
pub fn sample(track: &Track, base: &Pose, t_ms: f64) -> Pose {
    let (Some(first), Some(last)) = (track.keys.first(), track.keys.last()) else {
        return *base;
    };
    let t = t_ms - track.delay_ms;
    if t < 0.0 || track.duration_ms <= 0.0 {
        return *base;
    }
    let mut cycles = t / track.duration_ms;
    let mut finished = false;
    if let Some(count) = track.iterations
        && cycles >= count
    {
        if !track.fill_forwards {
            return *base;
        }
        cycles = count;
        finished = true;
    }
    let mut index = cycles.floor();
    let mut progress = cycles - index;
    if finished && progress == 0.0 && index > 0.0 {
        // The end of the last iteration, not the start of one that never runs.
        index -= 1.0;
        progress = 1.0;
    }
    if track.alternate && index % 2.0 == 1.0 {
        progress = 1.0 - progress;
    }

    let pose = if progress <= first.at {
        first.pose
    } else if progress >= last.at {
        last.pose
    } else {
        let next = track.keys.partition_point(|key| key.at <= progress);
        let (a, b) = (&track.keys[next - 1], &track.keys[next]);
        let local = a.easing.apply((progress - a.at) / (b.at - a.at));
        mix(&a.pose, &b.pose, local)
    };
    match track.property {
        Property::Transform => Pose {
            opacity: base.opacity,
            ..pose
        },
        Property::Opacity => Pose {
            opacity: pose.opacity,
            ..*base
        },
    }
}

fn mix(a: &Pose, b: &Pose, t: f64) -> Pose {
    let lerp = |a: f64, b: f64| a + (b - a) * t;
    Pose {
        translate: [
            lerp(a.translate[0], b.translate[0]),
            lerp(a.translate[1], b.translate[1]),
        ],
        scale: [lerp(a.scale[0], b.scale[0]), lerp(a.scale[1], b.scale[1])],
        rotate_deg: lerp(a.rotate_deg, b.rotate_deg),
        opacity: lerp(a.opacity, b.opacity),
    }
}
