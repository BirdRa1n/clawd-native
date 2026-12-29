//! Builds the layer tree for a clip and plays it.
//!
//! The window server runs the animations, so this process stays idle while the pet moves.
//! Smooth ones make it recompose the screen on every refresh, whatever frame rate we ask for,
//! so tracks are played as discrete steps that each change something visible, all on one clock.
//! On a screen that is open for a moment, such as the guide, they play smoothly instead.

use super::keyframes::{KeyframeSpec, to_smooth_specs, to_specs};
use crate::ColorMatrix;
pub use crate::Fade;
use crate::Rect;
use crate::{Pace, motion};
use anim::{
    Clip, Layer, Pose, TICKS_PER_SECOND, Track, VISIBLE_PIXELS, fade, largest_scale, on_ticks_of,
    reach, sample, steps, steps_of,
};
use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSBitmapFormat, NSBitmapImageRep};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSArray, NSData, NSNumber, NSString, NSValue};
use objc2_quartz_core::{
    CABasicAnimation, CACurrentMediaTime, CAKeyframeAnimation, CALayer, CAMediaTiming,
    CAMediaTimingFunction, CATransaction, CATransform3D, NSValueCATransform3DAdditions,
    kCAAnimationDiscrete, kCAFillModeBackwards, kCAFillModeBoth, kCAFillModeForwards,
    kCAMediaTimingFunctionEaseOut,
};
use std::collections::HashMap;
use std::io;
use std::path::Path;

struct Moving {
    layer: Retained<CALayer>,
    base: Pose,
    tracks: Vec<Track>,
    reach: f64,
    /// Scale of everything around the layer.
    scale: f64,
}

/// A layer around another, and where that one turns.
type Wrapped = (Retained<CALayer>, [f64; 2]);

#[derive(Default)]
struct Tree {
    moving: Vec<Moving>,
    /// Wrappers of the layers with an ID, free for `set_offset`, and where the layers turn.
    /// What is worn repeats those of the layers it follows.
    named: HashMap<String, Vec<Wrapped>>,
}

enum Clock {
    /// Media time, in seconds, when the clip was at zero.
    Running {
        start: f64,
    },
    Stopped {
        at_ms: f64,
    },
}

pub struct Player {
    /// Fills the window and turns the y axis down, as in SVG.
    flipped: Retained<CALayer>,
    /// The canvas. Nothing is drawn outside it, as in a browser.
    canvas: Retained<CALayer>,
    /// Where the canvas goes in the window, in points from the top left corner.
    area: Rect,
    /// Maps viewBox units to points. Everything below it is in SVG coordinates.
    stage: Retained<CALayer>,
    view_box: [f64; 4],
    pixels_per_unit: f64,
    tree: Tree,
    clock: Clock,
    /// The drawing before, while it fades out.
    leaving: Weak<CALayer>,
    /// Turned around the middle of the window, with the layers turned back in their own width.
    mirror: Option<Vec<(String, f64)>>,
    /// Applied to each picture as it is loaded.
    tint: Vec<ColorMatrix>,
    /// On a screen and not on the desktop, which have a pace each.
    on_screen: bool,
    /// The clip moves at every refresh of the display.
    smooth: bool,
    /// The clock of its loops when it does not, in ticks a second.
    ticks: f64,
}

impl Player {
    pub fn new(host: &CALayer) -> Self {
        // Not on `host` itself: AppKit resets the flag there to match the view.
        let flipped = CALayer::new();
        flipped.setGeometryFlipped(true);
        host.addSublayer(&flipped);
        let canvas = canvas_layer();
        flipped.addSublayer(&canvas);
        let stage = CALayer::new();
        canvas.addSublayer(&stage);
        Self {
            flipped,
            canvas,
            area: Rect {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
            },
            stage,
            view_box: [0.0, 0.0, 1.0, 1.0],
            pixels_per_unit: 1.0,
            tree: Tree::default(),
            clock: Clock::Stopped { at_ms: 0.0 },
            leaving: Weak::default(),
            mirror: None,
            tint: Vec::new(),
            on_screen: false,
            smooth: false,
            ticks: TICKS_PER_SECOND,
        }
    }

    /// Follows the pace of the screens from the next clip on.
    pub fn set_on_screen(&mut self) {
        self.on_screen = true;
    }

