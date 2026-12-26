//! The Settings window: a sidebar of tabs beside a scrolling column of sections, and the guide:
//! the same column between a landscape and the buttons that lead on. Both use the system's own
//! controls, so VoiceOver, the keyboard, input methods and light and dark come
//! with them. It draws the [`Page`] it is given and reports what the owner does; it knows no
//! setting by name.
//!
//! The window never keeps a change by itself: after each event the caller gives the page
//! again, with what is really saved, and a refused change goes back.

use super::app::come_forward;
use super::bubble::label;
use super::gallery::{GalleryView, Tile};
use super::garden::{
    Landscape, Look, PetView, Pill, SPROUT, Sprout, Weight, draw_pill, pill_size, plate, rounded,
    shade,
};
use super::hot_keys::accelerator_of;
use super::motion::{layer_of, rise, slide};
use super::squares::SquaresView;
use super::{from_appkit, to_appkit};
use crate::screens::{FOLD_INDENT, page_shape as shape, read_number, written};
pub use crate::{Change, Fold, Input, Page, PageRow, PageSection, SettingsEvent};
use crate::{Motion, Portrait, Rect, Scene, motion};
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class,
    msg_send, sel,
};
use objc2_app_kit::{NSAccessibility, NSControlTextEditingDelegate};
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSBackingStoreType, NSBox, NSButton, NSColor,
    NSControl, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventType, NSFont,
    NSImage, NSImageView, NSLineBreakMode, NSPopUpButton, NSResponder, NSScrollView,
    NSSecureTextField, NSSegmentSwitchTracking, NSSegmentedControl, NSSlider, NSSwitch,
    NSTableCellView, NSTableColumn, NSTableRowView, NSTableView, NSTableViewDataSource,
    NSTableViewDelegate, NSTableViewStyle, NSTextField, NSView, NSWindow, NSWindowDelegate,
    NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{
    NSArray, NSData, NSIndexSet, NSInteger, NSNotification, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::{Cell, OnceCell, RefCell};

const SIZE: [f64; 2] = [850.0, 600.0];
const MIN_SIZE: [f64; 2] = [640.0, 400.0];
const SIDEBAR: f64 = 224.0;
/// Room for the window's own buttons over the list of tabs.
const ABOVE_TABS: f64 = 46.0;
/// The hills under the list of tabs, and the body of the pet on them.
const HILLS: f64 = 92.0;
const SIDE_BODY: f64 = 44.0;
const GUIDE_SIZE: [f64; 2] = [760.0, 660.0];
const GUIDE_MIN: [f64; 2] = [640.0, 520.0];
/// The landscape over a page of the guide, when it is tall and when it is not, and the pet.
const SCENE: [f64; 2] = [320.0, 220.0];
const SCENE_BODY: [f64; 2] = [94.0, 76.0];
const STEPS: f64 = 68.0;
/// The column of sections never gets wider than this.
const COLUMN: f64 = 680.0;
const MARGIN: f64 = 24.0;
const PADDING: f64 = 12.0;
const GAP: f64 = 16.0;
const TAB_HEIGHT: f64 = 32.0;

enum Widget {
    Switch(Retained<NSSwitch>),
    Choice(Retained<NSPopUpButton>),
    /// A few short options, all in sight.
    Segments(Retained<NSSegmentedControl>),
    Gallery(Retained<GalleryView>),
    Slider(Retained<NSSlider>, Retained<NSTextField>),
    Number(Retained<NSTextField>, Retained<NSTextField>),
    Shortcut(Retained<ShortcutButton>),
    Text(Retained<NSTextField>),
    Secret(Retained<NSSecureTextField>, Option<Retained<NSButton>>),
    Button(Retained<NSButton>),
    Words,
}

struct RowView {
    row: PageRow,
    label: Option<Retained<NSTextField>>,
    description: Option<Retained<NSTextField>>,
    /// The arrow that opens and closes the rows that are part of it.
    fold: Option<Retained<NSButton>>,
    /// The control, or what holds its parts.
    control: Retained<NSView>,
    widget: Widget,
}

struct SectionView {
    title: Option<Retained<NSTextField>>,
    card: Retained<NSBox>,
    lines: Vec<Retained<NSBox>>,
    /// How many of the rows are its own.
    rows: usize,
}

#[derive(Default)]
struct Built {
    page: Page,
    heading: Vec<Retained<NSTextField>>,
    sections: Vec<SectionView>,
    rows: Vec<RowView>,
}

struct ColumnIvars {
    built: RefCell<Built>,
    laid_out_for: Cell<f64>,
    height: Cell<f64>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdSettingsColumn"]
    #[ivars = ColumnIvars]
    struct Column;

    impl Column {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            if size.width != self.ivars().laid_out_for.get() {
                self.lay_out(size.width);
            }
            let size = NSSize::new(size.width, self.ivars().height.get());
            // SAFETY: NSView's own method, with the size asked for.
            unsafe { msg_send![super(self), setFrameSize: size] }
        }
    }
);

fn put(view: &NSView, x: f64, y: f64, w: f64, h: f64) {
    view.setFrame(NSRect::new(
        NSPoint::new(x.round(), y.round()),
        NSSize::new(w.round(), h.round()),
    ));
}

/// Words on as many lines as they need; the bubbles' own labels end in `…` instead.
fn wrapped(mtm: MainThreadMarker, text: &str, font: &NSFont) -> Retained<NSTextField> {
    let words = label(mtm, text, font, true);
    words.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    words
}

/// The height of a label that wraps at `width`.
fn height_in(field: &NSTextField, width: f64) -> f64 {
    let room = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, 10_000.0));
    (field.cell()).map_or(0.0, |cell| cell.cellSizeForBounds(room).height.ceil())
}

impl Column {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let column = Self::alloc(mtm).set_ivars(ColumnIvars {
            built: RefCell::default(),
            laid_out_for: Cell::new(-1.0),
            height: Cell::new(0.0),
        });
        // SAFETY: the designated initializer of NSView.
        unsafe { msg_send![super(column), initWithFrame: NSRect::ZERO] }
    }

    fn lay_out(&self, width: f64) {
        self.ivars().laid_out_for.set(width);
        let Ok(built) = self.ivars().built.try_borrow() else {
            return;
        };
        let inner = (width - 2.0 * MARGIN).clamp(200.0, COLUMN);
        let left = ((width - inner) / 2.0).max(MARGIN);
        let mut y = MARGIN / 2.0;
        for line in &built.heading {
            let height = height_in(line, inner);
            put(line, left, y, inner, height);
            y += height + 4.0;
        }
        y += GAP;
        let mut rows = built.rows.iter();
        for section in &built.sections {
            if let Some(title) = &section.title {
                let height = height_in(title, inner);
                put(title, left, y, inner, height);
                y += height + 6.0;
            }
            let top = y;
            for at in 0..section.rows {
                let Some(row) = rows.next() else { break };
                if let Some(line) = at.checked_sub(1).and_then(|at| section.lines.get(at)) {
                    put(line, left + PADDING, y, inner - 2.0 * PADDING, 1.0);
                }
                let inside = built.page.is_part(&row.row) || row.fold.is_some();
                let indent = if inside { FOLD_INDENT } else { 0.0 };
                let (x, wide) = (left + PADDING + indent, inner - 2.0 * PADDING - indent);
                let height = row.lay_out(x, y, wide);
                if let Some(fold) = &row.fold {
                    put(fold, left + PADDING - 4.0, y, 24.0, height);
                }
                y += height;
            }
            put(&section.card, left, top, inner, y - top);
            y += GAP * 1.25;
        }
        self.ivars().height.set(y);
    }
}

impl RowView {
    /// Returns the row's height.
    fn lay_out(&self, x: f64, y: f64, width: f64) -> f64 {
        let control = self.control.frame().size;
        let wide = matches!(
            self.row.input,
            Input::Note(_) | Input::Picture { .. } | Input::Squares(_) | Input::Gallery { .. }
        );
        let Some(label) = &self.label else {
            put(&self.control, x, y + PADDING, control.width, control.height);
            return control.height + 2.0 * PADDING;
        };
        // Words go under the label, controls beside it.
        let beside = !wide && control.width + 160.0 <= width;
        let text_width = if beside {
            width - control.width - GAP
        } else {
            width
        };
        let label_height = height_in(label, text_width);
        let mut text_height = label_height;
        if let Some(description) = &self.description {
            text_height += 2.0 + height_in(description, text_width);
        }
        let height = if beside {
            text_height.max(control.height)
        } else {
            let under = if wide {
                self.fit_words(width)
            } else {
                control.height
            };
            text_height + 6.0 + under
        } + 2.0 * PADDING;
        let mut at = if beside {
            y + (height - text_height) / 2.0
        } else {
            y + PADDING
        };
        put(label, x, at, text_width, label_height);
        at += label_height + 2.0;
        if let Some(description) = &self.description {
            let own = height_in(description, text_width);
            put(description, x, at, text_width, own);
        }
        let control = self.control.frame().size;
        if beside {
            let (left, top) = (
                x + width - control.width,
                y + (height - control.height) / 2.0,
            );
            put(&self.control, left, top, control.width, control.height);
        } else {
            let top = y + height - PADDING - control.height;
            put(&self.control, x, top, control.width, control.height);
        }
        height
    }

