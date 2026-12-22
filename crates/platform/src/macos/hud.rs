//! The session HUD under the pet, and the attention badge beside it.
//!
//! Both are non-activating panels that never become key. Nothing in them moves by itself, so
//! they cost nothing while they stand still.

use super::bubble::label;
use super::garden::{enter, paint};
use super::panel::{floating_panel, set_on_top};
use super::text_scale::{scaled, text_scale};
use super::{system_is_dark, to_appkit};
pub use crate::HudClick;
use crate::Rect;
use crate::garden::garden;
use clawd_core::hud::{Attention, Badge, Label, ROW_HEIGHT, Row, Tone};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSEvent, NSFont, NSFontWeight, NSFontWeightHeavy, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSImage, NSImageScaling, NSImageView, NSPanel,
    NSTextField, NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};

const RADIUS: f64 = 12.0;
const LEFT: f64 = 10.0;
/// Room for the pin.
const RIGHT: f64 = 28.0;
const GAP: f64 = 6.0;
const LABEL_GAP: f64 = 5.0;
const LABEL_PADDING: [f64; 2] = [5.0, 2.0];
const DOT: f64 = 8.0;
const ICON: f64 = 11.0;
const LEAST_TIME: f64 = 20.0;
const PIN: f64 = 16.0;
/// The most of a row the labels take, unless they need more to be whole.
const LABELS_SHARE: f64 = 0.58;

/// Red, green, blue and opacity.
type Colour = (u8, u8, u8, f64);

fn colour((r, g, b, alpha): Colour) -> Retained<NSColor> {
    let part = |n: u8| f64::from(n) / 255.0;
    NSColor::colorWithSRGBRed_green_blue_alpha(part(r), part(g), part(b), alpha)
}

/// One colour on light, another on dark.
fn pick(dark: bool, on_light: Colour, on_dark: Colour) -> Retained<NSColor> {
    colour(if dark { on_dark } else { on_light })
}

fn text_colour(dark: bool) -> Retained<NSColor> {
    paint(garden(dark).ink)
}

fn muted_colour(dark: bool) -> Retained<NSColor> {
    paint(garden(dark).muted)
}

pub(super) fn dot_colour(badge: Badge, dark: bool) -> Retained<NSColor> {
    match badge {
        Badge::Running => colour((22, 163, 74, 1.0)),
        Badge::Done => pick(dark, (37, 99, 235, 1.0), (96, 165, 250, 1.0)),
        Badge::Interrupted => colour((217, 119, 6, 1.0)),
        Badge::Idle => pick(dark, (156, 163, 175, 1.0), (113, 113, 122, 1.0)),
    }
}

/// The letters and what is behind them.
fn tone_colours(tone: Tone, dark: bool) -> [Retained<NSColor>; 2] {
    let (behind, light, on_dark) = match tone {
        Tone::Thinking => ((99, 102, 241), (99, 102, 241), (129, 140, 248)),
        Tone::Working => ((22, 163, 74), (22, 163, 74), (74, 222, 128)),
        Tone::Juggling | Tone::Waiting | Tone::Warm => {
            ((245, 158, 11), (180, 83, 9), (251, 191, 36))
        }
        Tone::Worktree | Tone::Done => ((59, 130, 246), (37, 99, 235), (96, 165, 250)),
        Tone::Interrupted | Tone::Hot => ((239, 68, 68), (220, 38, 38), (248, 113, 113)),
        Tone::Sweeping | Tone::Idle | Tone::Neutral => {
            ((107, 114, 128), (82, 82, 91), (161, 161, 170))
        }
    };
    let (r, g, b) = if dark { on_dark } else { light };
    let (br, bg, bb) = behind;
    let alpha = if dark { 0.2 } else { 0.13 };
    [colour((r, g, b, 1.0)), colour((br, bg, bb, alpha))]
}

fn font(size: f64, weight: NSFontWeight) -> Retained<NSFont> {
    // The digits do not jump as they count.
    NSFont::monospacedDigitSystemFontOfSize_weight(scaled(size), weight)
}

