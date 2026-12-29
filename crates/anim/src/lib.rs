//! Animation clip format and sampling. Pure: no platform code.

mod eyes;
mod ticks;

pub use eyes::{body_offset, eye_offset, shadow};
pub use ticks::{
    TICKS_PER_SECOND, fade, on_ticks, on_ticks_of, redraws_per_second, rest_after, rest_after_of,
};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// Smallest movement worth a redraw, in physical pixels.
pub const VISIBLE_PIXELS: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub version: u32,
    /// x, y, width, height in SVG units.
    pub view_box: [f64; 4],
    pub duration_ms: f64,
    pub root: Layer,
    /// By the ID of an element: the empty layers, outermost first, that move as it does.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub anchors: BTreeMap<String, Vec<Layer>>,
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
    /// In the drawing's folder. A whole path is of something added to the drawing.
    pub file: String,
    /// x, y, width, height in viewBox units.
    pub rect: [f64; 4],
}

impl ImageRef {
    /// Whether it was put on the drawing, such as a hat: it keeps its own colours.
    pub fn is_added(&self) -> bool {
        Path::new(&self.file).is_absolute()
    }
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
    /// Shows the first pose already during the delay.
    #[serde(default)]
    pub fill_backwards: bool,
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
    /// How far the motion is when this share of its time went by.
    pub fn apply(self, t: f64) -> f64 {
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
    if track.keys.is_empty() {
        return *base;
    }
    let mut t = t_ms - track.delay_ms;
    if t < 0.0 && track.fill_backwards {
        t = 0.0;
    }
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

    let pose = pose_at(&track.keys, progress);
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

/// Pose within one iteration. `keys` must not be empty.
fn pose_at(keys: &[Key], progress: f64) -> Pose {
    let next = keys.partition_point(|key| key.at <= progress);
    if next == 0 {
        return keys[0].pose;
    }
    let a = &keys[next - 1];
    let Some(b) = keys.get(next) else {
        return a.pose;
    };
    let local = a.easing.apply((progress - a.at) / (b.at - a.at));
    mix(&a.pose, &b.pose, local)
}

/// Poses of one iteration at most, not counting jumps. A loop of more than five minutes gets
/// them further apart.
pub const MAX_STEPS: f64 = 7_200.0;

/// One iteration as held poses: when each starts, from 0 to 1, and the pose.
///
/// Poses change at most once a tick, apart from jumps, and only once something within `reach` units of
/// the pivot has moved by `tolerance` units. Redrawing the screen is what animation costs, so
/// slow motion ends up far below the clock. Use [`on_ticks`] first.
pub fn steps(track: &Track, reach: f64, tolerance: f64) -> Vec<(f64, Pose)> {
    steps_of(track, TICKS_PER_SECOND, reach, tolerance)
}

/// The same for a clip from [`on_ticks_of`], with the ticks it was given.
pub fn steps_of(track: &Track, loops: f64, reach: f64, tolerance: f64) -> Vec<(f64, Pose)> {
    let (Some(first), Some(last)) = (track.keys.first(), track.keys.last()) else {
        return Vec::new();
    };
    let frames = (track.duration_ms / 1000.0 * ticks::rate(track, loops))
        .round()
        .clamp(1.0, MAX_STEPS);
    let mut times: Vec<f64> = (0..frames as usize).map(|n| n as f64 / frames).collect();
    let jumps = track
        .keys
        .windows(2)
        .filter(|pair| pair[0].easing == Easing::StepEnd);
    times.extend(jumps.map(|pair| pair[1].at).filter(|at| *at < 1.0));
    times.sort_by(f64::total_cmp);

    let mut steps = vec![(0.0, first.pose)];
    for at in times {
        let pose = pose_at(&track.keys, at);
        if moved(&steps[steps.len() - 1].1, &pose, reach, tolerance) {
            steps.push((at, pose));
        }
    }
    if track.iterations.is_some() && steps[steps.len() - 1].1 != last.pose {
        // The final pose may stay on screen, so it gets the last frame.
        let at = 1.0 - 1.0 / frames.max(2.0);
        if steps.len() > 1 && steps[steps.len() - 1].0 >= at - 1e-9 {
            steps.pop();
        }
        steps.push((at, last.pose));
    }
    steps
}

/// How far the layer's content gets from its pivot, in the layer's own units.
pub fn reach(layer: &Layer) -> f64 {
    let far = |[x, y]: [f64; 2]| (x - layer.origin[0]).hypot(y - layer.origin[1]);
    corners(layer).into_iter().map(far).fold(0.0, f64::max)
}

/// The largest scale the layer ever has, at rest or animated.
pub fn largest_scale(layer: &Layer) -> f64 {
    let [x, y] = widest(layer);
    x.max(y)
}

fn widest(layer: &Layer) -> [f64; 2] {
    let keys = layer.tracks.iter().flat_map(|track| &track.keys);
    let poses = keys.map(|key| key.pose).chain([layer.base]);
    poses.fold([0.0; 2], |[x, y]: [f64; 2], pose| {
        [x.max(pose.scale[0].abs()), y.max(pose.scale[1].abs())]
    })
}

/// Image corners of the layer and its children, with the children at their largest.
fn corners(layer: &Layer) -> Vec<[f64; 2]> {
    let mut found = Vec::new();
    if let Some(image) = &layer.image {
        let [x, y, w, h] = image.rect;
        found.extend([[x, y], [x + w, y], [x, y + h], [x + w, y + h]]);
    }
    for child in &layer.children {
        let (sin, cos) = child.base.rotate_deg.to_radians().sin_cos();
        let scale = widest(child);
        found.extend(corners(child).into_iter().map(|[x, y]| {
            let (x, y) = (
                (x - child.origin[0]) * scale[0],
                (y - child.origin[1]) * scale[1],
            );
            [
                child.origin[0] + child.base.translate[0] + x * cos - y * sin,
                child.origin[1] + child.base.translate[1] + x * sin + y * cos,
            ]
        }));
    }
    found
}

/// Whether two poses look different enough to be worth a redraw.
fn moved(a: &Pose, b: &Pose, reach: f64, tolerance: f64) -> bool {
    const OPACITY_TOLERANCE: f64 = 1.0 / 32.0;
    let shift = (a.translate[0] - b.translate[0]).hypot(a.translate[1] - b.translate[1]);
    let grow = (0..2)
        .map(|axis| (a.scale[axis] - b.scale[axis]).abs())
        .fold(0.0, f64::max);
    let turn = (a.rotate_deg - b.rotate_deg).to_radians().abs();
    let largest = a.scale.iter().fold(0.0, |size: f64, s| size.max(s.abs()));
    shift + (grow + turn * largest) * reach >= tolerance
        || (a.opacity - b.opacity).abs() >= OPACITY_TOLERANCE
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