    /// Gives words the whole width; returns their height.
    fn fit_words(&self, width: f64) -> f64 {
        if let Some(words) = self.control.downcast_ref::<NSTextField>() {
            let height = height_in(words, width);
            words.setFrameSize(NSSize::new(width, height));
            return height;
        }
        if let Some(squares) = self.control.downcast_ref::<SquaresView>() {
            return squares.fit(width);
        }
        if let Some(gallery) = self.control.downcast_ref::<GalleryView>() {
            return gallery.fit(width);
        }
        self.control.frame().size.height
    }

    /// Shows the row's value and whether it can be changed.
    fn update(&mut self, row: &PageRow) {
        match (&self.widget, &row.input) {
            (Widget::Switch(switch), Input::Switch(on)) => {
                switch.setState(if *on {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
                switch.setEnabled(row.enabled);
            }
            (Widget::Choice(choice), Input::Choice { picked, .. } | Input::Menu { picked, .. }) => {
                choice.selectItemAtIndex(*picked as NSInteger);
                choice.setEnabled(row.enabled);
            }
            (Widget::Segments(choice), Input::Choice { picked, .. }) => {
                choice.setSelectedSegment(*picked as NSInteger);
                choice.setEnabled(row.enabled);
            }
            (Widget::Gallery(gallery), Input::Gallery { options, picked }) => {
                gallery.pick(*picked);
                gallery.update(options, row.enabled);
            }
            (Widget::Slider(slider, words), Input::Slider { value, unit, .. }) => {
                slider.setDoubleValue(*value);
                slider.setEnabled(row.enabled);
                words.setStringValue(&NSString::from_str(&format!("{}{unit}", written(*value))));
            }
            (Widget::Number(field, words), Input::Number { value, unit, zero }) => {
                if field.currentEditor().is_none() {
                    field.setStringValue(&NSString::from_str(&written(*value)));
                }
                field.setEnabled(row.enabled);
                let off = *value == 0.0 && !zero.is_empty();
                words.setStringValue(&NSString::from_str(if off { zero } else { unit }));
            }
            (Widget::Shortcut(button), Input::Shortcut { text, .. }) => {
                button.show(text);
                button.setEnabled(row.enabled);
            }
            (Widget::Text(field), Input::Text { value, .. }) => {
                if field.currentEditor().is_none() {
                    field.setStringValue(&NSString::from_str(value));
                }
                field.setEnabled(row.enabled);
            }
            (Widget::Secret(field, remove), Input::Secret { .. }) => {
                field.setEnabled(row.enabled);
                if let Some(remove) = remove {
                    remove.setEnabled(row.enabled);
                }
            }
            (Widget::Button(button), Input::Button(_)) => button.setEnabled(row.enabled),
            _ => {}
        }
        let color = if row.enabled {
            shade(|g| g.ink)
        } else {
            shade(|g| g.muted).colorWithAlphaComponent(0.6)
        };
        if let Some(label) = &self.label {
            label.setTextColor(Some(&color));
        }
        self.row = row.clone();
    }

    /// What its control shows now.
    fn shown(&self) -> Input {
        let text = |field: &NSTextField| field.stringValue().to_string();
        match (&self.widget, &self.row.input) {
            (Widget::Switch(switch), _) => Input::Switch(switch.state() == NSControlStateValueOn),
            (Widget::Choice(choice), Input::Choice { options, .. }) => Input::Choice {
                options: options.clone(),
                picked: usize::try_from(choice.indexOfSelectedItem()).unwrap_or(0),
            },
            (Widget::Choice(choice), Input::Menu { options, .. }) => Input::Menu {
                options: options.clone(),
                picked: usize::try_from(choice.indexOfSelectedItem()).unwrap_or(0),
            },
            (Widget::Segments(choice), Input::Choice { options, .. }) => Input::Choice {
                options: options.clone(),
                picked: usize::try_from(choice.selectedSegment()).unwrap_or(0),
            },
            (Widget::Gallery(gallery), Input::Gallery { options, .. }) => Input::Gallery {
                options: options.clone(),
                picked: gallery.picked(),
            },
            (
                Widget::Slider(slider, _),
                Input::Slider {
                    min,
                    max,
                    step,
                    unit,
                    ..
                },
            ) => Input::Slider {
                value: slider.doubleValue(),
                min: *min,
                max: *max,
                step: *step,
                unit: unit.clone(),
            },
            (Widget::Number(field, words), Input::Number { zero, .. }) => Input::Number {
                value: read_number(&text(field)).unwrap_or(f64::NAN),
                unit: text(words),
                zero: zero.clone(),
            },
            (Widget::Shortcut(button), Input::Shortcut { listening, .. }) => Input::Shortcut {
                text: button.title().to_string(),
                listening: listening.clone(),
            },
            (Widget::Text(field), Input::Text { placeholder, .. }) => Input::Text {
                value: text(field),
                placeholder: placeholder.clone(),
            },
            (_, input) => input.clone(),
        }
    }
}

struct ShortcutIvars {
    controller: Weak<Controller>,
    listening: Cell<bool>,
    text: RefCell<String>,
    prompt: String,
}

define_class!(
    // SAFETY: NSButton has no subclassing requirements beyond its initializers, which are
    // inherited, and the type has no `Drop`.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdShortcutButton"]
    #[ivars = ShortcutIvars]
    struct ShortcutButton;

    impl ShortcutButton {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let look = if self.ivars().listening.get() {
                Look::Main
            } else {
                Look::Plain
            };
            draw_pill(self, look);
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            if !self.heard(event) {
                // SAFETY: NSButton's own method, with the event it was given.
                unsafe { msg_send![super(self), keyDown: event] }
            }
        }

        // Combinations with ⌘ come here first.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            // SAFETY: NSButton's own method, with the event it was given.
            self.heard(event) || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }

        #[unsafe(method(resignFirstResponder))]
        fn resign_first_responder(&self) -> bool {
            self.listen(false);
            // SAFETY: NSButton's own method.
            unsafe { msg_send![super(self), resignFirstResponder] }
        }
    }
);

const ESCAPE: u16 = 0x35;
const BACKSPACE: u16 = 0x33;
const FORWARD_DELETE: u16 = 0x75;

impl ShortcutButton {
    fn show(&self, text: &str) {
        self.ivars().text.replace(text.to_owned());
        self.refresh();
    }

    fn refresh(&self) {
        let title = if self.ivars().listening.get() {
            self.ivars().prompt.clone()
        } else {
            self.ivars().text.borrow().clone()
        };
        self.setTitle(&NSString::from_str(&title));
        let view: &NSView = self;
        view.setNeedsDisplay(true);
    }

    fn listen(&self, on: bool) {
        if self.ivars().listening.replace(on) == on {
            return;
        }
        self.refresh();
        self.tell(Change::Listening(on));
    }

    fn tell(&self, change: Change) {
        if let Some(controller) = self.ivars().controller.load() {
            controller.changed(self.tag(), change);
        }
    }

    /// Whether the key was for it. Escape stops listening; Backspace alone clears.
    fn heard(&self, event: &NSEvent) -> bool {
        if !self.ivars().listening.get() || event.r#type() != NSEventType::KeyDown {
            return false;
        }
        let keys = accelerator_of(event);
        match (event.keyCode(), keys) {
            (ESCAPE, None) => self.listen(false),
            (BACKSPACE | FORWARD_DELETE, None) => {
                self.listen(false);
                self.tell(Change::Keys(String::new()));
            }
            (_, Some(keys)) => {
                self.listen(false);
                self.tell(Change::Keys(keys));
            }
            // A key alone is no combination: keep listening.
            _ => {}
        }
        true
    }
}

