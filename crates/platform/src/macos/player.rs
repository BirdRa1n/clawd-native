//! Builds the layer tree for a clip and plays it.
//!
//! The window server runs the animations, so this process stays idle while the pet moves.
//! Smooth ones make it recompose the screen on every refresh, whatever frame rate we ask for,
//! so tracks are played as discrete steps that each change something visible.

use super::keyframes::{KeyframeSpec, to_specs};
use anim::{Clip, Layer, Pose, Track, sample, steps};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSBitmapImageRep;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSData, NSNumber, NSString};
use objc2_quartz_core::{
    CACurrentMediaTime, CAKeyframeAnimation, CALayer, CAMediaTiming, CATransaction, CATransform3D,
    kCAAnimationDiscrete, kCAFillModeForwards,
};
use std::collections::HashMap;
use std::io;
use std::path::Path;

const MAX_FPS: f64 = 24.0;
/// Smallest movement worth a redraw, in physical pixels.
const VISIBLE_PIXELS: f64 = 0.5;

struct Moving {
    layer: Retained<CALayer>,
    base: Pose,
    tracks: Vec<Track>,
    /// How far the content gets from the pivot, in viewBox units.
    reach: f64,
}

#[derive(Default)]
struct Tree {
    moving: Vec<Moving>,
    /// Wrappers of the layers with an ID, free for `set_offset`.
    named: HashMap<String, Retained<CALayer>>,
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
    /// Maps viewBox units to points. Everything below it is in SVG coordinates.
    stage: Retained<CALayer>,
    view_box: [f64; 4],
    pixels_per_unit: f64,
    tree: Tree,
    clock: Clock,
}

impl Player {
    pub fn new(host: &CALayer) -> Self {
        // Not on `host` itself: AppKit resets the flag there to match the view.
        let flipped = CALayer::new();
        flipped.setGeometryFlipped(true);
        host.addSublayer(&flipped);
        let stage = CALayer::new();
        flipped.addSublayer(&stage);
        Self {
            flipped,
            stage,
            view_box: [0.0, 0.0, 1.0, 1.0],
            pixels_per_unit: 1.0,
            tree: Tree::default(),
            clock: Clock::Stopped { at_ms: 0.0 },
        }
    }

    /// Replaces the clip and starts it from zero, keeping the paused state.
    pub fn load(&mut self, clip: &Clip, dir: &Path, size: CGSize, scale: f64) -> io::Result<()> {
        let mut tree = Tree::default();
        let root = build(&clip.root, dir, &mut tree)?;
        let stage = CALayer::new();
        stage.addSublayer(&root);
        let running = matches!(self.clock, Clock::Running { .. });
        without_implicit_animation(|| {
            self.stage.removeFromSuperlayer();
            self.flipped.addSublayer(&stage);
            self.stage = stage;
            self.view_box = clip.view_box;
            self.tree = tree;
            self.clock = Clock::Stopped { at_ms: 0.0 };
            self.fit(size, scale);
            if running {
                self.play();
            }
        });
        Ok(())
    }

    /// `size` in points, `scale` in physical pixels per point.
    pub fn fit(&mut self, size: CGSize, scale: f64) {
        let [x, y, w, h] = self.view_box;
        let (across, down) = (size.width / w, size.height / h);
        without_implicit_animation(|| {
            self.flipped.setFrame(CGRect::new(CGPoint::ZERO, size));
            self.stage
                .setBounds(CGRect::new(CGPoint::new(x, y), CGSize::ZERO));
            self.stage.setPosition(CGPoint::ZERO);
            self.stage
                .setTransform(CATransform3D::new_scale(across, down, 1.0));
            self.pixels_per_unit = across.max(down) * scale;
            if matches!(self.clock, Clock::Running { .. }) {
                // The steps depend on the size.
                self.stop();
                self.play();
            }
        });
    }

