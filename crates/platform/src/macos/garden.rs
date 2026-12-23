//! What the screens are made of: colours that follow light and dark, rounded letters, buttons,
//! the landscape, the pet standing in it, and the card a bubble is.

use super::motion::{appear, grow, land, layer_of, slide, sway};
use super::panel::reduce_motion;
use super::player::{Fade, Player, without_implicit_animation};
use crate::garden::{Garden, Paint, garden};
use crate::motion;
use crate::{Portrait, Rect};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSBezierPath, NSBox, NSBoxType, NSButton, NSColor, NSFont, NSFontAttributeName,
    NSFontDescriptorSystemDesignRounded, NSFontWeight, NSFontWeightBold, NSFontWeightHeavy,
    NSFontWeightSemibold, NSForegroundColorAttributeName, NSImage, NSPanel, NSShadow,
    NSStringDrawing, NSStringDrawingOptions, NSStringNSExtendedStringDrawing, NSTitlePosition,
    NSUnderlineStyle, NSUnderlineStyleAttributeName, NSView,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::{
    NSArray, NSAttributedStringKey, NSData, NSDictionary, NSNumber, NSPoint, NSRect, NSSize,
    NSString,
};
use objc2_quartz_core::CALayer;
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

/// How much of the pet stands out over a bubble, and how tall its body is there.
pub(super) const PEEK: f64 = 58.0;
const PEEK_BODY: f64 = 27.0;
/// Room around a bubble for its shadow.
const SHADE: f64 = 24.0;
const CARD_RADIUS: f64 = 20.0;

pub(super) fn paint([r, g, b]: Paint) -> Retained<NSColor> {
    let part = |n: u8| f64::from(n) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(r), part(g), part(b), 1.0)
}

pub(super) fn is_dark(appearance: &NSAppearance) -> bool {
    // SAFETY: constants exported by AppKit.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let names = NSArray::from_slice(&[light, dark]);
    (appearance.bestMatchFromAppearancesWithNames(&names)).is_some_and(|name| *name == *dark)
}

/// One of the garden's colours, by day or by night as the window it is drawn in.
pub(super) fn shade(pick: fn(&Garden) -> Paint) -> Retained<NSColor> {
    let provider = RcBlock::new(move |appearance: NonNull<NSAppearance>| {
        // SAFETY: AppKit gives an appearance that lives for the call.
        let dark = is_dark(unsafe { appearance.as_ref() });
        let colour = Retained::autorelease_ptr(paint(pick(garden(dark))));
        NonNull::new(colour).expect("a colour just made")
    });
    // SAFETY: the block returns a valid colour, autoreleased.
    unsafe { NSColor::colorWithName_dynamicProvider(None, &provider) }
}

#[derive(Clone, Copy)]
pub(super) enum Weight {
    Semibold,
    Bold,
    Heavy,
}

/// The system's letters with round ends.
pub(super) fn rounded(size: f64, weight: Weight) -> Retained<NSFont> {
    // SAFETY: constants exported by AppKit.
    let weight: NSFontWeight = unsafe {
        match weight {
            Weight::Semibold => NSFontWeightSemibold,
            Weight::Bold => NSFontWeightBold,
            Weight::Heavy => NSFontWeightHeavy,
        }
    };
    let font = NSFont::systemFontOfSize_weight(size, weight);
    // SAFETY: as above.
    let round = unsafe { NSFontDescriptorSystemDesignRounded };
    (font.fontDescriptor().fontDescriptorWithDesign(round))
        .and_then(|round| NSFont::fontWithDescriptor_size(&round, size))
        .unwrap_or(font)
}

/// A filled box, behind other views.
pub(super) fn plate(
    mtm: MainThreadMarker,
    fill: fn(&Garden) -> Paint,
    radius: f64,
) -> Retained<NSBox> {
    let plate = NSBox::new(mtm);
    plate.setBoxType(NSBoxType::Custom);
    plate.setTitlePosition(NSTitlePosition::NoTitle);
    plate.setBorderWidth(0.0);
    plate.setCornerRadius(radius);
    plate.setFillColor(&shade(fill));
    plate
}