define_class!(
    // SAFETY: NSTableRowView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSTableRowView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdTabRow"]
    #[ivars = OnceCell<Retained<NSBox>>]
    struct TabRow;

    impl TabRow {
        // The pill is a view, so that it can slide.
        #[unsafe(method(drawSelectionInRect:))]
        fn draw_selection(&self, _dirty: NSRect) {}

        #[unsafe(method(setSelected:))]
        fn set_selected(&self, selected: bool) {
            // SAFETY: NSTableRowView's own method, with what it was given.
            let _: () = unsafe { msg_send![super(self), setSelected: selected] };
            self.colour(selected);
        }

        #[unsafe(method(didAddSubview:))]
        fn did_add_subview(&self, _view: &NSView) {
            self.colour(self.isSelected());
        }
    }
);

impl TabRow {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(OnceCell::new());
        // SAFETY: the designated initializer of NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        let pill = plate(mtm, |g| g.accent, 10.0);
        pill.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        pill.setHidden(true);
        // On its way it is over other rows.
        this.setClipsToBounds(false);
        this.addSubview(&pill);
        let _ = this.ivars().set(pill);
        this
    }

    /// The pill comes from this far down.
    fn slide_from(&self, down: f64) {
        let Some(pill) = self.ivars().get() else {
            return;
        };
        if let Some(layer) = layer_of(pill) {
            slide(&layer, [0.0, down], 0.0, 0.45);
        }
    }

    /// The words of the tab picked are on the accent.
    fn colour(&self, selected: bool) {
        if let Some(pill) = self.ivars().get() {
            pill.setHidden(!selected);
        }
        if let Some(layer) = self.layer() {
            // Its pill goes under the words of the others on its way.
            layer.setZPosition(if selected { -1.0 } else { 0.0 });
        }
        let colour = if selected {
            shade(|g| g.on_accent)
        } else {
            shade(|g| g.ink)
        };
        for cell in self.subviews() {
            let Ok(cell) = cell.downcast::<NSTableCellView>() else {
                continue;
            };
            // SAFETY: the cell holds both while it is on the table.
            unsafe {
                if let Some(text) = cell.textField() {
                    text.setTextColor(Some(&colour));
                }
                if let Some(sign) = cell.imageView() {
                    sign.setContentTintColor(Some(&colour));
                }
            }
        }
    }
}

/// What is around the column: the list of tabs, or the landscape and the steps of a guide.
enum Frame {
    Tabs {
        back: Retained<NSBox>,
        hills: Retained<Landscape>,
        list: Retained<NSScrollView>,
    },
    Guide {
        scene: Retained<Landscape>,
        sprouts: Vec<Retained<Sprout>>,
        tall: Cell<bool>,
    },
}

struct RootIvars {
    frame: Frame,
    scroll: Retained<NSScrollView>,
    column: Retained<Column>,
    /// The pet, where it is in a view whose origin is at its feet, and what it shows.
    pet: RefCell<Option<(Retained<PetView>, NSPoint)>>,
    portrait: RefCell<Option<Portrait>>,
    /// What the owner let move when the pet was made.
    moves: Cell<Motion>,
    step: Cell<usize>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdSettingsRoot"]
    #[ivars = RootIvars]
    struct Root;

    impl Root {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: NSView's own method, with the size asked for.
            let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.lay_out();
        }
    }
);

impl Root {
    fn new(
        mtm: MainThreadMarker,
        frame: Frame,
        scroll: &Retained<NSScrollView>,
        column: &Retained<Column>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(RootIvars {
            frame,
            scroll: scroll.clone(),
            column: column.clone(),
            pet: RefCell::default(),
            portrait: RefCell::default(),
            moves: Cell::new(motion()),
            step: Cell::new(0),
        });
        // SAFETY: the designated initializer of NSView.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        match &this.ivars().frame {
            Frame::Tabs { back, hills, list } => {
                this.addSubview(back);
                this.addSubview(hills);
                this.addSubview(list);
            }
            Frame::Guide { scene, sprouts, .. } => {
                this.addSubview(scene);
                for sprout in sprouts {
                    this.addSubview(sprout);
                }
            }
        }
        this.addSubview(scroll);
        this.setWantsLayer(true);
        this
    }

    /// Where the feet go, and how tall the body is.
    fn stand(&self) -> ([f64; 2], f64) {
        let size = self.frame().size;
        match &self.ivars().frame {
            Frame::Tabs { .. } => ([SIDEBAR / 2.0, size.height - 14.0], SIDE_BODY),
            Frame::Guide { tall, .. } => {
                let at = usize::from(!tall.get());
                ([132.0, SCENE[at] - 24.0], SCENE_BODY[at])
            }
        }
    }

    fn lay_out(&self) {
        let NSSize { width, height } = self.frame().size;
        let ivars = self.ivars();
        match &ivars.frame {
            Frame::Tabs { back, hills, list } => {
                put(back, 0.0, 0.0, SIDEBAR, height);
                put(hills, 0.0, height - HILLS, SIDEBAR, HILLS);
                let room = (height - HILLS - ABOVE_TABS).max(0.0);
                put(list, 12.0, ABOVE_TABS, SIDEBAR - 24.0, room);
                put(
                    &ivars.scroll,
                    SIDEBAR,
                    0.0,
                    (width - SIDEBAR).max(0.0),
                    height,
                );
            }
            Frame::Guide {
                scene,
                sprouts,
                tall,
            } => {
                let above = SCENE[usize::from(!tall.get())];
                put(scene, 0.0, 0.0, width, above);
                let first = width - 16.0 - SPROUT[0] * sprouts.len() as f64;
                for (at, sprout) in sprouts.iter().enumerate() {
                    let x = first + SPROUT[0] * at as f64;
                    put(sprout, x, above - SPROUT[1] - 6.0, SPROUT[0], SPROUT[1]);
                }
                let room = (height - above - STEPS).max(0.0);
                put(&ivars.scroll, 0.0, above, width, room);
                self.lay_out_steps(width, height);
            }
        }
        if let Some((pet, from_feet)) = &*ivars.pet.borrow() {
            let ([x, y], _) = self.stand();
            pet.setFrameOrigin(NSPoint::new(x + from_feet.x, y + from_feet.y));
        }
    }

    /// Back at the left, the way ahead at the right.
    fn lay_out_steps(&self, width: f64, height: f64) {
        let Ok(built) = self.ivars().column.ivars().built.try_borrow() else {
            return;
        };
        let view = |row: &Option<PageRow>| {
            let id = row.as_ref()?.id;
            let mut rows = built.rows.iter();
            rows.find(|view| view.row.id == id)
                .map(|view| &view.control)
        };
        let steps = &built.page.steps;
        let inner = (width - 2.0 * MARGIN).clamp(200.0, COLUMN);
        let left = ((width - inner) / 2.0).max(MARGIN);
        let place = |view: &NSView, x: f64| {
            let size = view.frame().size;
            let y = height - STEPS + (STEPS - size.height) / 2.0;
            put(view, x, y, size.width, size.height);
        };
        if let Some(back) = view(&steps.back) {
            place(back, left);
        }
        let mut right = left + inner;
        for step in [view(&steps.next), view(&steps.skip)].into_iter().flatten() {
            right -= step.frame().size.width;
            place(step, right);
            right -= GAP / 2.0;
        }
    }

    fn show_pet(&self, portrait: Option<&Portrait>) {
        let moved = self.ivars().moves.replace(motion()) != motion();
        let same = !moved && self.ivars().portrait.borrow().as_ref() == portrait;
        if same && (portrait.is_none() || self.ivars().pet.borrow().is_some()) {
            return;
        }
        if let Some((old, _)) = self.ivars().pet.take() {
            old.removeFromSuperview();
        }
        self.ivars().portrait.replace(portrait.cloned());
        let (_, body) = self.stand();
        let pet =
            portrait.and_then(|portrait| PetView::standing(self.mtm(), portrait, body, [0.0, 0.0]));
        if let Some(pet) = pet {
            self.addSubview(&pet);
            let from_feet = pet.frame().origin;
            self.ivars().pet.replace(Some((pet, from_feet)));
        }
        self.lay_out();
    }

    /// How far down the page was before.
    fn show_scene(&self, scene: &Scene, step: usize) -> f64 {
        let Frame::Guide { sprouts, tall, .. } = &self.ivars().frame else {
            return 0.0;
        };
        for (at, sprout) in sprouts.iter().enumerate() {
            sprout.show(at <= step, at == step);
        }
        let other = *self.ivars().portrait.borrow() != scene.pet;
        let before = SCENE[usize::from(!tall.replace(scene.tall))];
        let after = SCENE[usize::from(!scene.tall)];
        if before != after {
            // Its size changes with the landscape.
            self.ivars().portrait.replace(None);
            if let Some((old, _)) = self.ivars().pet.take() {
                old.removeFromSuperview();
            }
        }
        self.show_pet(scene.pet.as_ref());
        self.lay_out();
        self.go_to(step, before - after, other);
        before - after
    }

    /// The land goes by, and comes from `down` if it changed its height. The pet jumps there; if
    /// it is another one in the same place, it falls into it.
    fn go_to(&self, step: usize, down: f64, other: bool) {
        let Frame::Guide { scene, sprouts, .. } = &self.ivars().frame else {
            return;
        };
        let moves = self.ivars().step.replace(step) != step;
        scene.walk_to(step);
        if down != 0.0 {
            scene.move_from(down);
            let moved = sprouts.iter().map(|sprout| -> &NSView { sprout });
            for layer in moved.filter_map(layer_of) {
                slide(&layer, [0.0, down], 0.0, 0.6);
            }
        }
        let pet = self.ivars().pet.borrow();
        let Some((pet, _)) = &*pet else { return };
        if !moves && other {
            pet.arrive(300.0, false, 0.3);
        } else if moves {
            pet.arrive(30.0, true, 0.0);
            if let Some(layer) = layer_of(pet) {
                slide(&layer, [0.0, down], 0.0, 0.6);
            }
        }
    }

    /// As the window opens: the land comes up, the pet falls on it, and the rest follows.
    fn enter(&self) {
        let pet = self.ivars().pet.borrow();
        let pet = pet.as_ref().map(|(pet, _)| pet);
        match &self.ivars().frame {
            Frame::Tabs { hills, .. } => {
                hills.enter();
                if let Some(pet) = pet {
                    pet.pop(0.45);
                }
                self.page_comes(0.0, 22.0);
            }
            Frame::Guide { scene, sprouts, .. } => {
                scene.enter();
                for (at, sprout) in sprouts.iter().enumerate() {
                    sprout.enter(0.75 + 0.09 * at as f64);
                }
                if let Some(pet) = pet {
                    pet.arrive(300.0, false, 0.45);
                }
                self.page_comes(0.35, 22.0);
            }
        }
        let built = self.ivars().column.ivars().built.borrow();
        for step in built.page.steps.rows() {
            let view = built.rows.iter().find(|row| row.row.id == step.id);
            if let Some(view) = view {
                rise(&view.control, 16.0, 0.8);
            }
        }
    }

    /// The parts of a page come one after another.
    fn page_comes(&self, late: f64, far: f64) {
        let built = self.ivars().column.ivars().built.borrow();
        for line in &built.heading {
            rise(line, far, late);
        }
        let mut rows = built.rows.iter();
        for (at, (section, view)) in (built.page.sections.iter().zip(&built.sections)).enumerate() {
            // Those further down are not on screen yet.
            let late = late + 0.05 * (at + 1).min(6) as f64;
            if let Some(title) = &view.title {
                rise(title, far, late);
            }
            rise(&view.card, far, late);
            for line in &view.lines {
                rise(line, far, late);
            }
            for row in rows.by_ref().take(section.rows.len()) {
                for words in [&row.label, &row.description].into_iter().flatten() {
                    rise(words, far, late);
                }
                if let Some(fold) = &row.fold {
                    rise(fold, far, late);
                }
                rise(&row.control, far, late);
            }
        }
    }
}

