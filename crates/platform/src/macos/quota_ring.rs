//! The quota coins beside the pet: one or two rings, and a number next to them.
//!
//! It never takes focus and nothing in it moves by itself, so it costs nothing while it
//! stands still.

use super::panel::{floating_panel, set_on_top};
use super::text_scale::{scaled, text_scale};
use super::to_appkit;
use crate::Rect;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSAccessibility, NSAttributedStringNSStringDrawing, NSBezierPath, NSColor, NSEvent, NSFont,
    NSFontAttributeName, NSFontWeightRegular, NSFontWeightSemibold, NSForegroundColorAttributeName,
    NSLineCapStyle, NSPanel, NSShadow, NSShadowAttributeName, NSView,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

/// The original's measures, for a coin of 26 points.
const COIN: f64 = 26.0;
const GAP: f64 = 10.0;
const PAD: f64 = 6.0;
const READOUT: f64 = 44.0;
const READOUT_GAP: f64 = 6.0;
/// Radius and thickness, the outer ring first.
const RINGS: [(f64, f64); 2] = [(11.0, 3.0), (6.8, 2.6)];
/// What is left in the middle, with one ring and with two.
const PLATES: [f64; 2] = [7.9, 5.3];

/// Red, green, blue and opacity.
pub type RingPaint = ([u8; 3], f64);

#[derive(Clone, Debug, PartialEq)]
pub struct RingArc {
    pub bed: RingPaint,
    pub dashed: bool,
    /// The share of the circle, from 0 to 1, clockwise from the top.
    pub fill: Option<(f64, RingPaint)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RingCoin {
    /// A letter or two in the middle.
    pub mark: String,
    /// The outer one first; one or two.
    pub arcs: Vec<RingArc>,
    pub number: String,
    pub note: String,
    pub foot: Option<String>,
    pub faded: bool,
}

struct Ivars {
    on_click: Box<dyn Fn()>,
    /// The coins, and whether they are at the pet's left.
    shown: RefCell<(Vec<RingCoin>, bool)>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdQuotaRingView"]
    #[ivars = Ivars]
    struct RingView;

    impl RingView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            (self.ivars().on_click)();
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let (coins, left) = &*self.ivars().shown.borrow();
            let scale = text_scale();
            for (index, coin) in coins.iter().enumerate() {
                let top = (PAD + index as f64 * (COIN + GAP)) * scale;
                draw_coin(coin, *left, top, self.frame().size.width, scale);
            }
        }
    }
);

fn colour(([r, g, b], alpha): RingPaint, fade: f64) -> Retained<NSColor> {
    let part = |n: u8| f64::from(n) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(r), part(g), part(b), alpha * fade)
}

fn draw_coin(coin: &RingCoin, left: bool, top: f64, width: f64, scale: f64) {
    let fade = if coin.faded { 0.72 } else { 1.0 };
    let side = COIN * scale;
    let x = if left {
        width - PAD * scale - side
    } else {
        PAD * scale
    };
    let centre = NSPoint::new(x + side / 2.0, top + side / 2.0);
    for (arc, (radius, thickness)) in coin.arcs.iter().zip(RINGS) {
        draw_arc(arc, centre, radius * scale, thickness * scale, fade);
    }
    let plate = PLATES[usize::from(coin.arcs.len() > 1)] * scale;
    colour(([246, 246, 248], 0.92), fade).setFill();
    NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
        NSPoint::new(centre.x - plate, centre.y - plate),
        NSSize::new(plate * 2.0, plate * 2.0),
    ))
    .fill();
    let mark = text(
        &coin.mark,
        plate * 1.15 / text_scale(),
        true,
        ([39, 39, 42], fade),
        false,
    );
    let size = mark.size();
    mark.drawAtPoint(NSPoint::new(
        centre.x - size.width / 2.0,
        centre.y - size.height / 2.0,
    ));

    let room = READOUT * scale;
    let mut lines = vec![
        text(&coin.number, 11.0, true, ([255; 3], fade), true),
        text(&coin.note, 8.5, false, ([255; 3], 0.74 * fade), true),
    ];
    if let Some(foot) = &coin.foot {
        lines.push(fitting(foot, room, ([255; 3], 0.6 * fade)));
    }
    // The room a line takes, tighter than the font's own.
    let tall = |line: &NSAttributedString| line.size().height * 0.86;
    let total: f64 = lines.iter().map(|line| tall(line)).sum();
    let mut y = top + (side - total) / 2.0;
    for line in &lines {
        let size = line.size();
        let gap = (PAD + COIN + READOUT_GAP) * scale;
        let x = if left { width - gap - size.width } else { gap };
        line.drawAtPoint(NSPoint::new(x, y));
        y += tall(line);
    }
}

