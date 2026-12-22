//! The Settings window: a sidebar of tabs beside a scrolling column of sections, with the
//! system's own controls, so VoiceOver, the keyboard, input methods and light and dark come
//! with them. It draws the [`Page`] it is given and reports what the owner does; it knows no
//! setting by name.
//!
//! The window never keeps a change by itself: after each event the caller gives the page
//! again, with what is really saved, and a refused change goes back.

use super::bubble::label;
use super::hot_keys::accelerator_of;
use super::squares::{Squares, SquaresView};
use super::{from_appkit, to_appkit};
use crate::Rect;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class,
    msg_send, sel,
};
use objc2_app_kit::{NSAccessibility, NSControlTextEditingDelegate};
use objc2_app_kit::{
    NSApplication, NSAutoresizingMaskOptions, NSBackingStoreType, NSBox, NSBoxType, NSButton,
    NSColor, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventType,
    NSFont, NSImage, NSImageView, NSLineBreakMode, NSPopUpButton, NSResponder, NSScrollView,
    NSSecureTextField, NSSlider, NSSplitViewController, NSSplitViewItem, NSSwitch, NSTableCellView,
    NSTableColumn, NSTableView, NSTableViewDataSource, NSTableViewDelegate, NSTableViewStyle,
    NSTextField, NSTitlePosition, NSView, NSViewController, NSWindow, NSWindowDelegate,
    NSWindowStyleMask,
};
use objc2_foundation::{
    NSData, NSIndexSet, NSInteger, NSNotification, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::{Cell, OnceCell, RefCell};

const SIZE: [f64; 2] = [850.0, 600.0];
const MIN_SIZE: [f64; 2] = [640.0, 400.0];
const SIDEBAR: f64 = 230.0;
/// The column of sections never gets wider than this.
const COLUMN: f64 = 680.0;
const MARGIN: f64 = 24.0;
const PADDING: f64 = 12.0;
const GAP: f64 = 16.0;
const QR_SIDE: f64 = 160.0;

/// One tab's content.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub title: String,
    pub subtitle: String,
    pub sections: Vec<PageSection>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageSection {
    pub title: String,
    pub rows: Vec<PageRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageRow {
    /// The caller's number for it, given back in [`SettingsEvent::Changed`].
    pub id: usize,
    pub label: String,
    /// Under the label, small; may be empty.
    pub description: String,
    pub input: Input,
    pub enabled: bool,
}

/// A row's control, with what it shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Switch(bool),
    Choice {
        options: Vec<String>,
        picked: usize,
    },
    Slider {
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        unit: String,
    },
    Number {
        value: f64,
        unit: String,
        /// Shown in place of the unit while the value is 0; may be empty.
        zero: String,
    },
    /// A key combination, as the owner reads it, and what it says while it listens.
    Shortcut {
        text: String,
        listening: String,
    },
    Text {
        value: String,
        placeholder: String,
    },
    /// Never shows what is saved; `remove` is its button's title while there is something.
    Secret {
        placeholder: String,
        remove: Option<String>,
    },
    Button(String),
    /// Words the owner can select.
    Note(String),
    /// An SVG image over words the owner can select.
    Picture {
        svg: Vec<u8>,
        text: String,
    },
    Squares(Squares),
}

/// What the owner did with a control.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Flag(bool),
    Pick(usize),
    Amount(f64),
    /// An accelerator as `CommandOrControl+Shift+Y`; empty clears it.
    Keys(String),
    /// A shortcut's field began to listen, or stopped.
    Listening(bool),
    /// Typed; for a secret, empty removes it.
    Text(String),
    Press,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsEvent {
    /// Another tab was picked: it waits for its page.
    Tab(usize),
    Changed {
        row: usize,
        change: Change,
    },
    /// The window went away, from this place.
    Closed(Rect),
}

/// The page with every value blank: pages alike in this differ only in values.
fn shape(page: &Page) -> Page {
    let mut page = page.clone();
    for row in page.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
        row.enabled = true;
        match &mut row.input {
            Input::Switch(on) => *on = false,
            Input::Choice { picked, .. } => *picked = 0,
            Input::Slider { value, .. } | Input::Number { value, .. } => *value = 0.0,
            Input::Shortcut { text, .. } | Input::Text { value: text, .. } => text.clear(),
            Input::Secret { .. }
            | Input::Button(_)
            | Input::Note(_)
            | Input::Picture { .. }
            | Input::Squares(_) => {}
        }
    }
    page
}