struct Ivars {
    on_event: Box<dyn Fn(SettingsEvent)>,
    tabs: RefCell<Vec<String>>,
    /// The tab whose page shows; the table picks one by itself while it is made.
    tab: Cell<Option<usize>>,
    /// The names of the system's symbols beside the tabs.
    signs: RefCell<Vec<String>>,
    /// The row the pill is on.
    pill: Cell<NSInteger>,
    window: OnceCell<Retained<NSWindow>>,
    column: Retained<Column>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdSettingsController"]
    #[ivars = Ivars]
    struct Controller;

    unsafe impl NSObjectProtocol for Controller {}

    impl Controller {
        #[unsafe(method(flip:))]
        fn flip(&self, sender: &NSSwitch) {
            let on = sender.state() == NSControlStateValueOn;
            self.changed(sender.tag(), Change::Flag(on));
        }

        #[unsafe(method(fold:))]
        fn fold(&self, sender: &NSButton) {
            let open = {
                let built = self.ivars().column.ivars().built.borrow();
                let row = usize::try_from(sender.tag()).ok();
                let row = row.and_then(|at| built.rows.get(at));
                row.and_then(|row| built.page.fold(&row.row)).map(|fold| fold.open)
            };
            if let Some(open) = open {
                self.changed(sender.tag(), Change::Fold(!open));
            }
        }

        #[unsafe(method(pick:))]
        fn pick(&self, sender: &NSPopUpButton) {
            let picked = usize::try_from(sender.indexOfSelectedItem()).unwrap_or(0);
            self.changed(sender.tag(), Change::Pick(picked));
        }

        #[unsafe(method(segment:))]
        fn segment(&self, sender: &NSSegmentedControl) {
            let picked = usize::try_from(sender.selectedSegment()).unwrap_or(0);
            self.changed(sender.tag(), Change::Pick(picked));
        }

        #[unsafe(method(thumb:))]
        fn thumb(&self, sender: &Tile) {
            let picked = {
                let built = self.ivars().column.ivars().built.borrow();
                let row = usize::try_from(sender.tag()).ok();
                let row = row.and_then(|at| built.rows.get(at));
                let Some(Widget::Gallery(gallery)) = row.map(|row| &row.widget) else {
                    return;
                };
                let before = gallery.picked();
                gallery.pick(sender.at());
                before != sender.at()
            };
            if picked {
                self.changed(sender.tag(), Change::Pick(sender.at()));
            }
        }

        #[unsafe(method(step:))]
        fn step(&self, sender: &NSButton) {
            let step = usize::try_from(sender.tag()).unwrap_or(0);
            (self.ivars().on_event)(SettingsEvent::Tab(step));
        }

        #[unsafe(method(slide:))]
        fn slide(&self, sender: &NSSlider) {
            self.slid(sender);
        }

        #[unsafe(method(typed:))]
        fn typed(&self, sender: &NSTextField) {
            self.finished_typing(sender);
        }

        #[unsafe(method(press:))]
        fn press(&self, sender: &NSButton) {
            self.changed(sender.tag(), Change::Press);
        }

        #[unsafe(method(remove:))]
        fn remove(&self, sender: &NSButton) {
            self.changed(sender.tag(), Change::Text(String::new()));
        }

        #[unsafe(method(listen:))]
        fn listen(&self, sender: &ShortcutButton) {
            let listening = sender.ivars().listening.get();
            if let Some(window) = sender.window() {
                window.makeFirstResponder(Some(sender));
            }
            sender.listen(!listening);
        }
    }

    unsafe impl NSTableViewDataSource for Controller {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            self.ivars().tabs.borrow().len() as NSInteger
        }
    }

    unsafe impl NSControlTextEditingDelegate for Controller {}

    unsafe impl NSTableViewDelegate for Controller {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for_row(
            &self,
            _table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            self.tab_cell(usize::try_from(row).ok())
        }

        #[unsafe(method_id(tableView:rowViewForRow:))]
        fn row_for_row(
            &self,
            _table: &NSTableView,
            _row: NSInteger,
        ) -> Option<Retained<NSTableRowView>> {
            Some(TabRow::new(self.mtm()).into_super())
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, note: &NSNotification) {
            let table = note.object().and_then(|it| it.downcast::<NSTableView>().ok());
            if let Some(table) = &table {
                self.slide_pill(table);
            }
            let picked = table.and_then(|it| usize::try_from(it.selectedRow()).ok());
            let current = self.ivars().tab.get();
            if let Some(tab) = picked.filter(|tab| current.is_some_and(|now| now != *tab)) {
                (self.ivars().on_event)(SettingsEvent::Tab(tab));
            }
        }
    }

    unsafe impl NSWindowDelegate for Controller {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _note: &NSNotification) {
            let Some(window) = self.ivars().window.get() else {
                return;
            };
            // What was being typed counts.
            window.makeFirstResponder(None);
            let frame = from_appkit(window.frame(), self.mtm());
            (self.ivars().on_event)(SettingsEvent::Closed(frame));
        }
    }
);

