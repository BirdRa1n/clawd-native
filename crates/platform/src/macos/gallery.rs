//! The pets of a list side by side, each moving in its place, one of them picked. It scrolls to
//! the sides, and only what is in sight has its drawing loaded.

use super::garden::{PetView, Weight, rounded, shade, words_with, write};
use crate::Thumb;
use crate::screens::{TILE, TILE_BODY, TILE_FEET, TILE_GAP, TILE_NAME};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBezierPath, NSButton, NSButtonType, NSClipView, NSControlStateValueOff,
    NSControlStateValueOn, NSEvent, NSEventPhase, NSScrollView, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, OnceCell, RefCell};

/// Under the pets when they do not all fit, for the bar that scrolls them.
const BAR: f64 = 16.0;
const RADIUS: f64 = 14.0;

fn area(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub(super) struct TileIvars {
    at: usize,
    thumb: RefCell<Thumb>,
    /// What is loaded of its portrait, while it is in sight.
    pet: RefCell<Option<Retained<PetView>>>,
    scale: f64,
}

define_class!(
    // SAFETY: NSButton has no subclassing requirements beyond its initializers, which are
    // inherited, and the type has no `Drop`.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPetTile"]
    #[ivars = TileIvars]
    pub(super) struct Tile;

    impl Tile {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(focusRingMaskBounds))]
        fn focus_ring_mask_bounds(&self) -> NSRect {
            self.bounds()
        }

        #[unsafe(method(drawFocusRingMask))]
        fn draw_focus_ring_mask(&self) {
            shape(self.bounds(), 0.0).fill();
        }

        // The keyboard may go to one out of sight.
        #[unsafe(method(becomeFirstResponder))]
        fn become_first_responder(&self) -> bool {
            self.scrollRectToVisible(self.bounds());
            // SAFETY: NSButton's own method.
            unsafe { msg_send![super(self), becomeFirstResponder] }
        }
    }
);

fn shape(bounds: NSRect, inset: f64) -> Retained<NSBezierPath> {
    let NSSize { width, height } = bounds.size;
    let inside = area(inset, inset, width - 2.0 * inset, height - 2.0 * inset);
    let radius = RADIUS - inset;
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(inside, radius, radius)
}