fn draw_arc(arc: &RingArc, centre: NSPoint, radius: f64, thickness: f64, fade: f64) {
    let ring = |share: f64| {
        let path = NSBezierPath::bezierPath();
        // From the top, clockwise on screen: the view is flipped.
        path.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle(
            centre,
            radius,
            -90.0,
            -90.0 + 360.0 * share,
        );
        path.setLineWidth(thickness);
        path
    };
    let bed = ring(1.0);
    if arc.dashed {
        let dashes = [1.5, 2.0];
        // SAFETY: the pattern has the length given and is copied.
        unsafe { bed.setLineDash_count_phase(dashes.as_ptr(), dashes.len() as isize, 0.0) };
    }
    colour(arc.bed, fade).setStroke();
    bed.stroke();
    if let Some((share, paint)) = arc.fill.filter(|(share, _)| *share > 0.0) {
        let fill = ring(share.min(1.0));
        fill.setLineCapStyle(NSLineCapStyle::Round);
        colour(paint, fade).setStroke();
        fill.stroke();
    }
}

/// `halo` keeps the letters readable over any desktop.
fn text(
    text: &str,
    size: f64,
    strong: bool,
    paint: RingPaint,
    halo: bool,
) -> Retained<NSAttributedString> {
    // SAFETY: constants of AppKit.
    let weight = unsafe {
        if strong {
            NSFontWeightSemibold
        } else {
            NSFontWeightRegular
        }
    };
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(scaled(size), weight);
    let ink = colour(paint, 1.0);
    let shadow = NSShadow::new();
    if halo {
        shadow.setShadowColor(Some(&colour(([0; 3], 0.85), paint.1)));
        shadow.setShadowBlurRadius(2.0);
        shadow.setShadowOffset(NSSize::new(0.0, -1.0));
    }
    // SAFETY: each attribute has the kind of value AppKit documents for it.
    unsafe {
        let values: [&AnyObject; 3] = [&font, &ink, &shadow];
        let attributes = NSDictionary::from_slices(
            &[
                NSFontAttributeName,
                NSForegroundColorAttributeName,
                NSShadowAttributeName,
            ],
            &values,
        );
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attributes),
        )
    }
}

/// As much of a name as the room takes.
fn fitting(name: &str, room: f64, paint: RingPaint) -> Retained<NSAttributedString> {
    let whole = text(name, 6.5, false, paint, true);
    if whole.size().width <= room {
        return whole;
    }
    let mut kept: Vec<char> = name.chars().take(64).collect();
    loop {
        kept.pop();
        let short: String = kept.iter().chain(['…'].iter()).collect();
        let line = text(&short, 6.5, false, paint, true);
        if kept.is_empty() || line.size().width <= room {
            return line;
        }
    }
}

pub struct QuotaRing {
    panel: Retained<NSPanel>,
    view: Retained<RingView>,
}

impl QuotaRing {
    /// Made hidden.
    pub fn new(mtm: MainThreadMarker, on_click: impl Fn() + 'static) -> Self {
        let panel = floating_panel(mtm, Rect::default());
        panel.setIgnoresMouseEvents(false);
        panel.setAllowsToolTipsWhenApplicationIsInactive(true);
        let this = RingView::alloc(mtm).set_ivars(Ivars {
            on_click: Box::new(on_click),
            shown: RefCell::default(),
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<RingView> =
            unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        panel.setContentView(Some(&view));
        Self { panel, view }
    }

    /// `left` says the coins stand at the pet's left, with the numbers away from it.
    pub fn show(&self, coins: &[RingCoin], frame: Rect, left: bool, tooltip: &str) {
        let place = to_appkit(frame, self.view.mtm());
        let resized = self.panel.frame().size != place.size;
        if self.panel.frame() != place {
            self.panel.setFrame_display(place, true);
        }
        let new = (coins.to_vec(), left);
        if resized || *self.view.ivars().shown.borrow() != new {
            self.view.ivars().shown.replace(new);
            self.view.setNeedsDisplay(true);
        }
        let tooltip = NSString::from_str(tooltip);
        if self.view.toolTip().as_deref() != Some(&*tooltip) {
            self.view.setToolTip(Some(&tooltip));
            self.view.setAccessibilityLabel(Some(&tooltip));
        }
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
        }
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    pub fn set_on_top(&self, on_top: bool) {
        set_on_top(&self.panel, on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }
}

impl Drop for QuotaRing {
    fn drop(&mut self) {
        self.panel.close();
    }
}