impl Controller {
    fn tab_cell(&self, row: Option<usize>) -> Option<Retained<NSView>> {
        let mtm = self.mtm();
        let tabs = self.ivars().tabs.borrow();
        let title = tabs.get(row?)?;
        let cell = NSTableCellView::new(mtm);
        let text = label(mtm, title, &rounded(13.0, Weight::Semibold), false);
        // The whole name when it does not fit.
        text.setAllowsExpansionToolTips(true);
        text.setTranslatesAutoresizingMaskIntoConstraints(false);
        cell.addSubview(&text);
        // SAFETY: the cell holds its own subview.
        unsafe { cell.setTextField(Some(&text)) };
        let name = (self.ivars().signs.borrow().get(row?)).map(|name| NSString::from_str(name));
        let sign = name.and_then(|name| {
            NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None)
        });
        let mut left = 12.0;
        if let Some(sign) = sign {
            let view = NSImageView::imageViewWithImage(&sign, mtm);
            view.setFrame(NSRect::new(
                NSPoint::new(12.0, (TAB_HEIGHT - 16.0) / 2.0),
                NSSize::new(18.0, 16.0),
            ));
            cell.addSubview(&view);
            // SAFETY: the cell holds its own subview.
            unsafe { cell.setImageView(Some(&view)) };
            left = 40.0;
        }
        text.leadingAnchor()
            .constraintEqualToAnchor_constant(&cell.leadingAnchor(), left)
            .setActive(true);
        text.trailingAnchor()
            .constraintEqualToAnchor(&cell.trailingAnchor())
            .setActive(true);
        text.centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor())
            .setActive(true);
        Some(cell.into_super())
    }

    fn slide_pill(&self, table: &NSTableView) {
        let row = table.selectedRow();
        let before = self.ivars().pill.replace(row);
        if row < 0 || before < 0 || row == before {
            return;
        }
        let view = table.rowViewAtRow_makeIfNecessary(row, false);
        if let Some(view) = view.and_then(|view| view.downcast::<TabRow>().ok()) {
            let from = table.rectOfRow(before).origin.y - table.rectOfRow(row).origin.y;
            view.slide_from(from);
        }
    }

    /// The list of tabs.
    fn table(&self, title: &str) -> Retained<NSTableView> {
        let mtm = self.mtm();
        let table = NSTableView::new(mtm);
        let only = NSTableColumn::initWithIdentifier(
            NSTableColumn::alloc(mtm),
            &NSString::from_str("tab"),
        );
        only.setWidth(SIDEBAR - 24.0);
        table.addTableColumn(&only);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::Plain);
        table.setBackgroundColor(&NSColor::clearColor());
        table.setIntercellSpacing(NSSize::new(0.0, 1.0));
        table.setRowHeight(TAB_HEIGHT);
        table.setAllowsEmptySelection(false);
        table.setAccessibilityLabel(Some(&NSString::from_str(title)));
        // SAFETY: the table holds both weakly; the window holds the controller.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(self)));
            table.setDelegate(Some(ProtocolObject::from_ref(self)));
        }
        table
    }

    fn sprouts(&self, steps: &[String]) -> Vec<Retained<Sprout>> {
        let made = steps.iter().enumerate().map(|(at, title)| {
            let sprout = Sprout::new(self.mtm(), title);
            self.wire(&sprout, sel!(step:), at);
            sprout
        });
        made.collect()
    }

    /// `tag` is the row's place in the page.
    fn changed(&self, tag: NSInteger, change: Change) {
        let row = {
            let built = self.ivars().column.ivars().built.borrow();
            (usize::try_from(tag).ok()).and_then(|at| Some(built.rows.get(at)?.row.id))
        };
        if let Some(row) = row {
            (self.ivars().on_event)(SettingsEvent::Changed { row, change });
        }
    }

    fn input(&self, tag: NSInteger) -> Option<Input> {
        let built = self.ivars().column.ivars().built.borrow();
        let row = built.rows.get(usize::try_from(tag).ok()?)?;
        Some(row.row.input.clone())
    }

    /// Follows the knob; reports once the mouse lets go, or for each key.
    fn slid(&self, slider: &NSSlider) {
        let Some(Input::Slider {
            min,
            max,
            step,
            unit,
            value: old,
        }) = self.input(slider.tag())
        else {
            return;
        };
        let value = slider.doubleValue();
        let value = (min + ((value - min) / step).round() * step).clamp(min, max);
        {
            let built = self.ivars().column.ivars().built.borrow();
            let row = built.rows.get(slider.tag().max(0) as usize);
            if let Some(Widget::Slider(_, words)) = row.map(|row| &row.widget) {
                words.setStringValue(&NSString::from_str(&format!("{}{unit}", written(value))));
            }
        }
        let event = NSApplication::sharedApplication(self.mtm()).currentEvent();
        let dragging = event.is_some_and(|event| {
            matches!(
                event.r#type(),
                NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged
            )
        });
        if !dragging && value != old {
            self.changed(slider.tag(), Change::Amount(value));
        }
    }

    /// On Return and on leaving the field; nothing when it says what it said.
    fn finished_typing(&self, field: &NSTextField) {
        let text = field.stringValue().to_string();
        match self.input(field.tag()) {
            Some(Input::Text { value, .. }) if value != text => {
                self.changed(field.tag(), Change::Text(text));
            }
            Some(Input::Number { value, .. }) => match read_number(&text) {
                Some(number) if number != value => {
                    self.changed(field.tag(), Change::Amount(number));
                }
                Some(_) => {}
                None => field.setStringValue(&NSString::from_str(&written(value))),
            },
            Some(Input::Secret { .. }) if !text.trim().is_empty() => {
                field.setStringValue(&NSString::new());
                self.changed(field.tag(), Change::Text(text));
            }
            _ => {}
        }
    }

    fn target(&self) -> &AnyObject {
        self.as_ref()
    }

    /// Wires a control to one of the actions above.
    fn wire(&self, control: &NSControl, action: objc2::runtime::Sel, tag: usize) {
        control.setTag(tag as NSInteger);
        // SAFETY: the action is one of this class's, for a control of its kind; the window
        // holds the controller as long as its controls.
        unsafe {
            control.setTarget(Some(self.target()));
            control.setAction(Some(action));
        }
    }

    fn button(&self, title: &str, look: Look, scale: f64) -> Retained<NSButton> {
        Pill::new(self.mtm(), title, look, 13.0 * scale).into_super()
    }

    /// Side by side in one view, `GAP / 2` apart.
    fn beside(&self, parts: &[&NSView]) -> Retained<NSView> {
        let holder = NSView::new(self.mtm());
        let height = (parts.iter()).fold(0.0, |max: f64, part| max.max(part.frame().size.height));
        let mut x = 0.0;
        for part in parts {
            let size = part.frame().size;
            put(
                part,
                x,
                (height - size.height) / 2.0,
                size.width,
                size.height,
            );
            holder.addSubview(part);
            x += size.width + GAP / 2.0;
        }
        holder.setFrameSize(NSSize::new((x - GAP / 2.0).max(0.0), height));
        holder
    }

    /// The arrow before a row's words.
    fn arrow(&self, fold: &Fold, at: usize) -> Retained<NSButton> {
        let button = NSButton::new(self.mtm());
        let sign = if fold.open {
            "chevron.down"
        } else {
            "chevron.right"
        };
        let sign = NSString::from_str(sign);
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(&sign, None);
        button.setTitle(&NSString::new());
        button.setImage(image.as_deref());
        button.setBordered(false);
        let colour = if fold.open {
            shade(|g| g.accent)
        } else {
            shade(|g| g.muted)
        };
        button.setContentTintColor(Some(&colour));
        button.setAccessibilityLabel(Some(&NSString::from_str(&fold.name)));
        self.wire(&button, sel!(fold:), at);
        button
    }

    fn row_view(&self, row: &PageRow, at: usize, look: Look, scale: f64) -> RowView {
        let mtm = self.mtm();
        let font = NSFont::systemFontOfSize(13.0 * scale);
        let small = NSFont::systemFontOfSize(11.0 * scale);
        let sized = |view: &NSControl, width: f64| {
            view.setFont(Some(&font));
            view.sizeToFit();
            let height = view.frame().size.height;
            view.setFrameSize(NSSize::new(width * scale, height));
        };
        let words = |text: &str| {
            let words = wrapped(mtm, text, &font);
            words.setTextColor(Some(&shade(|g| g.ink)));
            words.setSelectable(true);
            words
        };
        let mut named: Option<Retained<NSView>> = None;
        let (control, widget): (Retained<NSView>, Widget) = match &row.input {
            Input::Switch(_) => {
                let switch = NSSwitch::new(mtm);
                switch.sizeToFit();
                self.wire(&switch, sel!(flip:), at);
                (as_view(&switch), Widget::Switch(switch))
            }
            Input::Choice { options, .. } if in_sight(options) => {
                let labels: Vec<_> = options.iter().map(|it| NSString::from_str(it)).collect();
                // SAFETY: the target and action are set right after, in `wire`.
                let choice = unsafe {
                    NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
                        &NSArray::from_retained_slice(&labels),
                        NSSegmentSwitchTracking::SelectOne,
                        None,
                        None,
                        mtm,
                    )
                };
                choice.setFont(Some(&font));
                choice.setSelectedSegmentBezelColor(Some(&shade(|g| g.accent)));
                choice.sizeToFit();
                self.wire(&choice, sel!(segment:), at);
                (as_view(&choice), Widget::Segments(choice))
            }
            Input::Choice { options, .. } | Input::Menu { options, .. } => {
                let choice = NSPopUpButton::new(mtm);
                for option in options {
                    // Not `addItemWithTitle`, which drops an equal title.
                    if let Some(menu) = choice.menu() {
                        let item = objc2_app_kit::NSMenuItem::new(mtm);
                        item.setTitle(&NSString::from_str(option));
                        menu.addItem(&item);
                    }
                }
                choice.setFont(Some(&font));
                choice.sizeToFit();
                let size = choice.frame().size;
                choice.setFrameSize(NSSize::new(size.width.min(300.0 * scale), size.height));
                self.wire(&choice, sel!(pick:), at);
                (as_view(&choice), Widget::Choice(choice))
            }
            Input::Gallery { options, .. } => {
                let gallery = GalleryView::new(mtm, options, scale, |tile| {
                    self.wire(tile, sel!(thumb:), at);
                });
                (as_view(&gallery), Widget::Gallery(gallery))
            }
            Input::Slider { min, max, .. } => {
                let slider = NSSlider::new(mtm);
                slider.setMinValue(*min);
                slider.setMaxValue(*max);
                slider.setContinuous(true);
                slider.setTrackFillColor(Some(&shade(|g| g.accent)));
                slider.sizeToFit();
                let height = slider.frame().size.height.max(20.0);
                slider.setFrameSize(NSSize::new(180.0, height));
                self.wire(&slider, sel!(slide:), at);
                let amount = label(mtm, "0", &font, false);
                amount.setAlignment(objc2_app_kit::NSTextAlignment::Right);
                sized(&amount, 48.0);
                named = Some(as_view(&slider));
                (
                    self.beside(&[&slider, &amount]),
                    Widget::Slider(slider, amount),
                )
            }
            Input::Number { unit, zero, .. } => {
                let field = NSTextField::textFieldWithString(&NSString::new(), mtm);
                field.setAlignment(objc2_app_kit::NSTextAlignment::Right);
                sized(&field, 72.0);
                self.wire_field(&field, at);
                let longest = [unit, zero].into_iter().max_by_key(|word| word.len());
                let unit = label(mtm, longest.map_or("", |word| word), &font, false);
                unit.sizeToFit();
                named = Some(as_view(&field));
                (self.beside(&[&field, &unit]), Widget::Number(field, unit))
            }
            Input::Shortcut { listening, .. } => {
                let button = ShortcutButton::alloc(mtm).set_ivars(ShortcutIvars {
                    controller: Weak::new(self),
                    listening: Cell::new(false),
                    text: RefCell::default(),
                    prompt: listening.clone(),
                });
                // SAFETY: the designated initializer, inherited from NSView.
                let button: Retained<ShortcutButton> =
                    unsafe { msg_send![super(button), initWithFrame: NSRect::ZERO] };
                button.setBordered(false);
                button.setTitle(&NSString::from_str(listening));
                button.setFont(Some(&rounded(13.0 * scale, Weight::Bold)));
                let size = pill_size(&button);
                button.setFrameSize(NSSize::new(size.width.max(150.0 * scale), size.height));
                self.wire(&button, sel!(listen:), at);
                (as_view(&button), Widget::Shortcut(button))
            }
            Input::Text { placeholder, .. } => {
                let field = NSTextField::textFieldWithString(&NSString::new(), mtm);
                field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
                sized(&field, 240.0);
                self.wire_field(&field, at);
                (as_view(&field), Widget::Text(field))
            }
            Input::Secret {
                placeholder,
                remove,
            } => {
                let field = NSSecureTextField::new(mtm);
                field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
                sized(&field, 240.0);
                self.wire_field(&field, at);
                named = Some(as_view(&field));
                let remove = remove.as_ref().map(|title| {
                    let button = self.button(title, Look::Plain, scale);
                    self.wire(&button, sel!(remove:), at);
                    button
                });
                let mut parts: Vec<&NSView> = vec![&field];
                if let Some(button) = &remove {
                    parts.push(button);
                }
                (self.beside(&parts), Widget::Secret(field, remove))
            }
            Input::Button(title) => {
                let button = self.button(title, look, scale);
                self.wire(&button, sel!(press:), at);
                (as_view(&button), Widget::Button(button))
            }
            Input::Note(text) => (as_view(&words(text)), Widget::Words),
            Input::Squares(squares) => {
                let view = SquaresView::new(mtm, squares, &row.label, scale);
                (as_view(&view), Widget::Words)
            }
            Input::Picture { svg, side, text } => {
                let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(svg));
                let picture = NSImageView::new(mtm);
                if let Some(image) = image {
                    image.setSize(NSSize::new(*side, *side));
                    picture.setImage(Some(&image));
                }
                picture.setFrameSize(NSSize::new(*side, *side));
                let text = words(text);
                let width = (420.0 - side) * scale;
                text.setFrameSize(NSSize::new(width, height_in(&text, width)));
                (self.beside(&[&picture, &text]), Widget::Words)
            }
        };
        // A button that says what its row says needs no label.
        let bare = matches!(&row.input, Input::Button(title) if *title == row.label);
        let title = (!bare).then(|| wrapped(mtm, &row.label, &font));
        let description = (!bare && !row.description.is_empty()).then(|| {
            let line = wrapped(mtm, &row.description, &small);
            line.setTextColor(Some(&shade(|g| g.muted)));
            line
        });
        // VoiceOver reads the row's words on the control itself.
        let named = named.unwrap_or_else(|| control.clone());
        let is_words = matches!(widget, Widget::Words);
        if !is_words {
            named.setAccessibilityLabel(Some(&NSString::from_str(&row.label)));
            if !row.description.is_empty() {
                named.setAccessibilityHelp(Some(&NSString::from_str(&row.description)));
            }
        }
        let mut view = RowView {
            row: row.clone(),
            label: title,
            description,
            fold: None,
            control,
            widget,
        };
        view.update(row);
        view
    }

    fn wire_field(&self, field: &NSTextField, at: usize) {
        self.wire(field, sel!(typed:), at);
        if let Some(cell) = field.cell() {
            cell.setSendsActionOnEndEditing(true);
        }
    }

    fn build(&self, page: &Page, scale: f64) -> Built {
        let mtm = self.mtm();
        let mut heading = vec![wrapped(
            mtm,
            &page.title,
            &rounded(26.0 * scale, Weight::Heavy),
        )];
        heading[0].setTextColor(Some(&shade(|g| g.ink)));
        if !page.subtitle.is_empty() {
            let line = wrapped(mtm, &page.subtitle, &NSFont::systemFontOfSize(13.0 * scale));
            line.setTextColor(Some(&shade(|g| g.muted)));
            heading.push(line);
        }
        let mut built = Built {
            page: page.clone(),
            heading,
            ..Built::default()
        };
        for section in &page.sections {
            let title = (!section.title.is_empty()).then(|| {
                let title = wrapped(mtm, &section.title, &rounded(14.0 * scale, Weight::Bold));
                title.setTextColor(Some(&shade(|g| g.ink)));
                title
            });
            let card = plate(mtm, |g| g.panel, 18.0);
            let lines = (1..section.rows.len()).map(|_| plate(mtm, |g| g.soft, 0.0));
            built.sections.push(SectionView {
                title,
                card,
                lines: lines.collect(),
                rows: section.rows.len(),
            });
            for row in &section.rows {
                let at = built.rows.len();
                let mut view = self.row_view(row, at, Look::Plain, scale);
                view.fold = page.fold(row).map(|fold| self.arrow(fold, at));
                built.rows.push(view);
            }
        }
        let steps = &page.steps;
        for (row, look) in [
            (&steps.back, Look::Plain),
            (&steps.skip, Look::Quiet),
            (&steps.next, Look::Main),
        ] {
            if let Some(row) = row {
                let at = built.rows.len();
                let view = self.row_view(row, at, look, scale);
                if let (Look::Main, Widget::Button(button)) = (look, &view.widget) {
                    button.setKeyEquivalent(&NSString::from_str("\r"));
                }
                built.rows.push(view);
            }
        }
        built
    }
}