fn weights() -> [NSFontWeight; 4] {
    // SAFETY: constants of AppKit.
    unsafe {
        [
            NSFontWeightRegular,
            NSFontWeightMedium,
            NSFontWeightSemibold,
            NSFontWeightHeavy,
        ]
    }
}

fn area(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// A rounded area behind something.
struct Patch {
    area: NSRect,
    radius: f64,
    colour: Retained<NSColor>,
}

struct Ivars {
    on_click: Box<dyn Fn(HudClick)>,
    dark: Cell<bool>,
    rows: Cell<usize>,
    patches: RefCell<Vec<Patch>>,
    /// The row under the pointer.
    over: Cell<Option<usize>>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdHudView"]
    #[ivars = Ivars]
    struct HudView;

    impl HudView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        // Clicks on the words are clicks on the row.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: NSPoint) -> *const NSView {
            let inside = self.frame();
            let x = inside.origin.x..inside.origin.x + inside.size.width;
            let y = inside.origin.y..inside.origin.y + inside.size.height;
            if x.contains(&point.x) && y.contains(&point.y) {
                let view: &NSView = self;
                view
            } else {
                std::ptr::null()
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let at = self.convertPoint_fromView(event.locationInWindow(), None);
            if let Some(click) = self.at(at) {
                (self.ivars().on_click)(click);
            }
        }

        // Otherwise the panel would take it, and the release would go elsewhere.
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let at = self.convertPoint_fromView(event.locationInWindow(), None);
            self.set_over(match self.at(at) {
                Some(HudClick::Row(row)) => Some(row),
                _ => None,
            });
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            self.set_over(None);
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }
    }
);