    /// Colours the pictures of the clips loaded from now on.
    pub fn set_tint(&mut self, steps: &[ColorMatrix]) {
        self.tint = steps.to_vec();
    }

    /// Replaces the clip and starts it from zero, keeping the paused state. `area` is where its
    /// canvas goes, and `fade_ms` how long it takes to appear. An error changes nothing.
    pub fn load(
        &mut self,
        clip: &Clip,
        dir: &Path,
        area: Rect,
        size: CGSize,
        scale: f64,
        fade_ms: Fade,
    ) -> io::Result<()> {
        let mut tree = Tree::default();
        let moves = motion();
        let pace = if self.on_screen {
            moves.screens
        } else {
            moves.pet
        };
        let fade_ms = if moves.fades {
            fade_ms
        } else {
            Fade::default()
        };
        let source = if pace == Pace::Display {
            clip.root.clone()
        } else {
            on_ticks_of(clip, pace.ticks()).root
        };
        let root = build(&source, dir, 1.0, &self.tint, &mut tree)?;
        let stage = CALayer::new();
        stage.addSublayer(&root);
        let running = matches!(self.clock, Clock::Running { .. });
        without_implicit_animation(|| {
            if let Some(leaving) = self.leaving.load() {
                leaving.removeFromSuperlayer();
            }
            // The old drawing may belong somewhere else.
            let canvas = canvas_layer();
            canvas.addSublayer(&stage);
            self.flipped.addSublayer(&canvas);
            let old = std::mem::replace(&mut self.canvas, canvas);
            let fade_out = fade(fade_ms.before, false).filter(|_| running);
            if let Some(track) = fade_out {
                play_once(&old, &track, Some(old.clone()));
                self.leaving = Weak::from_retained(&old);
            } else {
                old.removeFromSuperlayer();
            }
            if let Some(track) = fade(fade_ms.after, true).filter(|_| running) {
                play_once(&self.canvas, &track, None);
            }
            self.stage = stage;
            self.view_box = clip.view_box;
            self.area = area;
            self.tree = tree;
            self.smooth = pace == Pace::Display;
            self.ticks = pace.ticks();
            self.turn_back();
            self.freeze(0.0);
            self.fit(size, scale);
            if running {
                self.play();
            }
        });
        Ok(())
    }

    /// `size` of the window in points, `scale` in physical pixels per point.
    pub fn fit(&mut self, size: CGSize, scale: f64) {
        let [x, y, w, h] = self.view_box;
        let area = self.area;
        // Keeps the proportions and centers the drawing, as a browser does.
        let points_per_unit = (area.w / w).min(area.h / h);
        let left = (area.w - w * points_per_unit) / 2.0;
        let top = (area.h - h * points_per_unit) / 2.0;
        without_implicit_animation(|| {
            self.flipped.setFrame(CGRect::new(CGPoint::ZERO, size));
            self.canvas.setFrame(CGRect::new(
                CGPoint::new(area.x, area.y),
                CGSize::new(area.w, area.h),
            ));
            self.stage
                .setBounds(CGRect::new(CGPoint::new(x, y), CGSize::ZERO));
            self.stage.setPosition(CGPoint::new(left, top));
            self.stage.setTransform(CATransform3D::new_scale(
                points_per_unit,
                points_per_unit,
                1.0,
            ));
            self.pixels_per_unit = points_per_unit * scale;
            if matches!(self.clock, Clock::Running { .. }) {
                // The steps depend on the size.
                self.stop();
                self.play();
            }
        });
    }

    /// Turns the drawing around the middle of the window, this one and the next ones. `turn_back`
    /// names layers, such as text, turned again inside the width given, so they read.
    pub fn set_mirrored(&mut self, turn_back: Option<Vec<(String, f64)>>) {
        if self.mirror == turn_back {
            return;
        }
        self.mirror = turn_back;
        without_implicit_animation(|| {
            let turn = match self.mirror {
                // Around the anchor, the middle of the window.
                Some(_) => CATransform3D::new_scale(-1.0, 1.0, 1.0),
                None => CATransform3D::new_scale(1.0, 1.0, 1.0),
            };
            self.flipped.setSublayerTransform(turn);
            self.turn_back();
        });
    }