/// Few and short enough to show them all side by side.
fn in_sight(options: &[String]) -> bool {
    let letters: usize = options.iter().map(|option| option.chars().count()).sum();
    (2..=3).contains(&options.len()) && letters <= 26
}

fn as_view(view: &NSView) -> Retained<NSView> {
    view.retain()
}

pub struct SettingsWindow {
    window: Retained<NSWindow>,
    controller: Retained<Controller>,
    /// Without one it is a guide.
    table: Option<Retained<NSTableView>>,
    root: Retained<Root>,
    scroll: Retained<NSScrollView>,
    scale: Cell<f64>,
}

impl SettingsWindow {
    /// Made hidden and empty. `frame` is where it was left; without one, or when that place is
    /// on no display now, it opens in the middle.
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        tabs: &[String],
        frame: Option<Rect>,
        on_event: impl Fn(SettingsEvent) + 'static,
    ) -> Self {
        Self::made(mtm, title, tabs, frame, false, Box::new(on_event))
    }

    /// The same without the list of tabs: they are steps in a landscape, and each page has a
    /// [`Scene`] and its own buttons to go on.
    pub fn guide(
        mtm: MainThreadMarker,
        title: &str,
        steps: &[String],
        on_event: impl Fn(SettingsEvent) + 'static,
    ) -> Self {
        Self::made(mtm, title, steps, None, true, Box::new(on_event))
    }

    fn made(
        mtm: MainThreadMarker,
        title: &str,
        tabs: &[String],
        frame: Option<Rect>,
        guide: bool,
        on_event: Box<dyn Fn(SettingsEvent)>,
    ) -> Self {
        let column = Column::new(mtm);
        let controller = Controller::alloc(mtm).set_ivars(Ivars {
            on_event,
            tabs: RefCell::new(tabs.to_vec()),
            tab: Cell::new(None),
            signs: RefCell::default(),
            pill: Cell::new(-1),
            window: OnceCell::new(),
            column: column.clone(),
        });
        // SAFETY: NSObject's initializer.
        let controller: Retained<Controller> = unsafe { msg_send![super(controller), init] };

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        column.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        scroll.setDocumentView(Some(&column));

        let table = (!guide).then(|| controller.table(title));
        let around = match &table {
            Some(table) => {
                let list = NSScrollView::new(mtm);
                list.setDocumentView(Some(table));
                list.setHasVerticalScroller(true);
                list.setAutohidesScrollers(true);
                list.setDrawsBackground(false);
                list.setAutomaticallyAdjustsContentInsets(false);
                Frame::Tabs {
                    back: plate(mtm, |g| g.sky, 0.0),
                    hills: Landscape::new(mtm, false),
                    list,
                }
            }
            None => Frame::Guide {
                scene: Landscape::new(mtm, true),
                sprouts: controller.sprouts(tabs),
                tall: Cell::new(true),
            },
        };
        if guide {
            scroll.setAutomaticallyAdjustsContentInsets(false);
        }
        let root = Root::new(mtm, around, &scroll, &column);
        let ([width, height], [least_width, least_height]) = if guide {
            (GUIDE_SIZE, GUIDE_MIN)
        } else {
            (SIZE, MIN_SIZE)
        };

        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        // SAFETY: the designated initializer, and the window is released by Rust alone.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height)),
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str(title));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        window.setBackgroundColor(Some(&shade(|g| g.ground)));
        window.setContentView(Some(&root));
        window.setContentMinSize(NSSize::new(least_width, least_height));
        window.setAutorecalculatesKeyViewLoop(true);
        window.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
        window.setContentSize(NSSize::new(width, height));
        window.center();
        if let Some(frame) = frame.filter(|frame| on_a_display(*frame, mtm)) {
            window.setFrame_display(to_appkit(frame, mtm), false);
        }
        let _ = controller.ivars().window.set(window.clone());
        if let Some(table) = &table {
            window.setInitialFirstResponder(Some(table));
            table.reloadData();
        }
        Self {
            window,
            controller,
            table,
            root,
            scroll,
            scale: Cell::new(1.0),
        }
    }

    /// Shows this tab's page. The same controls take their new values and keep the keyboard;
    /// a page of another shape is made again, at the same scroll position within a tab.
    /// `scale` is the text size, 1 for the system's.
    pub fn show_page(&self, tab: usize, page: &Page, scale: f64) {
        let column = &self.controller.ivars().column;
        let same_tab = self.controller.ivars().tab.replace(Some(tab)) == Some(tab);
        let same_scale = self.scale.replace(scale) == scale;
        self.select(tab);
        match &self.root.ivars().frame {
            Frame::Tabs { hills, .. } => hills.draw(),
            Frame::Guide { scene, .. } => scene.draw(),
        }
        let scene = page.scene.as_ref();
        let down = scene.map_or(0.0, |scene| self.root.show_scene(scene, tab));
        let same_shape = shape(&column.ivars().built.borrow().page) == shape(page);
        if same_tab && same_scale && same_shape {
            let mut built = column.ivars().built.borrow_mut();
            for (view, row) in built.rows.iter_mut().zip(page.rows()) {
                if view.row != *row || view.shown() != row.input {
                    view.update(row);
                }
            }
            built.page = page.clone();
            return;
        }
        let focused = same_tab.then(|| self.focused_row()).flatten();
        let scrolled: Vec<(usize, f64)> = (column.ivars().built.borrow().rows.iter())
            .filter_map(|row| match &row.widget {
                Widget::Gallery(gallery) if same_tab => Some((row.row.id, gallery.offset())),
                _ => None,
            })
            .collect();
        let built = self.controller.build(page, scale);
        // Ending an edit reports it, which reads the old page: before it goes.
        let table = self.table.as_deref().map(|table| table as &NSResponder);
        self.window.makeFirstResponder(table);
        for old in &column.ivars().built.borrow().rows {
            // Those of the steps are not in the column.
            old.control.removeFromSuperview();
        }
        for view in column.subviews().iter() {
            view.removeFromSuperview();
        }
        for line in &built.heading {
            column.addSubview(line);
        }
        for section in &built.sections {
            if let Some(title) = &section.title {
                column.addSubview(title);
            }
            column.addSubview(&section.card);
            for line in &section.lines {
                column.addSubview(line);
            }
        }
        for row in &built.rows {
            if let Some(label) = &row.label {
                column.addSubview(label);
            }
            if let Some(description) = &row.description {
                column.addSubview(description);
            }
            if let Some(fold) = &row.fold {
                column.addSubview(fold);
            }
            let is_step = page.steps.rows().any(|step| step.id == row.row.id);
            if is_step {
                self.root.addSubview(&row.control);
            } else {
                column.addSubview(&row.control);
            }
        }
        let old = column.ivars().built.replace(built);
        drop(old);
        column.ivars().laid_out_for.set(-1.0);
        let width = self.scroll.contentSize().width;
        column.setFrameSize(NSSize::new(width, 0.0));
        for (id, offset) in scrolled {
            self.with_row(id, |row| {
                if let Widget::Gallery(gallery) = &row.widget {
                    gallery.scroll_to(offset);
                }
            });
        }
        if !same_tab {
            let insets = self.scroll.contentInsets();
            let clip = self.scroll.contentView();
            clip.scrollToPoint(NSPoint::new(0.0, -insets.top));
            self.scroll.reflectScrolledClipView(&clip);
        }
        self.root.lay_out();
        if !same_tab {
            self.root.page_comes(0.0, 14.0 + down);
        }
        self.window.recalculateKeyViewLoop();
        if let Some(id) = focused {
            self.focus_row(id);
        }
    }

    /// Its words in another language, or with other tabs.
    pub fn set_tabs(&self, title: &str, tabs: &[String]) {
        self.window.setTitle(&NSString::from_str(title));
        if *self.controller.ivars().tabs.borrow() == tabs {
            return;
        }
        self.controller.ivars().tabs.replace(tabs.to_vec());
        if let Frame::Guide { sprouts, .. } = &self.root.ivars().frame {
            for (sprout, title) in sprouts.iter().zip(tabs) {
                sprout.setTitle(&NSString::from_str(title));
            }
        }
        self.reload_tabs();
    }

    fn reload_tabs(&self) {
        let Some(table) = &self.table else { return };
        // Reloading picks the first one for a moment.
        let tab = self.controller.ivars().tab.take();
        table.reloadData();
        if let Some(tab) = tab {
            self.select(tab);
        }
        self.controller.ivars().tab.set(tab);
    }

    fn select(&self, tab: usize) {
        let Some(table) = &self.table else { return };
        if table.selectedRow() != tab as NSInteger {
            let only = NSIndexSet::indexSetWithIndex(tab);
            table.selectRowIndexes_byExtendingSelection(&only, false);
        }
    }

    /// The names of the system's symbols beside the tabs, in their order.
    pub fn set_signs(&self, signs: &[&str]) {
        let signs = signs.iter().map(|&sign| sign.to_owned()).collect();
        self.controller.ivars().signs.replace(signs);
        self.reload_tabs();
    }

    /// The pet on the hills under the tabs.
    pub fn set_pet(&self, pet: Option<&Portrait>) {
        if self.table.is_some() {
            self.root.show_pet(pet);
        }
    }

    /// In front, with the keyboard.
    pub fn open(&self) {
        if self.window.isMiniaturized() {
            self.window.deminiaturize(None);
        }
        come_forward(self.window.mtm());
        let comes = !self.window.isVisible();
        // Even if the system keeps another app active.
        self.window.orderFrontRegardless();
        self.window.makeKeyAndOrderFront(None);
        if comes {
            self.root.enter();
        }
    }

    /// As its close button.
    pub fn close(&self) {
        self.window.close();
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    pub fn frame(&self) -> Rect {
        from_appkit(self.window.frame(), self.window.mtm())
    }

    fn with_row<T>(&self, id: usize, read: impl FnOnce(&RowView) -> T) -> Option<T> {
        let built = self.controller.ivars().column.ivars().built.borrow();
        built.rows.iter().find(|row| row.row.id == id).map(read)
    }

    /// The row whose control has the keyboard.
    fn focused_row(&self) -> Option<usize> {
        let responder = self.window.firstResponder()?;
        // While a field is typed in, its editor has the keyboard, inside the field.
        let view = responder.downcast::<NSView>().ok()?;
        let built = self.controller.ivars().column.ivars().built.borrow();
        (built.rows.iter())
            .find(|row| {
                let on_fold = (row.fold.as_ref()).is_some_and(|it| view.isDescendantOf(it));
                on_fold || view.isDescendantOf(&row.control)
            })
            .map(|row| row.row.id)
    }

    fn focus_row(&self, id: usize) {
        let view = self.with_row(id, |row| row.key_view());
        if let Some(view) = view {
            self.window.makeFirstResponder(Some(&*view as &NSResponder));
        }
    }

    /// What the row's control shows, read from the control.
    pub fn shown(&self, id: usize) -> Option<Input> {
        self.with_row(id, RowView::shown)
    }

    /// What VoiceOver says of the row's control: its name, and whether it can be used.
    pub fn read_aloud(&self, id: usize) -> Option<(String, bool)> {
        self.with_row(id, |row| {
            let view = row.key_view();
            let name = view.accessibilityLabel().map(|name| name.to_string());
            let enabled = (view.downcast_ref::<NSControl>()).is_none_or(NSControl::isEnabled);
            (name.unwrap_or_default(), enabled)
        })
    }

    /// How many drawings the row's gallery holds, for tests.
    pub fn pets_loaded(&self, id: usize) -> usize {
        let loaded = self.with_row(id, |row| match &row.widget {
            Widget::Gallery(gallery) => gallery.loaded(),
            _ => 0,
        });
        loaded.unwrap_or(0)
    }

    /// As if the owner's wheel turned over the row's gallery, for tests. AppKit may scroll
    /// only when the main loop runs next.
    pub fn scroll_over(&self, id: usize, event: &NSEvent) {
        self.with_row(id, |row| {
            if let Widget::Gallery(gallery) = &row.widget {
                gallery.scrollWheel(event);
            }
        });
    }

    /// How far the page and the row's gallery are scrolled, for tests.
    pub fn scrolled(&self, id: usize) -> Option<(f64, f64)> {
        self.with_row(id, |row| match &row.widget {
            Widget::Gallery(gallery) => {
                let page = self.scroll.contentView().bounds().origin.y;
                Some((page, gallery.contentView().bounds().origin.x))
            }
            _ => None,
        })?
    }

    /// How tall the page is, for tests.
    pub fn page_height(&self) -> f64 {
        self.controller.ivars().column.ivars().height.get()
    }

    /// As if the owner did this to the row's control. Returns whether it could be done.
    pub fn act(&self, id: usize, change: &Change) -> bool {
        enum Do {
            Click(Retained<NSControl>),
            Send(Retained<NSControl>),
        }
        let todo = self.with_row(id, |row| {
            let control = |view: &NSControl| view.retain();
            if let (Some(fold), Change::Fold(_)) = (&row.fold, change) {
                return Some(Do::Click(control(fold)));
            }
            if !row.row.enabled {
                return None;
            }
            match (&row.widget, change) {
                (Widget::Switch(switch), Change::Flag(on)) => {
                    let is_on = switch.state() == NSControlStateValueOn;
                    (is_on != *on).then(|| Do::Click(control(switch)))
                }
                (Widget::Choice(choice), Change::Pick(at)) => {
                    choice.selectItemAtIndex(*at as NSInteger);
                    Some(Do::Send(control(choice)))
                }
                (Widget::Segments(choice), Change::Pick(at)) => {
                    choice.setSelectedSegment(*at as NSInteger);
                    Some(Do::Send(control(choice)))
                }
                (Widget::Gallery(gallery), Change::Pick(at)) => {
                    gallery.tile(*at).map(|tile| Do::Click(control(tile)))
                }
                (Widget::Slider(slider, _), Change::Amount(amount)) => {
                    slider.setDoubleValue(*amount);
                    Some(Do::Send(control(slider)))
                }
                (Widget::Number(field, _), Change::Amount(amount)) => {
                    field.setStringValue(&NSString::from_str(&written(*amount)));
                    Some(Do::Send(control(field)))
                }
                (Widget::Number(field, _) | Widget::Text(field), Change::Text(text)) => {
                    field.setStringValue(&NSString::from_str(text));
                    Some(Do::Send(control(field)))
                }
                (Widget::Secret(field, _), Change::Text(text)) if !text.is_empty() => {
                    field.setStringValue(&NSString::from_str(text));
                    Some(Do::Send(control(field)))
                }
                (Widget::Secret(_, Some(remove)), Change::Text(_)) => {
                    Some(Do::Click(control(remove)))
                }
                (Widget::Shortcut(button), Change::Listening(_)) => {
                    Some(Do::Click(control(button)))
                }
                (Widget::Button(button), Change::Press) => Some(Do::Click(control(button))),
                _ => None,
            }
        });
        match todo.flatten() {
            // SAFETY: the control's target is the controller, alive as long as `self`.
            Some(Do::Click(control)) => unsafe { control.performClick(None) },
            // SAFETY: as above, with the control's own action and target.
            Some(Do::Send(control)) => unsafe {
                control.sendAction_to(control.action(), control.target().as_deref());
            },
            None => return false,
        }
        true
    }

    /// As if this key were pressed in the window.
    pub fn send_key(&self, event: &NSEvent) {
        self.window.sendEvent(event);
    }
}