pub(super) fn picture(svg: &str) -> Option<Retained<NSImage>> {
    NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(svg.as_bytes()))
}

// ── Buttons ──

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// The way ahead.
    Main,
    Plain,
    /// Only words.
    Quiet,
}

define_class!(
    // SAFETY: NSButton has no subclassing requirements beyond its initializers, which are
    // inherited, and the type has no `Drop`.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPill"]
    #[ivars = Cell<Look>]
    pub(super) struct Pill;

    impl Pill {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            draw_pill(self, self.ivars().get());
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn focus_ring_mask_bounds(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn draw_focus_ring_mask(&self) {
            pill_shape(self.bounds()).fill();
        }
    }
);

impl Pill {
    /// Without a target, as tall and wide as its words need.
    pub fn new(mtm: MainThreadMarker, title: &str, look: Look, size: f64) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Cell::new(look));
        // SAFETY: the designated initializer, inherited from NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.setBordered(false);
        this.setTitle(&NSString::from_str(title));
        this.setFont(Some(&rounded(size, Weight::Bold)));
        this.setFrameSize(pill_size(&this));
        this
    }
}

pub(super) fn pill_size(button: &NSButton) -> NSSize {
    let font = button.font();
    let points = font.as_ref().map_or(13.0, |font| font.pointSize());
    let words = words_with(font.as_deref(), &NSColor::textColor(), false);
    // SAFETY: the attributes have the types their names ask for.
    let wide = unsafe { button.title().sizeWithAttributes(Some(&words)) }.width;
    NSSize::new((wide + points * 2.4).ceil(), (points * 2.3).ceil())
}

fn pill_shape(area: NSRect) -> Retained<NSBezierPath> {
    let radius = (area.size.height / 2.0).min(16.0);
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(area, radius, radius)
}

pub(super) type Attributes =
    Retained<NSDictionary<NSAttributedStringKey, objc2::runtime::AnyObject>>;

pub(super) fn words_with(font: Option<&NSFont>, colour: &NSColor, underlined: bool) -> Attributes {
    let fallback = NSFont::systemFontOfSize(13.0);
    let line = NSNumber::new_isize(if underlined {
        NSUnderlineStyle::Single.0
    } else {
        0
    });
    // SAFETY: constants exported by AppKit.
    let keys = unsafe {
        [
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSUnderlineStyleAttributeName,
        ]
    };
    let font: &objc2::runtime::AnyObject = font.unwrap_or(&fallback).as_ref();
    NSDictionary::from_slices(&keys, &[font, colour.as_ref(), line.as_ref()])
}

/// One line in the middle of `area`, cut with "…" when it does not fit.
pub(super) fn write(text: &NSString, attributes: &Attributes, area: NSRect) {
    // SAFETY: the attributes have the types their names ask for.
    unsafe {
        let size = text.sizeWithAttributes(Some(attributes));
        let wide = size.width.min(area.size.width);
        let x = area.origin.x + (area.size.width - wide) / 2.0;
        let y = area.origin.y + (area.size.height - size.height) / 2.0;
        let place = NSRect::new(NSPoint::new(x, y), NSSize::new(wide + 1.0, size.height));
        let options = NSStringDrawingOptions::UsesLineFragmentOrigin
            | NSStringDrawingOptions::TruncatesLastVisibleLine;
        text.drawWithRect_options_attributes_context(place, options, Some(attributes), None);
    }
}

pub(super) fn draw_pill(button: &NSButton, look: Look) {
    let area = button.bounds();
    let faded = if button.isEnabled() { 1.0 } else { 0.45 };
    let (fill, letters) = match look {
        Look::Main => (Some(shade(|g| g.accent)), shade(|g| g.on_accent)),
        Look::Plain => (Some(shade(|g| g.soft)), shade(|g| g.ink)),
        Look::Quiet => (None, shade(|g| g.muted)),
    };
    let shape = pill_shape(area);
    if let Some(fill) = fill {
        fill.colorWithAlphaComponent(faded).setFill();
        shape.fill();
    }
    if button.isHighlighted() {
        shade(|g| g.ink).colorWithAlphaComponent(0.14).setFill();
        shape.fill();
    }
    let letters = letters.colorWithAlphaComponent(faded);
    let words = words_with(button.font().as_deref(), &letters, false);
    let inside = NSRect::new(
        NSPoint::new(area.origin.x + 8.0, area.origin.y),
        NSSize::new((area.size.width - 16.0).max(0.0), area.size.height),
    );
    write(&button.title(), &words, inside);
}