    /// Turns the drawing clockwise by `degrees` around `pivot`, in points from the window's top
    /// left corner. Separate from the mirror.
    pub fn set_turn(&self, degrees: f64, pivot: [f64; 2]) {
        let turn = CATransform3D::new_rotation(-degrees.to_radians(), 0.0, 0.0, 1.0);
        let turn = self.about(pivot, turn);
        without_implicit_animation(|| self.flipped.setTransform(turn));
    }

    /// Squashes the drawing onto `pivot` and back, as much as `intensity`, 0 to 1, says.
    pub fn squash(&self, intensity: f64, pivot: [f64; 2]) {
        // Wide and flat first, then a small bounce: the original's keyframes, at full strength.
        const SHAPES: [(f64, f64, f64); 6] = [
            (0.0, 1.0, 1.0),
            (0.1, 1.35, 0.45),
            (0.35, 1.25, 0.6),
            (0.65, 1.08, 0.88),
            (0.85, 0.97, 1.04),
            (1.0, 1.0, 1.0),
        ];
        let base = self.flipped.transform();
        let values: Vec<Retained<NSValue>> = SHAPES
            .iter()
            .map(|&(_, x, y)| {
                let scale = |s: f64| 1.0 + (s - 1.0) * intensity;
                let squashed = self.about(pivot, CATransform3D::new_scale(scale(x), scale(y), 1.0));
                // SAFETY: a plain struct, copied into the value.
                unsafe { NSValue::valueWithCATransform3D(squashed.concat(base)) }
            })
            .collect();
        let times: Vec<_> = SHAPES.iter().map(|(t, ..)| NSNumber::new_f64(*t)).collect();
        let path = NSString::from_str("transform");
        let animation = CAKeyframeAnimation::animationWithKeyPath(Some(&path));
        let values = NSArray::from_retained_slice(&values);
        // SAFETY: `transform` takes transform values.
        unsafe { animation.setValues(Some(values.cast_unchecked::<AnyObject>())) };
        animation.setKeyTimes(Some(&NSArray::from_retained_slice(&times)));
        animation.setDuration(js_round(200.0 + 160.0 * intensity) / 1000.0);
        animation.setRemovedOnCompletion(true);
        self.flipped
            .addAnimation_forKey(&animation, Some(&NSString::from_str(SQUASH)));
    }

    pub fn end_squash(&self) {
        self.flipped
            .removeAnimationForKey(&NSString::from_str(SQUASH));
    }

    /// Wobbles the drawing around `pivot`, as for tests that failed.
    pub fn shake(&self, pivot: [f64; 2]) {
        // When, how far sideways in points, and how far turned in degrees.
        const STEPS: [(f64, f64, f64); 7] = [
            (0.0, 0.0, 0.0),
            (0.15, -6.0, -3.0),
            (0.3, 6.0, 3.0),
            (0.45, -5.0, -2.0),
            (0.6, 5.0, 2.0),
            (0.75, -3.0, -1.0),
            (1.0, 0.0, 0.0),
        ];
        let base = self.flipped.transform();
        let values = STEPS.map(|(_, x, degrees)| {
            let turn = CATransform3D::new_rotation(-f64::to_radians(degrees), 0.0, 0.0, 1.0);
            let moved = self
                .about(pivot, turn)
                .concat(CATransform3D::new_translation(x, 0.0, 0.0));
            moved.concat(base)
        });
        let times = STEPS.map(|(at, ..)| at);
        let animation = keyframes("transform", &transforms(&values), &times);
        animation.setDuration(0.6);
        self.flipped
            .addAnimation_forKey(&animation, Some(&NSString::from_str(SHAKE)));
    }