impl HudView {
    fn new(mtm: MainThreadMarker, on_click: Box<dyn Fn(HudClick)>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            on_click,
            dark: Cell::new(false),
            rows: Cell::new(0),
            patches: RefCell::default(),
            over: Cell::new(None),
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let options = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::InVisibleRect;
        let owner: &AnyObject = view.as_ref();
        // SAFETY: the view owns the area, so the owner outlives it.
        let tracking = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                NSRect::ZERO,
                options,
                Some(owner),
                None,
            )
        };
        view.addTrackingArea(&tracking);
        view
    }

    fn at(&self, point: NSPoint) -> Option<HudClick> {
        let size = self.frame().size;
        if point.x < 0.0 || point.x >= size.width || point.y < 0.0 {
            return None;
        }
        if point.x >= size.width - scaled(RIGHT) && point.y < scaled(ROW_HEIGHT) {
            return Some(HudClick::Pin);
        }
        let row = (point.y / scaled(ROW_HEIGHT)) as usize;
        (row < self.ivars().rows.get()).then_some(HudClick::Row(row))
    }

    fn set_over(&self, row: Option<usize>) {
        if self.ivars().over.replace(row) != row {
            self.setNeedsDisplay(true);
        }
    }

    fn draw(&self) {
        let dark = self.ivars().dark.get();
        let size = self.frame().size;
        // The border is half outside its path.
        let edge = area(0.5, 0.5, size.width - 1.0, size.height - 1.0);
        let shape = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            edge,
            scaled(RADIUS),
            scaled(RADIUS),
        );
        paint(garden(dark).panel)
            .colorWithAlphaComponent(0.96)
            .setFill();
        shape.fill();
        if let Some(row) = self.ivars().over.get() {
            let row = area(
                1.0,
                1.0 + row as f64 * scaled(ROW_HEIGHT),
                size.width - 2.0,
                scaled(ROW_HEIGHT),
            );
            pick(dark, (0, 0, 0, 0.06), (255, 255, 255, 0.08)).setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                row,
                scaled(RADIUS) - 1.0,
                scaled(RADIUS) - 1.0,
            )
            .fill();
        }
        for patch in self.ivars().patches.borrow().iter() {
            patch.colour.setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                patch.area,
                patch.radius,
                patch.radius,
            )
            .fill();
        }
        paint(garden(dark).soft).setStroke();
        shape.stroke();
    }

    /// Text in the middle of a row's height. Returns its width when it is whole.
    fn text(&self, words: &str, font: &NSFont, colour: &NSColor) -> (Retained<NSTextField>, f64) {
        let text = label(self.mtm(), words, font, false);
        text.setTextColor(Some(colour));
        let width = text.fittingSize().width.ceil();
        self.addSubview(&text);
        (text, width)
    }

    fn put(&self, text: &NSTextField, x: f64, row_top: f64, width: f64) {
        let height = text.fittingSize().height;
        text.setFrame(area(
            x,
            row_top + (scaled(ROW_HEIGHT) - height) / 2.0,
            width,
            height,
        ));
    }

    fn icon(&self, name: &str, colour: &NSColor, x: f64, y: f64) {
        let name = NSString::from_str(name);
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None);
        let Some(image) = image else { return };
        let icon = NSImageView::imageViewWithImage(&image, self.mtm());
        icon.setContentTintColor(Some(colour));
        icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        icon.setFrame(area(x, y, scaled(ICON), scaled(ICON)));
        self.addSubview(&icon);
    }

    fn patch(&self, area: NSRect, radius: f64, colour: Retained<NSColor>) {
        self.ivars().patches.borrow_mut().push(Patch {
            area,
            radius,
            colour,
        });
    }

    fn fill(&self, rows: &[Row], width: f64, pinned: bool, pin_tooltip: &str) {
        let dark = system_is_dark();
        self.ivars().dark.set(dark);
        self.ivars().rows.set(rows.len());
        self.ivars().patches.borrow_mut().clear();
        for old in self.subviews() {
            old.removeFromSuperview();
        }
        self.removeAllToolTips();
        for (index, row) in rows.iter().enumerate() {
            self.fill_row(row, 1.0 + index as f64 * scaled(ROW_HEIGHT), width, dark);
        }
        let colour = if pinned {
            paint(garden(dark).accent)
        } else {
            muted_colour(dark)
        };
        let name = if pinned { "pin.fill" } else { "pin" };
        let inset = (scaled(PIN) - scaled(ICON)) / 2.0;
        let (x, y) = (
            width - 5.0 - scaled(PIN),
            1.0 + (scaled(ROW_HEIGHT) - scaled(PIN)) / 2.0,
        );
        self.icon(name, &colour, x + inset, y + inset);
        self.tooltip(area(x, y, scaled(PIN), scaled(PIN)), pin_tooltip);
        self.setNeedsDisplay(true);
    }

    fn fill_row(&self, row: &Row, top: f64, width: f64, dark: bool) {
        let [regular, medium, semibold, _] = weights();
        let mut left = scaled(LEFT);
        if let Some(badge) = row.dot {
            let dot = area(
                left,
                top + (scaled(ROW_HEIGHT) - scaled(DOT)) / 2.0,
                scaled(DOT),
                scaled(DOT),
            );
            self.patch(dot, scaled(DOT) / 2.0, dot_colour(badge, dark));
            left += scaled(DOT) + scaled(GAP);
        }

        if let Some(percent) = row.plan {
            // A thin line under the row, over a fainter one of its whole length.
            let whole = width - left - scaled(RIGHT);
            let y = top + scaled(ROW_HEIGHT) - 2.0;
            let colour = dot_colour(Badge::Running, dark);
            let faint = colour.colorWithAlphaComponent(0.2);
            self.patch(area(left, y, whole, 2.0), 1.0, faint);
            let done = whole * f64::from(percent.min(100)) / 100.0;
            self.patch(area(left, y, done, 2.0), 1.0, colour);
        }

        // From the right: the time gives way first, the labels never.
        let labels: Vec<_> = [(&row.state, medium), (&row.context, semibold)]
            .into_iter()
            .filter_map(|(label, weight)| Some((label.as_ref()?, weight)))
            .map(|(label, weight): (&Label, _)| {
                let [letters, behind] = tone_colours(label.tone, dark);
                let (text, w) = self.text(&label.text, &font(10.0, weight), &letters);
                (label, text, w, behind)
            })
            .collect();
        let time = (row.elapsed.as_deref())
            .map(|time| self.text(time, &font(12.0, regular), &muted_colour(dark)));
        let mut fixed = if row.bell {
            scaled(ICON) + scaled(LABEL_GAP)
        } else {
            0.0
        };
        for (_, _, w, _) in &labels {
            fixed += w + 2.0 * scaled(LABEL_PADDING[0]) + scaled(LABEL_GAP);
        }
        let end = width - scaled(RIGHT);
        let whole = time.as_ref().map_or(0.0, |(_, w)| *w);
        let mut for_time = whole.min((width * LABELS_SHARE - fixed).max(0.0));
        // Too little of it to read.
        if for_time < whole && for_time < scaled(LEAST_TIME) {
            for_time = 0.0;
        }
        let mut x = if time.is_some() {
            end - fixed - for_time
        } else {
            end - (fixed - scaled(LABEL_GAP)).max(0.0)
        };
        let room = (x - scaled(GAP) - left).max(0.0);

        if row.bell {
            let y = top + (scaled(ROW_HEIGHT) - scaled(ICON)) / 2.0;
            self.icon("bell.fill", &dot_colour(Badge::Done, dark), x, y);
            x += scaled(ICON) + scaled(LABEL_GAP);
        }
        for (label, text, w, behind) in labels {
            let [across, down] = LABEL_PADDING.map(scaled);
            let height = text.fittingSize().height + 2.0 * down - 2.0;
            let chip = area(
                x,
                top + (scaled(ROW_HEIGHT) - height) / 2.0,
                w + 2.0 * across,
                height,
            );
            self.patch(chip, 3.0, behind);
            self.put(&text, x + across, top, w);
            self.tooltip(chip, &label.tooltip);
            x += w + 2.0 * across + scaled(LABEL_GAP);
        }
        if let Some((time, _)) = time {
            if for_time > 0.0 {
                self.put(&time, x, top, for_time);
            } else {
                time.removeFromSuperview();
            }
        }

        let (weight, colour) = match row.session {
            Some(_) => (semibold, text_colour(dark)),
            None => (medium, muted_colour(dark)),
        };
        let (title, _) = self.text(&row.title, &font(12.0, weight), &colour);
        self.put(&title, left, top, room);
        self.tooltip(area(left, top, room, scaled(ROW_HEIGHT)), &row.tooltip);
    }

    fn tooltip(&self, area: NSRect, text: &str) {
        if text.is_empty() {
            return;
        }
        // On a view of its own, which keeps the words alive.
        let place = NSView::initWithFrame(NSView::alloc(self.mtm()), area);
        place.setToolTip(Some(&NSString::from_str(text)));
        self.addSubview(&place);
    }
}