// ── A step of the guide ──

pub(super) const SPROUT: [f64; 2] = [82.0, 56.0];

pub(super) struct SproutIvars {
    grown: Cell<bool>,
    now: Cell<bool>,
}

define_class!(
    // SAFETY: as `Pill`.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdSprout"]
    #[ivars = SproutIvars]
    pub(super) struct Sprout;

    impl Sprout {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let [wide, tall] = SPROUT;
            if let Some(plant) = picture(crate::garden::sprout(self.ivars().grown.get())) {
                let place = NSRect::new(
                    NSPoint::new((wide - 30.0) / 2.0, 2.0),
                    NSSize::new(30.0, 32.0),
                );
                // SAFETY: a drawing call with no hints.
                unsafe {
                    plant.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                        place,
                        NSRect::ZERO,
                        objc2_app_kit::NSCompositingOperation::SourceOver,
                        1.0,
                        true,
                        None,
                    );
                }
            }
            let now = self.ivars().now.get();
            let weight = if now { Weight::Heavy } else { Weight::Bold };
            let words = words_with(Some(&rounded(11.0, weight)), &NSColor::whiteColor(), now);
            let line = NSRect::new(NSPoint::new(0.0, 36.0), NSSize::new(wide, tall - 38.0));
            write(&self.title(), &words, line);
        }
    }
);

impl Sprout {
    pub fn new(mtm: MainThreadMarker, title: &str) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(SproutIvars {
            grown: Cell::new(false),
            now: Cell::new(false),
        });
        // SAFETY: the designated initializer, inherited from NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.setBordered(false);
        this.setTitle(&NSString::from_str(title));
        this.setFrameSize(NSSize::new(SPROUT[0], SPROUT[1]));
        this
    }

    /// Appears after `delay`.
    pub fn enter(&self, delay: f64) {
        if let Some(layer) = layer_of(self) {
            grow(&layer, [0.5, 0.62], 0.3, delay);
            appear(&layer, delay, 0.2);
        }
    }

    pub fn show(&self, grown: bool, now: bool) {
        if self.ivars().grown.replace(grown) != grown
            && grown
            && let Some(layer) = layer_of(self)
        {
            grow(&layer, [0.5, 0.62], 0.55, 0.12);
        }
        self.ivars().now.set(now);
        let view: &NSView = self;
        view.setNeedsDisplay(true);
    }
}

// ── The landscape ──

/// How far the hills go by at each step of the guide, the far one and the near one.
const STRIDE: [f64; 2] = [12.0, 34.0];
const STEPS: f64 = 4.0;

#[derive(Default)]
pub(super) struct Land {
    has_sky: bool,
    step: Cell<usize>,
    drawn: Cell<Option<(bool, f64, bool)>>,
    layers: RefCell<Vec<(Part, Retained<CALayer>)>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// Behind all, and far over the top, for when the land moves down.
    Sky,
    Star([f64; 2]),
    /// Around the sun.
    Glow,
    Orb,
    /// Where it is, as a part of the width and in points from the top.
    Cloud([f64; 2]),
    /// 0 for the far one, 1 for the near one.
    Hill(usize),
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdLandscape"]
    #[ivars = Land]
    pub(super) struct Landscape;

    impl Landscape {
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: NSView's own method, with the size asked for.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.draw();
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // SAFETY: NSView's own method.
            let _: () = unsafe { msg_send![super(self), viewDidChangeEffectiveAppearance] };
            self.draw();
        }
    }
);