    /// Moves a named layer, in viewBox units, on top of whatever it is playing.
    pub fn set_offset(&self, id: &str, dx: f64, dy: f64) {
        if let Some(wrapper) = self.tree.named.get(id) {
            without_implicit_animation(|| wrapper.setPosition(CGPoint::new(dx, dy)));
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
                    let tolerance = VISIBLE_PIXELS / self.pixels_per_unit;
                    let steps = steps(track, moving.reach, tolerance, MAX_FPS);
                    for spec in to_specs(track, &steps) {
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

    /// Freezes the first frame.
    pub fn rewind(&mut self) {
        self.freeze(0.0);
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
    // SAFETY: a constant exported by QuartzCore.
    animation.setCalculationMode(unsafe { kCAAnimationDiscrete });
    animation.setDuration(spec.duration_s);
    animation.setRepeatCount(spec.repeat);
    animation.setAutoreverses(spec.autoreverses);
    animation.setBeginTime(start + track.delay_ms / 1000.0);
    if track.fill_forwards {
        // SAFETY: a constant exported by QuartzCore.
        animation.setFillMode(unsafe { kCAFillModeForwards });
        animation.setRemovedOnCompletion(false);
    }
    animation
}

fn without_implicit_animation(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}

/// An empty box at `pivot`: children keep their SVG coordinates and turn around it.
fn pivot_layer(pivot: [f64; 2]) -> Retained<CALayer> {
    let layer = CALayer::new();
    let pivot = CGPoint::new(pivot[0], pivot[1]);
    layer.setBounds(CGRect::new(pivot, CGSize::ZERO));
    layer.setPosition(pivot);
    layer
}

fn build(source: &Layer, dir: &Path, tree: &mut Tree) -> io::Result<Retained<CALayer>> {
    let layer = pivot_layer(source.origin);
    apply(&layer, &source.base);
    if let Some(image) = &source.image {
        let [x, y, w, h] = image.rect;
        let picture = CALayer::new();
        picture.setFrame(CGRect::new(CGPoint::new(x, y), CGSize::new(w, h)));
        let png = NSData::with_bytes(&std::fs::read(dir.join(&image.file))?);
        let bitmap = NSBitmapImageRep::imageRepWithData(&png)
            .and_then(|bitmap| bitmap.CGImage())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, image.file.clone()))?;
        // SAFETY: CGImage is one of the types `contents` accepts.
        unsafe { picture.setContents(Some(bitmap.as_ref())) };
        layer.addSublayer(&picture);
    }
    for child in &source.children {
        layer.addSublayer(&*build(child, dir, tree)?);
    }
    if !source.tracks.is_empty() {
        tree.moving.push(Moving {
            layer: layer.clone(),
            base: source.base,
            tracks: source.tracks.clone(),
            reach: reach(source, source.origin),
        });
    }
    let Some(id) = &source.id else {
        return Ok(layer);
    };
    let wrapper = pivot_layer([0.0, 0.0]);
    wrapper.addSublayer(&layer);
    tree.named.insert(id.clone(), wrapper.clone());
    Ok(wrapper)
}

/// Distance from `pivot` to the farthest image corner, ignoring nested movement.
fn reach(layer: &Layer, pivot: [f64; 2]) -> f64 {
    let own = layer.image.as_ref().map_or(0.0, |image| {
        let [x, y, w, h] = image.rect;
        let side =
            |start: f64, size: f64, at: f64| (start - at).abs().max((start + size - at).abs());
        side(x, w, pivot[0]).hypot(side(y, h, pivot[1]))
    });
    let children = layer.children.iter().map(|child| reach(child, pivot));
    children.fold(own, f64::max)
}

fn apply(layer: &CALayer, pose: &Pose) {
    let turn = CATransform3D::new_rotation(pose.rotate_deg.to_radians(), 0.0, 0.0, 1.0);
    let turned = CATransform3D::new_scale(pose.scale[0], pose.scale[1], 1.0).concat(turn);
    let moved = CATransform3D::new_translation(pose.translate[0], pose.translate[1], 0.0);
    layer.setTransform(turned.concat(moved));
    layer.setOpacity(pose.opacity as f32);
}
