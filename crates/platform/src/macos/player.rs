//! Builds the layer tree for a clip.

use anim::{Clip, Layer, Pose};
use objc2::rc::Retained;
use objc2_app_kit::NSBitmapImageRep;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSData;
use objc2_quartz_core::{CALayer, CATransaction, CATransform3D};
use std::io;
use std::path::Path;

pub struct Player {
    /// Fills the window and turns the y axis down, as in SVG.
    flipped: Retained<CALayer>,
    /// Maps viewBox units to points. Everything below it is in SVG coordinates.
    stage: Retained<CALayer>,
    view_box: [f64; 4],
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
        }
    }

    pub fn load(&mut self, clip: &Clip, dir: &Path) -> io::Result<()> {
        let root = build(&clip.root, dir)?;
        let stage = CALayer::new();
        stage.addSublayer(&root);
        without_implicit_animation(|| {
            self.stage.removeFromSuperlayer();
            self.flipped.addSublayer(&stage);
        });
        self.stage = stage;
        self.view_box = clip.view_box;
        Ok(())
    }

    pub fn fit(&self, width: f64, height: f64) {
        let [x, y, w, h] = self.view_box;
        without_implicit_animation(|| {
            let whole = CGSize::new(width, height);
            self.flipped.setFrame(CGRect::new(CGPoint::ZERO, whole));
            self.stage
                .setBounds(CGRect::new(CGPoint::new(x, y), CGSize::ZERO));
            self.stage.setPosition(CGPoint::new(0.0, 0.0));
            self.stage
                .setTransform(CATransform3D::new_scale(width / w, height / h, 1.0));
        });
    }
}

pub fn without_implicit_animation(change: impl FnOnce()) {
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::commit();
}

fn build(source: &Layer, dir: &Path) -> io::Result<Retained<CALayer>> {
    let layer = CALayer::new();
    // An empty box at the pivot: children keep their SVG coordinates and turn around it.
    let pivot = CGPoint::new(source.origin[0], source.origin[1]);
    layer.setBounds(CGRect::new(pivot, CGSize::ZERO));
    layer.setPosition(pivot);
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
        layer.addSublayer(&*build(child, dir)?);
    }
    Ok(layer)
}

fn apply(layer: &CALayer, pose: &Pose) {
    let turn = CATransform3D::new_rotation(pose.rotate_deg.to_radians(), 0.0, 0.0, 1.0);
    let turned = CATransform3D::new_scale(pose.scale[0], pose.scale[1], 1.0).concat(turn);
    let moved = CATransform3D::new_translation(pose.translate[0], pose.translate[1], 0.0);
    layer.setTransform(turned.concat(moved));
    layer.setOpacity(pose.opacity as f32);
}