impl Landscape {
    /// With the sun or the moon when `sky`; or else only the hills, over what is behind.
    pub fn new(mtm: MainThreadMarker, sky: bool) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Land {
            has_sky: sky,
            ..Land::default()
        });
        // SAFETY: the designated initializer of NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        // The order makes this a layer-hosting view: AppKit leaves the tree to us.
        this.setLayer(Some(&CALayer::new()));
        this.setWantsLayer(true);
        this
    }

    /// The parts are made again only for another width or time of day, or to stand still or
    /// move again.
    pub fn draw(&self) {
        let (size, dark) = (self.frame().size, is_dark(&self.effectiveAppearance()));
        let Some(host) = self.layer().filter(|_| size.width > 0.0) else {
            return;
        };
        let land = self.ivars();
        without_implicit_animation(|| {
            let new = Some((dark, size.width, motion().landscape));
            if land.drawn.replace(new) != new {
                for (_, old) in land.layers.take() {
                    old.removeFromSuperlayer();
                }
                let parts = self.parts(dark, size);
                for (_, layer) in &parts {
                    host.addSublayer(layer);
                }
                land.layers.replace(parts);
            }
            self.place();
        });
    }

    fn parts(&self, dark: bool, size: NSSize) -> Vec<(Part, Retained<CALayer>)> {
        let mut parts = Vec::new();
        let dot = |side: f64, colour: Paint| {
            let layer = CALayer::new();
            layer.setBounds(NSRect::new(NSPoint::ZERO, NSSize::new(side, side)));
            layer.setCornerRadius(side / 2.0);
            layer.setBackgroundColor(Some(&paint(colour).CGColor()));
            layer
        };
        let still = reduce_motion() || !motion().landscape;
        let mut walk = 0.0;
        let mut tall = size.height;
        if self.ivars().has_sky {
            (walk, tall) = (STRIDE[1] * STEPS, 0.0);
            let sky = CALayer::new();
            sky.setBackgroundColor(Some(&paint(garden(dark).sky).CGColor()));
            parts.push((Part::Sky, sky));
            if dark {
                for (at, star) in crate::garden::STARS.into_iter().enumerate() {
                    let layer = dot(3.5, garden(dark).orb);
                    if !still {
                        // Each at its own pace.
                        let seconds = 1.3 + (at * 7 % 5) as f64 * 0.45;
                        sway(&layer, "opacity", [1.0, 0.25], seconds);
                    }
                    parts.push((Part::Star(star), layer));
                }
            }
            let glow = dot(104.0, garden(dark).orb);
            glow.setOpacity(if dark { 0.08 } else { 0.22 });
            if !still {
                sway(&glow, "transform.scale", [0.92, 1.12], 2.6);
            }
            parts.push((Part::Glow, glow));
            parts.extend(drawn(&crate::garden::orb(dark)).map(|orb| (Part::Orb, orb)));
            if !dark {
                for (at, scale) in [([0.14, 62.0], 1.3), ([0.6, 40.0], 1.1)] {
                    let Some(cloud) = drawn(&crate::garden::cloud(scale)) else {
                        continue;
                    };
                    if !still {
                        let far = 26.0 * scale;
                        sway(&cloud, "transform.translation.x", [-far, far], 9.0 * scale);
                    }
                    parts.push((Part::Cloud(at), cloud));
                }
            }
        }
        let hills = crate::garden::hills(dark, size.width + walk, tall);
        for (at, hill) in hills.iter().enumerate() {
            parts.extend(drawn(hill).map(|hill| (Part::Hill(at), hill)));
        }
        parts
    }

    /// Everything where it belongs, with y up as in the layer of this view.
    fn place(&self) {
        const OVER: f64 = 600.0;
        let NSSize { width, height } = self.frame().size;
        for (part, layer) in self.ivars().layers.borrow().iter() {
            let size = layer.bounds().size;
            let at = match *part {
                Part::Sky => {
                    let whole = NSSize::new(width, height + OVER);
                    layer.setBounds(NSRect::new(NSPoint::ZERO, whole));
                    NSPoint::new(width / 2.0, (height + OVER) / 2.0)
                }
                Part::Star([x, y]) | Part::Cloud([x, y]) => NSPoint::new(width * x, height - y),
                Part::Glow | Part::Orb => NSPoint::new(width * 0.85, height - 82.0),
                Part::Hill(at) => {
                    let gone = STRIDE[at] * self.ivars().step.get() as f64;
                    NSPoint::new(size.width / 2.0 - gone, size.height / 2.0)
                }
            };
            layer.setPosition(at);
        }
    }

    /// The hills go by on the way to this step.
    pub fn walk_to(&self, step: usize) {
        let before = self.ivars().step.replace(step);
        if before == step {
            return;
        }
        without_implicit_animation(|| self.place());
        if layer_of(self).is_none() {
            return;
        }
        let steps = step as f64 - before as f64;
        for (part, layer) in self.ivars().layers.borrow().iter() {
            if let Part::Hill(at) = part {
                slide(layer, [steps * STRIDE[*at], 0.0], 0.0, 0.9);
            }
        }
    }

    /// The land comes from this far down, after its view changed its height.
    pub fn move_from(&self, down: f64) {
        let Some(host) = layer_of(self) else { return };
        // On its way it is still where the page will be.
        host.setMasksToBounds(false);
        for (part, layer) in self.ivars().layers.borrow().iter() {
            if matches!(part, Part::Sky | Part::Hill(_)) {
                slide(layer, [0.0, down], 0.0, 0.6);
            }
        }
    }

    /// The hills come up, then the sun behind them.
    pub fn enter(&self) {
        let Some(host) = layer_of(self) else { return };
        // They come from under the edge.
        host.setMasksToBounds(true);
        for (part, layer) in self.ivars().layers.borrow().iter() {
            match part {
                Part::Sky => {}
                Part::Hill(0) => slide(layer, [0.0, 150.0], 0.1, 1.1),
                Part::Hill(_) => slide(layer, [0.0, 110.0], 0.0, 0.9),
                Part::Glow | Part::Orb => slide(layer, [-120.0, 210.0], 0.2, 1.7),
                Part::Cloud([x, _]) => {
                    let from = if *x < 0.5 { -220.0 } else { 260.0 };
                    slide(layer, [from, 0.0], 0.0, 1.8);
                }
                Part::Star([x, _]) => grow(layer, [0.5, 0.5], 0.01, 0.4 + x * 0.6),
            }
        }
    }
}