    /// Throws paper bits up from the middle of the window, as for tests that passed. They take
    /// themselves away.
    pub fn confetti(&self) {
        const BITS: usize = 18;
        const SIDE: f64 = 7.0;
        const FALL_S: f64 = 1.2;
        let size = self.flipped.bounds().size;
        without_implicit_animation(|| {
            for bit in 0..BITS {
                let layer = CALayer::new();
                layer.setBounds(CGRect::new(CGPoint::ZERO, CGSize::new(SIDE, SIDE)));
                layer.setCornerRadius(1.0);
                layer.setOpacity(0.0);
                let share = bit as f64 / BITS as f64;
                // Evenly around the colour wheel, neighbours apart.
                let color = hue((share * 7.0).fract());
                layer.setBackgroundColor(Some(&color));
                let from = [size.width * (0.3 + 0.4 * share), size.height * 0.34];
                layer.setPosition(CGPoint::new(from[0], from[1]));
                self.flipped.addSublayer(&layer);

                let side = if bit % 2 == 0 { 1.0 } else { -1.0 };
                let across = side * (10 + (bit * 7) % 60) as f64;
                let falls = [0.0, 0.25, 0.5, 0.75, 1.0].map(|at: f64| {
                    let scale = 1.0 - 0.4 * at;
                    let turn = (540.0 * at).to_radians();
                    CATransform3D::new_scale(scale, scale, 1.0)
                        .concat(CATransform3D::new_rotation(turn, 0.0, 0.0, 1.0))
                        .concat(CATransform3D::new_translation(across * at, 90.0 * at, 0.0))
                });
                let path = keyframes(
                    "transform",
                    &transforms(&falls),
                    &[0.0, 0.25, 0.5, 0.75, 1.0],
                );
                let fades = [1.0, 0.0].map(NSNumber::new_f64);
                let fades = NSArray::from_retained_slice(&fades);
                // SAFETY: numbers are what `opacity` takes; the array only loses its type.
                let fades = unsafe { Retained::cast_unchecked::<NSArray<AnyObject>>(fades) };
                let fade = keyframes("opacity", &fades, &[0.0, 1.0]);
                let begins = CACurrentMediaTime() + (bit % 6) as f64 * 0.04;

                CATransaction::begin();
                let gone = layer.clone();
                let finished = RcBlock::new(move || gone.removeFromSuperlayer());
                // SAFETY: Core Animation calls it once, on the main thread.
                unsafe { CATransaction::setCompletionBlock(Some(&finished)) };
                for (animation, key) in [(path, "fall"), (fade, "fade")] {
                    animation.setDuration(FALL_S);
                    animation.setBeginTime(begins);
                    layer.addAnimation_forKey(&animation, Some(&NSString::from_str(key)));
                }
                CATransaction::commit();
            }
        });
    }

    /// `change` with `pivot`, in points from the window's top left corner, as its fixed point.
    fn about(&self, [x, y]: [f64; 2], change: CATransform3D) -> CATransform3D {
        let size = self.flipped.bounds().size;
        // From the middle of the window, where the layer's anchor is, with y up.
        let [dx, dy] = [x - size.width / 2.0, size.height / 2.0 - y];
        CATransform3D::new_translation(-dx, -dy, 0.0)
            .concat(change)
            .concat(CATransform3D::new_translation(dx, dy, 0.0))
    }

    fn turn_back(&self) {
        let widths: HashMap<&str, f64> = (self.mirror.iter().flatten())
            .map(|(id, width)| (id.as_str(), *width))
            .collect();
        let named = self.tree.named.iter();
        for (id, (wrapper, _)) in named.flat_map(|(id, all)| all.iter().map(move |one| (id, one))) {
            let turn = match widths.get(id.as_str()) {
                Some(width) => CATransform3D::new_scale(-1.0, 1.0, 1.0)
                    .concat(CATransform3D::new_translation(*width, 0.0, 0.0)),
                None if wrapper.transform().m11 < 0.0 => CATransform3D::new_scale(1.0, 1.0, 1.0),
                None => continue,
            };
            wrapper.setTransform(turn);
        }
    }

    /// Moves a named layer, in viewBox units, on top of whatever it is playing.
    pub fn set_offset(&self, id: &str, dx: f64, dy: f64) {
        for (wrapper, _) in self.tree.named.get(id).into_iter().flatten() {
            glide(wrapper, || wrapper.setPosition(CGPoint::new(dx, dy)));
        }
    }

    /// Makes a named layer wider around its pivot and moves it.
    pub fn set_stretch(&self, id: &str, width: f64, dx: f64) {
        for (wrapper, [pivot, _]) in self.tree.named.get(id).into_iter().flatten() {
            glide(wrapper, || {
                wrapper.setTransform(CATransform3D::new_scale(width, 1.0, 1.0));
                wrapper.setPosition(CGPoint::new(pivot * (1.0 - width) + dx, 0.0));
            });
        }
    }