/// What is on the HUD: nothing is built again while it stays the same.
#[derive(Clone, PartialEq)]
struct Content {
    rows: Vec<Row>,
    width: f64,
    pinned: bool,
    pin_tooltip: String,
    dark: bool,
    scale: f64,
}

pub struct Hud {
    panel: Retained<NSPanel>,
    view: Retained<HudView>,
    content: RefCell<Option<Content>>,
}

impl Hud {
    /// Made hidden and empty.
    pub fn new(mtm: MainThreadMarker, on_click: impl Fn(HudClick) + 'static) -> Self {
        let panel = floating_panel(mtm, Rect::default());
        panel.setIgnoresMouseEvents(false);
        panel.setAcceptsMouseMovedEvents(true);
        panel.setHasShadow(true);
        panel.setAllowsToolTipsWhenApplicationIsInactive(true);
        let view = HudView::new(mtm, Box::new(on_click));
        panel.setContentView(Some(&view));
        Self {
            panel,
            view,
            content: RefCell::default(),
        }
    }

    /// These rows, at this place in top-left coordinates, without taking the keyboard.
    pub fn show(&self, rows: &[Row], frame: Rect, pinned: bool, pin_tooltip: &str) {
        let content = Content {
            rows: rows.to_vec(),
            width: frame.w,
            pinned,
            pin_tooltip: pin_tooltip.into(),
            dark: system_is_dark(),
            scale: text_scale(),
        };
        let changed = self.content.borrow().as_ref() != Some(&content);
        self.move_to(frame);
        if changed {
            self.view.fill(rows, frame.w, pinned, pin_tooltip);
            self.panel.invalidateShadow();
            self.content.replace(Some(content));
        }
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
            enter(&self.panel);
        }
    }

    /// To another place, as it is.
    pub fn move_to(&self, frame: Rect) {
        let frame = to_appkit(frame, self.view.mtm());
        if self.panel.frame() != frame {
            self.panel.setFrame_display(frame, true);
        }
    }

    pub fn hide(&self) {
        self.view.set_over(None);
        self.panel.orderOut(None);
    }

    pub fn set_on_top(&self, on_top: bool) {
        set_on_top(&self.panel, on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }

    pub fn is_key(&self) -> bool {
        self.panel.isKeyWindow()
    }
}