impl Tile {
    fn new(mtm: MainThreadMarker, at: usize, thumb: &Thumb, scale: f64) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(TileIvars {
            at,
            thumb: RefCell::new(thumb.clone()),
            pet: RefCell::default(),
            scale,
        });
        // SAFETY: the designated initializer, inherited from NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.setButtonType(NSButtonType::Radio);
        this.setBordered(false);
        let name = NSString::from_str(&thumb.name);
        this.setTitle(&name);
        // The whole name, when it does not fit.
        this.setToolTip(Some(&name));
        // Some drawings are much larger than the body of their pet.
        this.setClipsToBounds(true);
        this
    }

    /// Its place in the list.
    pub fn at(&self) -> usize {
        self.ivars().at
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let on = self.state() == NSControlStateValueOn;
        shade(|g| g.soft).setFill();
        shape(bounds, 0.0).fill();
        if self.isHighlighted() {
            shade(|g| g.ink).colorWithAlphaComponent(0.1).setFill();
            shape(bounds, 0.0).fill();
        }
        if on {
            shade(|g| g.accent).colorWithAlphaComponent(0.16).setFill();
            shape(bounds, 0.0).fill();
            shade(|g| g.accent).setStroke();
            let edge = shape(bounds, 1.25);
            edge.setLineWidth(2.5);
            edge.stroke();
        }
        let ivars = self.ivars();
        let faded = if self.isEnabled() { 1.0 } else { 0.45 };
        let ink = shade(|g| g.ink).colorWithAlphaComponent(faded);
        let weight = if on { Weight::Bold } else { Weight::Semibold };
        let words = words_with(Some(&rounded(12.0 * ivars.scale, weight)), &ink, false);
        let NSSize { width, height } = bounds.size;
        let tall = TILE_NAME * ivars.scale;
        let line = area(8.0, height - tall - 5.0, width - 16.0, tall);
        write(&self.title(), &words, line);
        if ivars.thumb.borrow().waits {
            let muted = shade(|g| g.muted);
            let dots = words_with(Some(&rounded(20.0, Weight::Bold)), &muted, false);
            let over = area(0.0, 0.0, width, TILE_FEET);
            write(&NSString::from_str("…"), &dots, over);
        }
    }

    fn set_thumb(&self, thumb: &Thumb) {
        if *self.ivars().thumb.borrow() == *thumb {
            return;
        }
        self.ivars().thumb.replace(thumb.clone());
        self.let_go();
        self.redraw();
    }

    fn redraw(&self) {
        let view: &NSView = self;
        view.setNeedsDisplay(true);
    }

    fn let_go(&self) {
        if let Some(pet) = self.ivars().pet.take() {
            pet.removeFromSuperview();
        }
    }

    /// The drawing is there only while it can be seen.
    fn show_pet(&self, in_sight: bool) {
        if !in_sight {
            return self.let_go();
        }
        if self.ivars().pet.borrow().is_some() {
            return;
        }
        let thumb = self.ivars().thumb.borrow();
        let Some(portrait) = &thumb.pet else { return };
        let feet = [self.bounds().size.width / 2.0, TILE_FEET];
        let body = portrait.body_in(TILE_BODY);
        if let Some(pet) = PetView::standing(self.mtm(), portrait, body, feet) {
            self.addSubview(&pet);
            self.ivars().pet.replace(Some(pet));
        }
    }
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPetStrip"]
    struct Strip;

    impl Strip {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

#[derive(Default)]
pub(super) struct Ivars {
    tiles: OnceCell<Vec<Retained<Tile>>>,
    picked: Cell<usize>,
    /// It was given a size, and shows the one picked.
    placed: Cell<bool>,
    /// The fingers on the trackpad go to the sides; the page takes the rest.
    sideways: Cell<bool>,
    decided: Cell<bool>,
}

define_class!(
    // SAFETY: NSScrollView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSScrollView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPetGallery"]
    #[ivars = Ivars]
    pub(super) struct GalleryView;

    impl GalleryView {
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            if self.goes_sideways(event) {
                // SAFETY: NSScrollView's own method, with the event it was given.
                unsafe { msg_send![super(self), scrollWheel: event] }
                return;
            }
            // SAFETY: the view around it, alive while this one is in it.
            if let Some(page) = unsafe { self.nextResponder() } {
                page.scrollWheel(event);
            }
        }

        #[unsafe(method(reflectScrolledClipView:))]
        fn reflect_scrolled(&self, clip: &NSClipView) {
            // SAFETY: NSScrollView's own method, with what it was given.
            let _: () = unsafe { msg_send![super(self), reflectScrolledClipView: clip] };
            self.fill();
        }
    }
);

impl GalleryView {
    /// `wire` gives each its action.
    pub fn new(
        mtm: MainThreadMarker,
        thumbs: &[Thumb],
        scale: f64,
        wire: impl Fn(&Tile),
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        // SAFETY: the designated initializer, inherited from NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.setDrawsBackground(false);
        this.setHasHorizontalScroller(true);
        this.setAutohidesScrollers(true);
        // SAFETY: the designated initializer of NSView.
        let strip: Retained<Strip> =
            unsafe { msg_send![Strip::alloc(mtm), initWithFrame: NSRect::ZERO] };
        let made = thumbs.iter().enumerate().map(|(at, thumb)| {
            let tile = Tile::new(mtm, at, thumb, scale);
            let left = at as f64 * (TILE[0] + TILE_GAP);
            tile.setFrame(area(left, 0.0, TILE[0], TILE[1] + TILE_NAME * scale));
            wire(&tile);
            strip.addSubview(&tile);
            tile
        });
        let tiles: Vec<_> = made.collect();
        let wide = tiles.len() as f64 * (TILE[0] + TILE_GAP) - TILE_GAP;
        strip.setFrameSize(NSSize::new(wide.max(0.0), TILE[1] + TILE_NAME * scale));
        let _ = this.ivars().tiles.set(tiles);
        this.setDocumentView(Some(&strip));
        this
    }