/// `20`, or `2.5`.
fn written(value: f64) -> String {
    format!("{value}")
}

fn read_number(text: &str) -> Option<f64> {
    let number: f64 = text.trim().replace(',', ".").parse().ok()?;
    number.is_finite().then_some(number)
}

enum Widget {
    Switch(Retained<NSSwitch>),
    Choice(Retained<NSPopUpButton>),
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
                y += row.lay_out(left + PADDING, y, inner - 2.0 * PADDING);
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
            Input::Note(_) | Input::Picture { .. } | Input::Squares(_)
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
            (Widget::Choice(choice), Input::Choice { picked, .. }) => {
                choice.selectItemAtIndex(*picked as NSInteger);
                choice.setEnabled(row.enabled);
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
            NSColor::labelColor()
        } else {
            NSColor::disabledControlTextColor()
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

struct Ivars {
    on_event: Box<dyn Fn(SettingsEvent)>,
    tabs: RefCell<Vec<String>>,
    /// The tab whose page shows; the table picks one by itself while it is made.
    tab: Cell<Option<usize>>,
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

        #[unsafe(method(pick:))]
        fn pick(&self, sender: &NSPopUpButton) {
            let picked = usize::try_from(sender.indexOfSelectedItem()).unwrap_or(0);
            self.changed(sender.tag(), Change::Pick(picked));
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

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_changed(&self, note: &NSNotification) {
            let table = note.object().and_then(|it| it.downcast::<NSTableView>().ok());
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
        let text = label(mtm, title, &NSFont::systemFontOfSize(13.0), false);
        text.setTranslatesAutoresizingMaskIntoConstraints(false);
        cell.addSubview(&text);
        // SAFETY: the cell holds its own subview.
        unsafe { cell.setTextField(Some(&text)) };
        text.leadingAnchor()
            .constraintEqualToAnchor_constant(&cell.leadingAnchor(), 4.0)
            .setActive(true);
        text.trailingAnchor()
            .constraintEqualToAnchor(&cell.trailingAnchor())
            .setActive(true);
        text.centerYAnchor()
            .constraintEqualToAnchor(&cell.centerYAnchor())
            .setActive(true);
        Some(cell.into_super())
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

    fn button(&self, title: &str, font: &NSFont) -> Retained<NSButton> {
        // SAFETY: the target and action are set right after, in `wire`.
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                None,
                None,
                self.mtm(),
            )
        };
        button.setFont(Some(font));
        button.sizeToFit();
        button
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

    fn row_view(&self, row: &PageRow, at: usize, scale: f64) -> RowView {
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
            Input::Choice { options, .. } => {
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
            Input::Slider { min, max, .. } => {
                let slider = NSSlider::new(mtm);
                slider.setMinValue(*min);
                slider.setMaxValue(*max);
                slider.setContinuous(true);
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
                button.setBezelStyle(objc2_app_kit::NSBezelStyle::Push);
                button.setTitle(&NSString::from_str(listening));
                button.setFont(Some(&font));
                button.sizeToFit();
                let size = button.frame().size;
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
                    let button = self.button(title, &font);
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
                let button = self.button(title, &font);
                self.wire(&button, sel!(press:), at);
                (as_view(&button), Widget::Button(button))
            }
            Input::Note(text) => (as_view(&words(text)), Widget::Words),
            Input::Squares(squares) => {
                let view = SquaresView::new(mtm, squares, &row.label, scale);
                (as_view(&view), Widget::Words)
            }
            Input::Picture { svg, text } => {
                let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(svg));
                let picture = NSImageView::new(mtm);
                if let Some(image) = image {
                    image.setSize(NSSize::new(QR_SIDE, QR_SIDE));
                    picture.setImage(Some(&image));
                }
                picture.setFrameSize(NSSize::new(QR_SIDE, QR_SIDE));
                let text = words(text);
                let width = 260.0 * scale;
                text.setFrameSize(NSSize::new(width, height_in(&text, width)));
                (self.beside(&[&picture, &text]), Widget::Words)
            }
        };
        // A button that says what its row says needs no label.
        let bare = matches!(&row.input, Input::Button(title) if *title == row.label);
        let title = (!bare).then(|| wrapped(mtm, &row.label, &font));
        let description = (!bare && !row.description.is_empty()).then(|| {
            let line = wrapped(mtm, &row.description, &small);
            line.setTextColor(Some(&NSColor::secondaryLabelColor()));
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
            &NSFont::boldSystemFontOfSize(20.0 * scale),
        )];
        if !page.subtitle.is_empty() {
            let line = wrapped(mtm, &page.subtitle, &NSFont::systemFontOfSize(12.0 * scale));
            line.setTextColor(Some(&NSColor::secondaryLabelColor()));
            heading.push(line);
        }
        let mut built = Built {
            page: page.clone(),
            heading,
            ..Built::default()
        };
        for section in &page.sections {
            let title = (!section.title.is_empty()).then(|| {
                wrapped(
                    mtm,
                    &section.title,
                    &NSFont::boldSystemFontOfSize(13.0 * scale),
                )
            });
            let card = NSBox::new(mtm);
            card.setBoxType(NSBoxType::Custom);
            card.setTitlePosition(NSTitlePosition::NoTitle);
            card.setCornerRadius(10.0);
            card.setBorderWidth(1.0);
            card.setBorderColor(&NSColor::separatorColor());
            card.setFillColor(&NSColor::quaternarySystemFillColor());
            let lines = (1..section.rows.len()).map(|_| {
                let line = NSBox::new(mtm);
                line.setBoxType(NSBoxType::Separator);
                line
            });
            built.sections.push(SectionView {
                title,
                card,
                lines: lines.collect(),
                rows: section.rows.len(),
            });
            for row in &section.rows {
                let at = built.rows.len();
                built.rows.push(self.row_view(row, at, scale));
            }
        }
        built
    }
}

fn as_view(view: &NSView) -> Retained<NSView> {
    view.retain()
}

pub struct SettingsWindow {
    window: Retained<NSWindow>,
    controller: Retained<Controller>,
    table: Retained<NSTableView>,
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
        let column = Column::new(mtm);
        let controller = Controller::alloc(mtm).set_ivars(Ivars {
            on_event: Box::new(on_event),
            tabs: RefCell::new(tabs.to_vec()),
            tab: Cell::new(None),
            window: OnceCell::new(),
            column: column.clone(),
        });
        // SAFETY: NSObject's initializer.
        let controller: Retained<Controller> = unsafe { msg_send![super(controller), init] };

        let table = NSTableView::new(mtm);
        let only = NSTableColumn::initWithIdentifier(
            NSTableColumn::alloc(mtm),
            &NSString::from_str("tab"),
        );
        table.addTableColumn(&only);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::SourceList);
        table.setRowHeight(28.0);
        table.setAllowsEmptySelection(false);
        table.setAccessibilityLabel(Some(&NSString::from_str(title)));
        // SAFETY: the table holds both weakly; `self` holds the controller.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(&*controller)));
            table.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
        }
        let sidebar = NSScrollView::new(mtm);
        sidebar.setDocumentView(Some(&table));
        sidebar.setHasVerticalScroller(true);
        sidebar.setAutohidesScrollers(true);
        sidebar.setDrawsBackground(false);

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        column.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        scroll.setDocumentView(Some(&column));