impl Drop for Hud {
    fn drop(&mut self) {
        self.panel.close();
    }
}

struct BadgeIvars {
    on_click: Box<dyn Fn()>,
    kind: Cell<Option<(Attention, bool)>>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdAttentionView"]
    #[ivars = BadgeIvars]
    struct BadgeView;

    impl BadgeView {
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
            let Some((kind, dark)) = self.ivars().kind.get() else {
                return;
            };
            let size = self.frame().size;
            let circle = area(0.5, 0.5, size.width - 1.0, size.height - 1.0);
            let circle = NSBezierPath::bezierPathWithOvalInRect(circle);
            match kind {
                Attention::Waiting => pick(dark, (180, 83, 9, 1.0), (251, 191, 36, 1.0)),
                Attention::Done => pick(dark, (29, 78, 216, 1.0), (147, 197, 253, 1.0)),
            }
            .setFill();
            circle.fill();
            colour((0, 0, 0, 0.35)).setStroke();
            circle.stroke();
        }
    }
);

/// `!` for a session that waits for the owner, `✓` for one that ended unseen.
pub struct AttentionBadge {
    panel: Retained<NSPanel>,
    view: Retained<BadgeView>,
    mark: Retained<NSTextField>,
}

impl AttentionBadge {
    /// Made hidden.
    pub fn new(mtm: MainThreadMarker, on_click: impl Fn() + 'static) -> Self {
        let panel = floating_panel(mtm, Rect::default());
        panel.setIgnoresMouseEvents(false);
        panel.setAllowsToolTipsWhenApplicationIsInactive(true);
        let this = BadgeView::alloc(mtm).set_ivars(BadgeIvars {
            on_click: Box::new(on_click),
            kind: Cell::new(None),
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<BadgeView> =
            unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let [.., heavy] = weights();
        let mark = label(
            mtm,
            "",
            &NSFont::systemFontOfSize_weight(13.0, heavy),
            false,
        );
        view.addSubview(&mark);
        panel.setContentView(Some(&view));
        Self { panel, view, mark }
    }

    pub fn show(&self, kind: Attention, frame: Rect, tooltip: &str) {
        let place = to_appkit(frame, self.view.mtm());
        if self.panel.frame() != place {
            self.panel.setFrame_display(place, true);
        }
        let dark = system_is_dark();
        if self.view.ivars().kind.replace(Some((kind, dark))) != Some((kind, dark)) {
            self.mark.setStringValue(&NSString::from_str(match kind {
                Attention::Waiting => "!",
                Attention::Done => "✓",
            }));
            let letters = pick(dark, (255, 255, 255, 1.0), (24, 24, 27, 1.0));
            self.mark.setTextColor(Some(&letters));
            let size = self.mark.fittingSize();
            let (x, y) = ((frame.w - size.width) / 2.0, (frame.h - size.height) / 2.0);
            self.mark.setFrame(area(x, y, size.width, size.height));
            self.view.setToolTip(Some(&NSString::from_str(tooltip)));
            self.view.setNeedsDisplay(true);
        }
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
            enter(&self.panel);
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

impl Drop for AttentionBadge {
    fn drop(&mut self) {
        self.panel.close();
    }
}