    fn tiles(&self) -> &[Retained<Tile>] {
        self.ivars().tiles.get().map_or(&[], Vec::as_slice)
    }

    /// Takes the whole width; returns the height.
    pub fn fit(&self, width: f64) -> f64 {
        let size = (self.documentView()).map_or(NSSize::ZERO, |strip| strip.frame().size);
        let bar = if size.width > width { BAR } else { 0.0 };
        let height = size.height + bar;
        self.setFrameSize(NSSize::new(width, height));
        if !self.ivars().placed.replace(true)
            && let Some(tile) = self.tiles().get(self.picked())
        {
            tile.scrollRectToVisible(tile.bounds());
        }
        self.fill();
        height
    }

    /// Loads what can be seen, and lets go of the rest.
    fn fill(&self) {
        if !self.ivars().placed.get() {
            return;
        }
        let seen = self.contentView().bounds();
        let (from, to) = (seen.origin.x, seen.origin.x + seen.size.width);
        for tile in self.tiles() {
            let own = tile.frame();
            let (left, right) = (own.origin.x, own.origin.x + own.size.width);
            // A little before it comes.
            tile.show_pet(right > from - TILE_GAP && left < to + TILE_GAP);
        }
    }

    pub fn picked(&self) -> usize {
        self.ivars().picked.get()
    }

    pub fn pick(&self, picked: usize) {
        self.ivars().picked.set(picked);
        for (at, tile) in self.tiles().iter().enumerate() {
            tile.setState(if at == picked {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            tile.redraw();
        }
    }

    /// The same pets, some of which may have become ready.
    pub fn update(&self, thumbs: &[Thumb], enabled: bool) {
        for (tile, thumb) in self.tiles().iter().zip(thumbs) {
            tile.set_thumb(thumb);
            tile.setEnabled(enabled);
        }
        self.fill();
    }

    pub fn tile(&self, at: usize) -> Option<&Retained<Tile>> {
        self.tiles().get(at)
    }

    /// How many drawings are loaded, for tests.
    pub fn loaded(&self) -> usize {
        let loaded = |tile: &&Retained<Tile>| tile.ivars().pet.borrow().is_some();
        self.tiles().iter().filter(loaded).count()
    }

    /// How far it is scrolled.
    pub fn offset(&self) -> f64 {
        self.contentView().bounds().origin.x
    }

    pub fn scroll_to(&self, offset: f64) {
        let clip = self.contentView();
        let hidden = (self.documentView()).map_or(0.0, |strip| strip.frame().size.width)
            - clip.bounds().size.width;
        clip.scrollToPoint(NSPoint::new(offset.clamp(0.0, hidden.max(0.0)), 0.0));
        self.reflectScrolledClipView(&clip);
    }

    /// Decided once for each time the fingers come down, and for each turn of a wheel.
    fn goes_sideways(&self, event: &NSEvent) -> bool {
        let Ivars {
            sideways, decided, ..
        } = self.ivars();
        let phase = event.phase();
        let is_wheel = phase == NSEventPhase::None && event.momentumPhase() == NSEventPhase::None;
        if is_wheel || phase.intersects(NSEventPhase::Began | NSEventPhase::MayBegin) {
            decided.set(false);
        }
        let (x, y) = (event.scrollingDeltaX().abs(), event.scrollingDeltaY().abs());
        if !decided.get() && x != y {
            sideways.set(x > y);
            decided.set(true);
        }
        sideways.get()
    }
}
