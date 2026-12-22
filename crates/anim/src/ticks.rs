//! One clock for every part of a drawing.
//!
//! The screen is redrawn whenever any part changes, so parts that change at the same moment
//! cost one redraw instead of one each.

use crate::{
    Clip, Easing, Key, Layer, MAX_STEPS, Pose, Property, Track, largest_scale, pose_at, reach,
    steps,
};
use std::collections::BTreeSet;

/// For what plays on and on, as the original's themes ask for.
pub const TICKS_PER_SECOND: f64 = 24.0;
/// For a motion that plays once: it is over before its cost matters.
const FRAMES_PER_SECOND: f64 = 60.0;

/// How often a track may change. Always the clock of the loops for jumps alone, which have
/// nothing in between to show.
pub(crate) fn rate(track: &Track, loops: f64) -> f64 {
    let glides = (track.keys.windows(2)).any(|pair| pair[0].easing != Easing::StepEnd);
    if track.iterations.is_some() && glides {
        FRAMES_PER_SECOND
    } else {
        loops
    }
}

/// The clip with every delay, duration and jump on a whole tick.
pub fn on_ticks(clip: &Clip) -> Clip {
    on_ticks_of(clip, TICKS_PER_SECOND)
}

/// The same with this many ticks a second for what plays on and on.
pub fn on_ticks_of(clip: &Clip, loops: f64) -> Clip {
    Clip {
        duration_ms: (clip.duration_ms / 1000.0 * loops).ceil() * 1000.0 / loops,
        root: layer_on_ticks(&clip.root, loops),
        ..clip.clone()
    }
}

/// When a drawing that plays on and on may stand still, in milliseconds after its start: after a
/// while, and at the start of a loop, where no eye is half closed. `None` if it never moves.
pub fn rest_after(clip: &Clip) -> Option<f64> {
    rest_after_of(clip, TICKS_PER_SECOND)
}

/// The same for a drawing with this many ticks a second.
pub fn rest_after_of(clip: &Clip, loops: f64) -> Option<f64> {
    const SOON_MS: f64 = 5_000.0;
    let length = on_ticks_of(clip, loops).duration_ms;
    (length > 0.0).then(|| (SOON_MS / length).ceil() * length)
}

/// A drawing that appears, or goes away, within this time. `None` if that is at once.
pub fn fade(duration_ms: f64, appears: bool) -> Option<Track> {
    const EASE_IN: Easing = Easing::CubicBezier([0.42, 0.0, 1.0, 1.0]);
    const EASE_OUT: Easing = Easing::CubicBezier([0.0, 0.0, 0.58, 1.0]);
    let key = |at, opacity| Key {
        at,
        pose: Pose {
            opacity,
            ..Pose::IDENTITY
        },
        easing: if appears { EASE_IN } else { EASE_OUT },
    };
    let (from, to) = if appears { (0.0, 1.0) } else { (1.0, 0.0) };
    let track = Track {
        property: Property::Opacity,
        delay_ms: 0.0,
        duration_ms,
        iterations: Some(1.0),
        alternate: false,
        fill_forwards: true,
        fill_backwards: false,
        keys: vec![key(0.0, from), key(1.0, to)],
    };
    (duration_ms > 0.0).then(|| track_on_ticks(&track, TICKS_PER_SECOND))
}

fn layer_on_ticks(layer: &Layer, loops: f64) -> Layer {
    Layer {
        tracks: (layer.tracks.iter())
            .map(|track| track_on_ticks(track, loops))
            .collect(),
        children: (layer.children.iter())
            .map(|child| layer_on_ticks(child, loops))
            .collect(),
        ..layer.clone()
    }
}

fn track_on_ticks(track: &Track, loops: f64) -> Track {
    if track.duration_ms <= 0.0 {
        return track.clone();
    }
    let rate = rate(track, loops);
    let ticks = |ms: f64| (ms / 1000.0 * rate).round();
    // With a single tick, a loop would stand still.
    let least = if track.keys.len() > 1 { 2.0 } else { 1.0 };
    let length = ticks(track.duration_ms).max(least);
    Track {
        delay_ms: ticks(track.delay_ms) * 1000.0 / rate,
        duration_ms: length * 1000.0 / rate,
        keys: jumps_on_ticks(&track.keys, length),
        ..track.clone()
    }
}

/// Moves each jump to the closest tick. A pose that is held for less than a tick gets one, unless
/// there are too many: then each tick shows the pose of its moment.
fn jumps_on_ticks(keys: &[Key], length: f64) -> Vec<Key> {
    let mut moved: Vec<Key> = Vec::with_capacity(keys.len());
    let poses = keys
        .windows(2)
        .filter(|pair| pair[0].easing == Easing::StepEnd);
    if poses.count() as f64 > length && length <= MAX_STEPS {
        return one_per_tick(keys, length);
    }
    for key in keys {
        let mut at = key.at;
        if let Some(before) = moved.last() {
            at = at.max(before.at);
            if before.easing == Easing::StepEnd && key.at < 1.0 {
                let held_from = (before.at * length).round();
                at = (key.at * length).round().max(held_from + 1.0) / length;
            }
        }
        moved.push(Key {
            at: at.min(1.0),
            ..*key
        });
    }
    moved
}

fn one_per_tick(keys: &[Key], length: f64) -> Vec<Key> {
    let held = (0..length as usize).map(|tick| {
        let at = tick as f64 / length;
        Key {
            at,
            pose: pose_at(keys, at),
            easing: Easing::StepEnd,
        }
    });
    let last = keys.last().map(|last| Key { at: 1.0, ..*last });
    held.chain(last).collect()
}

/// How many times a second something changes, on average over 20 seconds.
/// `pixels_per_unit` is in physical pixels.
pub fn redraws_per_second(clip: &Clip, pixels_per_unit: f64) -> f64 {
    let mut frames = BTreeSet::new();
    collect(&clip.root, pixels_per_unit, &mut frames);
    frames.len() as f64 / SECONDS
}

const SECONDS: f64 = 20.0;
/// Moments told apart in a second. Both clocks fall on them exactly.
const MOMENTS: f64 = 120.0;

fn collect(layer: &Layer, pixels_per_unit: f64, frames: &mut BTreeSet<u64>) {
    let reach = reach(layer);
    for track in &layer.tracks {
        let steps = steps(track, reach, crate::VISIBLE_PIXELS / pixels_per_unit);
        if steps.len() < 2 || track.duration_ms <= 0.0 {
            continue;
        }
        let count = track.iterations.unwrap_or(f64::INFINITY);
        let mut cycle = 0.0;
        while cycle < count {
            let start = track.delay_ms + cycle * track.duration_ms;
            if start >= SECONDS * 1000.0 {
                break;
            }
            let back = track.alternate && cycle % 2.0 == 1.0;
            for (at, _) in &steps {
                let at = if back { 1.0 - at } else { *at };
                let frame = ((start + at * track.duration_ms) / 1000.0 * MOMENTS).round();
                if (0.0..SECONDS * MOMENTS).contains(&frame) {
                    frames.insert(frame as u64);
                }
            }
            cycle += 1.0;
        }
    }
    let inside = pixels_per_unit * largest_scale(layer);
    for child in &layer.children {
        collect(child, inside, frames);
    }
}
