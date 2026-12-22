//! How the screens move: things that slide in, grow and hop. Core Animation runs all of it, at
//! every refresh of the display, so this process is not needed for a frame. Nothing moves with
//! Reduce Motion or when the owner turned it off, nor before its window is on screen.

use super::panel::reduce_motion;
use super::player::curve;
use crate::{Pace, motion};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSView;
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSArray, NSNumber, NSString, NSValue};
use objc2_quartz_core::{
    CAAnimation, CABasicAnimation, CACurrentMediaTime, CAFrameRateRange, CAKeyframeAnimation,
    CALayer, CAMediaTiming, CASpringAnimation, CATransform3D, NSValueCATransform3DAdditions,
    kCAFillModeBackwards,
};

/// Fast at first, then a long, soft stop.
const SETTLE: [f64; 4] = [0.16, 1.0, 0.3, 1.0];

/// The layer of a view on screen; `None` when nothing may move.
pub(super) fn layer_of(view: &NSView) -> Option<Retained<CALayer>> {
    let shown = view.window().is_some_and(|window| window.isVisible());
    if !shown || reduce_motion() || !motion().entrances {
        return None;
    }
    if view.layer().is_none() {
        view.setWantsLayer(true);
    }
    let layer = view.layer()?;
    // SAFETY: only read, on the main thread.
    let flipped = unsafe { view.superview() }.is_some_and(|around| around.isFlipped());
    if flipped != (down(&layer) > 0.0)
        && let Some(window) = view.window()
    {
        // AppKit turns its layers over only as it first draws them.
        window.displayIfNeeded();
    }
    Some(layer)
}

/// 1 when y grows downwards around the layer, or else -1.
fn down(layer: &CALayer) -> f64 {
    let around = layer.superlayer();
    if around.is_some_and(|around| around.contentsAreFlipped()) {
        1.0
    } else {
        -1.0
    }
}

/// As often as the owner wants the screens to move.
fn pace(animation: &CAAnimation) {
    if let Pace::PerSecond(times) = motion().screens {
        let times = times as f32;
        animation.setPreferredFrameRateRange(CAFrameRateRange::new(8.0, times, times));
    }
}

fn start(layer: &CALayer, animation: &CAAnimation, key: &str, delay: f64) {
    pace(animation);
    animation.setBeginTime(CACurrentMediaTime() + delay);
    // As it begins, until then. SAFETY: a constant exported by QuartzCore.
    animation.setFillMode(unsafe { kCAFillModeBackwards });
    animation.setRemovedOnCompletion(true);
    layer.addAnimation_forKey(animation, Some(&NSString::from_str(key)));
}

fn number(path: &str, from: f64, to: f64, seconds: f64) -> Retained<CABasicAnimation> {
    let animation = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str(path)));
    // SAFETY: every path used here takes numbers.
    unsafe {
        animation.setFromValue(Some(&NSNumber::new_f64(from)));
        animation.setToValue(Some(&NSNumber::new_f64(to)));
    }
    animation.setDuration(seconds);
    animation.setTimingFunction(Some(&curve(SETTLE)));
    animation
}

/// Comes to its place from this far right and down, on top of whatever else it does.
pub(super) fn slide(layer: &CALayer, [x, y]: [f64; 2], delay: f64, seconds: f64) {
    for (path, from) in [("position.x", x), ("position.y", y * down(layer))] {
        if from != 0.0 {
            let animation = number(path, from, 0.0, seconds);
            animation.setAdditive(true);
            start(layer, &animation, path, delay);
        }
    }
}

pub(super) fn appear(layer: &CALayer, delay: f64, seconds: f64) {
    let animation = number("opacity", 0.0, f64::from(layer.opacity()), seconds);
    start(layer, &animation, "appear", delay);
}

/// Slides up a little as it appears.
pub(super) fn rise(view: &NSView, far: f64, delay: f64) {
    if let Some(layer) = layer_of(view) {
        slide(&layer, [0.0, far], delay, 0.6);
        appear(&layer, delay, 0.35);
    }
}

/// `change` with this place of the layer still: 0 to 1 from its left and from its top.
fn about(layer: &CALayer, [x, y]: [f64; 2], change: CATransform3D) -> CATransform3D {
    let (frame, at) = (layer.frame(), layer.position());
    let y = if down(layer) > 0.0 { y } else { 1.0 - y };
    let pivot = CGPoint::new(
        frame.origin.x + frame.size.width * x - at.x,
        frame.origin.y + frame.size.height * y - at.y,
    );
    CATransform3D::new_translation(-pivot.x, -pivot.y, 0.0)
        .concat(change)
        .concat(CATransform3D::new_translation(pivot.x, pivot.y, 0.0))
}