fn drawn(picture: &crate::garden::Picture) -> Option<Retained<CALayer>> {
    const DENSE: f64 = 2.0;
    let image = self::picture(&picture.svg)?;
    let layer = CALayer::new();
    let size = NSSize::new(picture.size[0], picture.size[1]);
    layer.setBounds(NSRect::new(NSPoint::ZERO, size));
    layer.setContentsScale(DENSE);
    // SAFETY: made for this layer's scale, of a type `contents` accepts.
    unsafe { layer.setContents(Some(&image.layerContentsForContentsScale(DENSE))) };
    Some(layer)
}

// ── The pet ──

pub(super) struct Standing {
    /// Plays while the view is there.
    _player: Player,
    /// Where they are in the view, 0 to 1 from its left and from its top.
    feet: [f64; 2],
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPetView"]
    #[ivars = Standing]
    pub(super) struct PetView;

    impl PetView {
        // Clicks are for what is behind it.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _point: NSPoint) -> *const NSView {
            std::ptr::null()
        }
    }
);

impl PetView {
    /// Falls into its place, or jumps where it stands.
    pub fn arrive(&self, height: f64, jumps: bool, delay: f64) {
        if let Some(layer) = layer_of(self) {
            land(&layer, self.ivars().feet, height, jumps, delay);
        }
    }

    /// Grows out of the ground.
    pub fn pop(&self, delay: f64) {
        if let Some(layer) = layer_of(self) {
            grow(&layer, self.ivars().feet, 0.2, delay);
            appear(&layer, delay, 0.12);
        }
    }