impl RowView {
    /// The view that takes the keyboard.
    fn key_view(&self) -> Retained<NSView> {
        match &self.widget {
            Widget::Switch(view) => as_view(view),
            Widget::Choice(view) => as_view(view),
            Widget::Segments(view) => as_view(view),
            Widget::Gallery(view) => match view.tile(view.picked()) {
                Some(tile) => as_view(tile),
                None => as_view(view),
            },
            Widget::Slider(view, _) => as_view(view),
            Widget::Number(view, _) | Widget::Text(view) => as_view(view),
            Widget::Shortcut(view) => as_view(view),
            Widget::Secret(view, _) => as_view(view),
            Widget::Button(view) => as_view(view),
            Widget::Words => self.control.clone(),
        }
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        self.window.setDelegate(None);
        self.window.orderOut(None);
        self.window.setContentView(None);
    }
}

/// Enough of it to grab is on some display.
fn on_a_display(frame: Rect, mtm: MainThreadMarker) -> bool {
    const ENOUGH: f64 = 80.0;
    super::work_areas(mtm).iter().any(|work| {
        let across = (frame.x + frame.w).min(work.x + work.w) - frame.x.max(work.x);
        // The title bar is what moves it.
        across >= ENOUGH && frame.y >= work.y - 1.0 && frame.y + 30.0 <= work.y + work.h
    })
}