    pub fn play(&mut self) {
        let Clock::Stopped { at_ms } = self.clock else {
            return;
        };
        let start = CACurrentMediaTime() - at_ms / 1000.0;
        without_implicit_animation(|| {
            for moving in &self.tree.moving {
                apply(&moving.layer, &moving.base);
                for (i, track) in moving.tracks.iter().enumerate() {
                    let same = |other: &&Track| other.property == track.property;
                    let sharing = moving.tracks.iter().filter(same).count();
                    let specs = if self.smooth {
                        to_smooth_specs(track, &moving.base, sharing)
                    } else {
                        let tolerance = VISIBLE_PIXELS / (self.pixels_per_unit * moving.scale);
                        let steps = steps_of(track, self.ticks, moving.reach, tolerance);
                        to_specs(track, &steps, &moving.base, sharing)
                    };
                    for spec in specs {
                        let key = NSString::from_str(&format!("{i}.{}", spec.key_path));
                        let animation = animation(&spec, track, start);
                        moving.layer.addAnimation_forKey(&animation, Some(&key));
                    }
                }
            }
        });
        self.clock = Clock::Running { start };
    }

    /// Freezes the current frame. Nothing is left for the window server to animate.
    pub fn stop(&mut self) {
        if let Clock::Running { start } = self.clock {
            self.freeze((CACurrentMediaTime() - start) * 1000.0);
        }
    }

    /// Freezes this moment of the clip.
    pub fn hold(&mut self, at_ms: f64) {
        self.freeze(at_ms);
    }

    fn freeze(&mut self, at_ms: f64) {
        without_implicit_animation(|| {
            for moving in &self.tree.moving {
                let pose = moving
                    .tracks
                    .iter()
                    .fold(moving.base, |pose, track| sample(track, &pose, at_ms));
                moving.layer.removeAllAnimations();
                apply(&moving.layer, &pose);
            }
        });
        self.clock = Clock::Stopped { at_ms };
    }
}

fn animation(spec: &KeyframeSpec, track: &Track, start: f64) -> Retained<CAKeyframeAnimation> {
    let numbers = |values: &[f64]| {
        let numbers: Vec<_> = values.iter().map(|v| NSNumber::new_f64(*v)).collect();
        NSArray::from_retained_slice(&numbers)
    };
    let path = NSString::from_str(spec.key_path);
    let animation = CAKeyframeAnimation::animationWithKeyPath(Some(&path));
    let values = numbers(&spec.values);
    // SAFETY: every key path used here takes numbers.
    unsafe { animation.setValues(Some(values.cast_unchecked::<AnyObject>())) };
    animation.setKeyTimes(Some(&numbers(&spec.key_times)));
    if spec.curves.is_empty() {
        // SAFETY: a constant exported by QuartzCore.
        animation.setCalculationMode(unsafe { kCAAnimationDiscrete });
    } else {
        let curves: Vec<_> = spec.curves.iter().copied().map(curve).collect();
        animation.setTimingFunctions(Some(&NSArray::from_retained_slice(&curves)));
    }
    animation.setDuration(spec.duration_s);
    animation.setRepeatCount(spec.repeat);
    animation.setAutoreverses(spec.autoreverses);
    animation.setBeginTime(start + track.delay_ms / 1000.0);
    // SAFETY: constants exported by QuartzCore.
    let fill = unsafe {
        match (track.fill_backwards, track.fill_forwards) {
            (false, false) => None,
            (false, true) => Some(kCAFillModeForwards),
            (true, false) => Some(kCAFillModeBackwards),
            (true, true) => Some(kCAFillModeBoth),
        }
    };
    if let Some(fill) = fill {
        animation.setFillMode(fill);
    }
    animation.setRemovedOnCompletion(!track.fill_forwards);
    animation
}

pub(super) fn curve([x1, y1, x2, y2]: [f64; 4]) -> Retained<CAMediaTimingFunction> {
    CAMediaTimingFunction::functionWithControlPoints(x1 as f32, y1 as f32, x2 as f32, y2 as f32)
}