    /// The drawing with a body this tall, whose feet are at `feet` in a flipped view. `None`
    /// when it cannot be read: a screen without the pet is still a screen.
    pub fn standing(
        mtm: MainThreadMarker,
        portrait: &Portrait,
        body: f64,
        feet: [f64; 2],
    ) -> Option<Retained<Self>> {
        let clip = std::fs::read(portrait.dir.join("clip.json")).ok()?;
        let clip: anim::Clip = serde_json::from_slice(&clip).ok()?;
        let [x, y, w, h] = portrait.body;
        let unit = body / h.max(1.0);
        let [cx, cy, cw, ch] = portrait.canvas.map(|side| side * unit);
        let size = CGSize::new(cw, ch);
        let whole = Rect {
            x: 0.0,
            y: 0.0,
            w: cw,
            h: ch,
        };
        let host = CALayer::new();
        let mut player = Player::new(&host);
        player.set_on_screen();
        (player.load(&clip, &portrait.dir, whole, size, 2.0, Fade::default())).ok()?;
        if reduce_motion() || !motion().screen_pet {
            player.hold(0.0);
        } else {
            player.play();
        }
        let this = Self::alloc(mtm).set_ivars(Standing {
            _player: player,
            feet: [
                ((x + w / 2.0) * unit - cx) / cw.max(1.0),
                ((y + h) * unit - cy) / ch.max(1.0),
            ],
        });
        // SAFETY: the designated initializer of NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        // The order makes this a layer-hosting view: AppKit leaves the tree to us.
        this.setLayer(Some(&host));
        this.setWantsLayer(true);
        this.setFrame(NSRect::new(
            NSPoint::new(
                feet[0] - (x + w / 2.0) * unit + cx,
                feet[1] - (y + h) * unit + cy,
            ),
            NSSize::new(cw, ch),
        ));
        Some(this)
    }
}

// ── The card of a bubble ──

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdCardRoot"]
    struct CardRoot;

    impl CardRoot {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

/// Puts `view`, of this size, on a card in the panel, with the pet standing on it. Returns the
/// size of both, without the shadow around them.
pub(super) fn dress(
    panel: &NSPanel,
    size: [f64; 2],
    view: &NSView,
    pet: Option<&Portrait>,
) -> [f64; 2] {
    let mtm = panel.mtm();
    // Ours, under the card alone: the system's would keep the pet's first moment.
    panel.setHasShadow(false);
    panel.setBecomesKeyOnlyIfNeeded(true);
    let [w, h] = size;
    let pet = pet.and_then(|pet| {
        let feet = [SHADE + w - 48.0, PEEK + 2.0];
        PetView::standing(mtm, pet, PEEK_BODY, feet)
    });
    let top = if pet.is_some() { PEEK } else { 0.0 };
    // SAFETY: the designated initializer of NSView.
    let root: Retained<CardRoot> =
        unsafe { msg_send![CardRoot::alloc(mtm), initWithFrame: NSRect::ZERO] };
    let place = NSRect::new(NSPoint::new(SHADE, top), NSSize::new(w, h));
    let card = plate(mtm, |g| g.panel, CARD_RADIUS);
    card.setFrame(place);
    card.setWantsLayer(true);
    let shadow = NSShadow::new();
    shadow.setShadowColor(Some(&NSColor::blackColor().colorWithAlphaComponent(0.28)));
    shadow.setShadowBlurRadius(12.0);
    shadow.setShadowOffset(NSSize::new(0.0, -3.0));
    card.setShadow(Some(&shadow));
    root.addSubview(&card);
    view.setFrame(place);
    root.addSubview(view);
    if let Some(pet) = &pet {
        root.addSubview(pet);
    }
    root.setWantsLayer(true);
    panel.setContentView(Some(&root));
    [w, h + top]
}

/// The card grows out of its place as the panel comes on screen, then the pet on it.
pub(super) fn enter(panel: &NSPanel) {
    let Some(root) = panel.contentView() else {
        return;
    };
    let Some(layer) = layer_of(&root) else {
        return;
    };
    grow(&layer, [0.5, 1.0], 0.86, 0.0);
    appear(&layer, 0.0, 0.16);
    for view in root.subviews() {
        if let Ok(pet) = view.downcast::<PetView>() {
            pet.pop(0.12);
        }
    }
}

/// The panel's frame for a card asked to be here: with room for the shadow.
pub(super) fn with_shadow(frame: Rect) -> Rect {
    Rect {
        x: frame.x - SHADE,
        y: frame.y,
        w: frame.w + 2.0 * SHADE,
        h: frame.h + SHADE,
    }
}