/// Grows from `from` of its size to all of it, past it and back, around `pivot`.
pub(super) fn grow(layer: &CALayer, pivot: [f64; 2], from: f64, delay: f64) {
    let path = NSString::from_str("transform");
    let animation = CASpringAnimation::animationWithKeyPath(Some(&path));
    animation.setMass(1.0);
    animation.setStiffness(260.0);
    animation.setDamping(17.0);
    let small = about(layer, pivot, CATransform3D::new_scale(from, from, 1.0));
    // SAFETY: plain structs copied into values, of the kind `transform` takes.
    unsafe {
        animation.setFromValue(Some(&NSValue::valueWithCATransform3D(small)));
        let whole = CATransform3D::new_scale(1.0, 1.0, 1.0);
        animation.setToValue(Some(&NSValue::valueWithCATransform3D(whole)));
    }
    animation.setDuration(animation.settlingDuration());
    start(layer, &animation, "grow", delay);
}

/// Falls from `height` onto `feet` and gives a little. From the ground, it jumps first.
pub(super) fn land(layer: &CALayer, feet: [f64; 2], height: f64, jumps: bool, delay: f64) {
    const RISING: [f64; 4] = [0.2, 0.8, 0.4, 1.0];
    const FALLING: [f64; 4] = [0.6, 0.0, 0.8, 0.4];
    const GIVING: [f64; 4] = [0.3, 0.0, 0.3, 1.0];
    // When, how high, how wide and how tall, and how it goes on.
    let fall = if jumps { 0.5 } else { 0.42 };
    let mut poses = vec![
        (fall, 0.0, 1.0, 1.0, GIVING),
        (fall + 0.12, 0.0, 1.16, 0.8, GIVING),
        (fall + 0.28, 0.05, 0.95, 1.07, GIVING),
        (fall + 0.42, 0.0, 1.03, 0.97, GIVING),
        (1.0, 0.0, 1.0, 1.0, GIVING),
    ];
    if jumps {
        poses.insert(0, (0.24, 1.0, 0.97, 1.04, FALLING));
        poses.insert(0, (0.0, 0.0, 1.0, 1.0, RISING));
    } else {
        poses.insert(0, (0.0, 1.0, 0.96, 1.05, FALLING));
    }
    let up = -down(layer) * height;
    let values: Vec<_> = (poses.iter())
        .map(|&(_, high, wide, tall, _)| {
            let squashed = about(layer, feet, CATransform3D::new_scale(wide, tall, 1.0));
            let moved = squashed.concat(CATransform3D::new_translation(0.0, up * high, 0.0));
            // SAFETY: a plain struct, copied into the value.
            unsafe { NSValue::valueWithCATransform3D(moved) }
        })
        .collect();
    let times: Vec<_> = poses.iter().map(|it| NSNumber::new_f64(it.0)).collect();
    let curves: Vec<_> = (poses[1..].iter().zip(&poses))
        .map(|(_, from)| curve(from.4))
        .collect();
    let path = NSString::from_str("transform");
    let animation = CAKeyframeAnimation::animationWithKeyPath(Some(&path));
    let values = NSArray::from_retained_slice(&values);
    // SAFETY: `transform` takes transform values.
    unsafe { animation.setValues(Some(values.cast_unchecked::<AnyObject>())) };
    animation.setKeyTimes(Some(&NSArray::from_retained_slice(&times)));
    animation.setTimingFunctions(Some(&NSArray::from_retained_slice(&curves)));
    animation.setDuration(if jumps { 0.62 } else { 0.95 });
    start(layer, &animation, "land", delay);
}

/// There and back, on and on.
pub(super) fn sway(layer: &CALayer, path: &str, [from, to]: [f64; 2], seconds: f64) {
    let animation = number(path, from, to, seconds);
    animation.setTimingFunction(Some(&curve([0.45, 0.0, 0.55, 1.0])));
    animation.setAutoreverses(true);
    animation.setRepeatCount(f32::INFINITY);
    pace(&animation);
    layer.addAnimation_forKey(&animation, Some(&NSString::from_str("sway")));
}