fn canvas_layer() -> Retained<CALayer> {
    let canvas = CALayer::new();
    canvas.setMasksToBounds(true);
    canvas
}

/// Plays a track that changes the opacity, then takes `gone` off the screen.
fn play_once(layer: &CALayer, track: &Track, gone: Option<Retained<CALayer>>) {
    CATransaction::begin();
    let is_leaving = gone.is_some();
    let finished = RcBlock::new(move || {
        if let Some(gone) = &gone {
            gone.removeFromSuperlayer();
        }
    });
    if is_leaving {
        // SAFETY: Core Animation calls it once, on the main thread.
        unsafe { CATransaction::setCompletionBlock(Some(&finished)) };
        layer.setOpacity(0.0);
    }
    let steps = steps(track, 0.0, 1.0);
    for spec in to_specs(track, &steps, &Pose::IDENTITY, 1) {
        let animation = animation(&spec, track, CACurrentMediaTime());
        // It ends where the layer stays.
        animation.setRemovedOnCompletion(true);
        let key = NSString::from_str("fade");
        layer.addAnimation_forKey(&animation, Some(&key));
    }
    CATransaction::commit();
}

const SQUASH: &str = "squash";
const SHAKE: &str = "shake";

fn transforms(values: &[CATransform3D]) -> Retained<NSArray<AnyObject>> {
    let values: Vec<_> = (values.iter())
        // SAFETY: a plain struct, copied into the value.
        .map(|value| unsafe { NSValue::valueWithCATransform3D(*value) })
        .collect();
    let values = NSArray::from_retained_slice(&values);
    // SAFETY: the array only loses the type of what it holds.
    unsafe { Retained::cast_unchecked(values) }
}

/// Plays once and goes away. The values must be of the kind the property takes.
fn keyframes(
    property: &str,
    values: &NSArray<AnyObject>,
    times: &[f64],
) -> Retained<CAKeyframeAnimation> {
    let path = NSString::from_str(property);
    let animation = CAKeyframeAnimation::animationWithKeyPath(Some(&path));
    let times: Vec<_> = times.iter().map(|at| NSNumber::new_f64(*at)).collect();
    // SAFETY: the callers pair each property with its own kind of value.
    unsafe { animation.setValues(Some(values)) };
    animation.setKeyTimes(Some(&NSArray::from_retained_slice(&times)));
    animation.setRemovedOnCompletion(true);
    animation
}

/// A bright colour, by its place around the colour wheel, 0 to 1.
fn hue(at: f64) -> CFRetained<CGColor> {
    let part = |shift: f64| {
        let from_peak = ((at + shift).fract() * 6.0 - 3.0).abs() - 1.0;
        0.35 + 0.65 * from_peak.clamp(0.0, 1.0)
    };
    CGColor::new_srgb(part(0.0), part(2.0 / 3.0), part(1.0 / 3.0), 1.0)
}

/// JavaScript's `Math.round`.
fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}

pub(super) fn without_implicit_animation(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}

/// Moves a layer to where `change` puts it, from where it is seen now, so a cursor that goes on
/// moving never makes the eyes jump. As `transition: transform 0.2s ease-out` in the original's
/// drawings.
fn glide(layer: &CALayer, change: impl FnOnce()) {
    const SECONDS: f64 = 0.2;
    // SAFETY: only read, before anything changes.
    let seen = unsafe { layer.presentationLayer() };
    without_implicit_animation(|| {
        change();
        // Not on screen yet: there is nowhere to come from.
        let Some(seen) = seen else { return };
        // SAFETY: plain structs, copied into the values.
        let (position, transform) = unsafe {
            (
                NSValue::valueWithPoint(seen.position()),
                NSValue::valueWithCATransform3D(seen.transform()),
            )
        };
        let from = [("position", position), ("transform", transform)];
        for (path, from) in from {
            let path = NSString::from_str(path);
            let animation = CABasicAnimation::animationWithKeyPath(Some(&path));
            // SAFETY: the value has the type of the property; without a `toValue` it ends at the
            // layer's own.
            unsafe { animation.setFromValue(Some(&from)) };
            animation.setDuration(SECONDS);
            // SAFETY: a constant exported by QuartzCore.
            let ease_out = unsafe { kCAMediaTimingFunctionEaseOut };
            animation.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(ease_out)));
            layer.addAnimation_forKey(&animation, Some(&path));
        }
    });
}