        let split = NSSplitViewController::new(mtm);
        let holding = |view: &NSView| {
            let holder = NSViewController::new(mtm);
            holder.setView(view);
            holder
        };
        let side = NSSplitViewItem::sidebarWithViewController(&holding(&sidebar));
        side.setMinimumThickness(SIDEBAR);
        side.setMaximumThickness(SIDEBAR * 1.4);
        side.setCanCollapse(false);
        let main = NSSplitViewItem::splitViewItemWithViewController(&holding(&scroll));
        main.setMinimumThickness(MIN_SIZE[0] - SIDEBAR * 1.4);
        split.addSplitViewItem(&side);
        split.addSplitViewItem(&main);

        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        // SAFETY: the designated initializer, and the window is released by Rust alone.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(SIZE[0], SIZE[1])),
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(&NSString::from_str(title));
        window.setContentViewController(Some(&split));
        window.setContentMinSize(NSSize::new(MIN_SIZE[0], MIN_SIZE[1]));
        window.setAutorecalculatesKeyViewLoop(true);
        window.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
        window.setContentSize(NSSize::new(SIZE[0], SIZE[1]));
        window.center();
        if let Some(frame) = frame.filter(|frame| on_a_display(*frame, mtm)) {
            window.setFrame_display(to_appkit(frame, mtm), false);
        }
        window.setInitialFirstResponder(Some(&table));
        let _ = controller.ivars().window.set(window.clone());
        table.reloadData();
        Self {
            window,
            controller,
            table,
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
        if self.table.selectedRow() != tab as NSInteger {
            let only = NSIndexSet::indexSetWithIndex(tab);
            self.table
                .selectRowIndexes_byExtendingSelection(&only, false);
        }
        let same_shape = shape(&column.ivars().built.borrow().page) == shape(page);
        if same_tab && same_scale && same_shape {
            let mut built = column.ivars().built.borrow_mut();
            let rows = page.sections.iter().flat_map(|section| &section.rows);
            for (view, row) in built.rows.iter_mut().zip(rows) {
                if view.row != *row || view.shown() != row.input {
                    view.update(row);
                }
            }
            built.page = page.clone();
            return;
        }
        let focused = same_tab.then(|| self.focused_row()).flatten();
        let built = self.controller.build(page, scale);
        // Ending an edit reports it, which reads the old page: before it goes.
        self.window
            .makeFirstResponder(Some(&*self.table as &NSResponder));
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
            column.addSubview(&row.control);
        }
        let old = column.ivars().built.replace(built);
        drop(old);
        column.ivars().laid_out_for.set(-1.0);
        let width = self.scroll.contentSize().width;
        column.setFrameSize(NSSize::new(width, 0.0));
        if !same_tab {
            let insets = self.scroll.contentInsets();
            let clip = self.scroll.contentView();
            clip.scrollToPoint(NSPoint::new(0.0, -insets.top));
            self.scroll.reflectScrolledClipView(&clip);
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
        // Reloading picks the first one for a moment.
        let tab = self.controller.ivars().tab.take();
        self.table.reloadData();
        if let Some(tab) = tab {
            let only = NSIndexSet::indexSetWithIndex(tab);
            self.table
                .selectRowIndexes_byExtendingSelection(&only, false);
        }
        self.controller.ivars().tab.set(tab);
    }

    /// In front, with the keyboard.
    pub fn open(&self) {
        if self.window.isMiniaturized() {
            self.window.deminiaturize(None);
        }
        NSApplication::sharedApplication(self.window.mtm()).activate();
        self.window.makeKeyAndOrderFront(None);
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
            .find(|row| view.isDescendantOf(&row.control))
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
            if !row.row.enabled {
                return None;
            }
            let control = |view: &NSControl| view.retain();
            match (&row.widget, change) {
                (Widget::Switch(switch), Change::Flag(on)) => {
                    let is_on = switch.state() == NSControlStateValueOn;
                    (is_on != *on).then(|| Do::Click(control(switch)))
                }
                (Widget::Choice(choice), Change::Pick(at)) => {
                    choice.selectItemAtIndex(*at as NSInteger);
                    Some(Do::Send(control(choice)))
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
        self.window.setContentViewController(None);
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