/// An empty box at `pivot`: children keep their SVG coordinates and turn around it.
fn pivot_layer(pivot: [f64; 2]) -> Retained<CALayer> {
    let layer = CALayer::new();
    let pivot = CGPoint::new(pivot[0], pivot[1]);
    layer.setBounds(CGRect::new(pivot, CGSize::ZERO));
    layer.setPosition(pivot);
    layer
}

/// Colours the pixels in place, before AppKit makes an image of them. Only 8-bit RGBA, the
/// format of every converted picture; anything else keeps its colours.
fn tint_bitmap(bitmap: &NSBitmapImageRep, tint: &[ColorMatrix]) {
    let format = bitmap.bitmapFormat();
    let rgba = bitmap.bitsPerSample() == 8
        && bitmap.samplesPerPixel() == 4
        && bitmap.bitsPerPixel() == 32
        && bitmap.hasAlpha()
        && !bitmap.isPlanar()
        && !format.contains(NSBitmapFormat::AlphaFirst)
        && !format.contains(NSBitmapFormat::FloatingPointSamples);
    if tint.is_empty() || !rgba {
        return;
    }
    let (row, width, height) = (
        bitmap.bytesPerRow(),
        bitmap.pixelsWide(),
        bitmap.pixelsHigh(),
    );
    let data = bitmap.bitmapData();
    if data.is_null() || width <= 0 || height <= 0 {
        return;
    }
    let premultiplied = !format.contains(NSBitmapFormat::AlphaNonpremultiplied);
    for y in 0..height as usize {
        // SAFETY: each row holds `width` pixels of 4 bytes within `bytesPerRow`, inside the
        // buffer the bitmap owns, and nothing else reads it meanwhile.
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(data.add(y * row as usize), width as usize * 4)
        };
        crate::tint_rgba(pixels, premultiplied, tint);
    }
}

/// `scale` is that of everything around the layer.
fn build(
    source: &Layer,
    dir: &Path,
    scale: f64,
    tint: &[ColorMatrix],
    tree: &mut Tree,
) -> io::Result<Retained<CALayer>> {
    let layer = pivot_layer(source.origin);
    apply(&layer, &source.base);
    if let Some(image) = &source.image {
        let [x, y, w, h] = image.rect;
        let picture = CALayer::new();
        picture.setFrame(CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)));
        let png = NSData::with_bytes(&std::fs::read(dir.join(&image.file))?);
        let bitmap = NSBitmapImageRep::imageRepWithData(&png)
            .inspect(|bitmap| tint_bitmap(bitmap, if image.is_added() { &[] } else { tint }))
            .and_then(|bitmap| bitmap.CGImage())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, image.file.clone()))?;
        // SAFETY: CGImage is one of the types `contents` accepts.
        unsafe { picture.setContents(Some(bitmap.as_ref())) };
        layer.addSublayer(&picture);
    }
    for child in &source.children {
        let scale = scale * largest_scale(source);
        layer.addSublayer(&*build(child, dir, scale, tint, tree)?);
    }
    if !source.tracks.is_empty() {
        tree.moving.push(Moving {
            layer: layer.clone(),
            base: source.base,
            tracks: source.tracks.clone(),
            reach: reach(source),
            scale,
        });
    }
    let Some(id) = &source.id else {
        return Ok(layer);
    };
    let wrapper = pivot_layer([0.0, 0.0]);
    wrapper.addSublayer(&layer);
    tree.named
        .entry(id.clone())
        .or_default()
        .push((wrapper.clone(), source.origin));
    Ok(wrapper)
}

fn apply(layer: &CALayer, pose: &Pose) {
    let turn = CATransform3D::new_rotation(pose.rotate_deg.to_radians(), 0.0, 0.0, 1.0);
    let turned = CATransform3D::new_scale(pose.scale[0], pose.scale[1], 1.0).concat(turn);
    let moved = CATransform3D::new_translation(pose.translate[0], pose.translate[1], 0.0);
    layer.setTransform(turned.concat(moved));
    layer.setOpacity(pose.opacity as f32);
}
