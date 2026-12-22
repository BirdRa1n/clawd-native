//! The Dashboard: a window of cards, one for each session. It draws the [`Board`] it is given
//! and reports what the owner does.
//!
//! It is a non-activating panel that takes the keyboard. Quick select needs that: the app in
//! front stays in front, so letting the keyboard go gives it back to where it was.

use super::bubble::label;
use super::hud::dot_colour;
use super::{from_appkit, system_is_dark, to_appkit};
use crate::Rect;
use clawd_core::dashboard::DigitKey;
use clawd_core::hud::Badge;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAutoresizingMaskOptions, NSBackingStoreType, NSBezelStyle, NSBox, NSBoxType,
    NSButton, NSClickGestureRecognizer, NSColor, NSControl, NSControlSize,
    NSControlTextEditingDelegate, NSEvent, NSEventModifierFlags, NSEventType, NSFont, NSPanel,
    NSResponder, NSScrollView, NSTextAlignment, NSTextField, NSTextFieldDelegate, NSTextView,
    NSTitlePosition, NSView, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{NSInteger, NSNotification, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, OnceCell, RefCell};

const MARGIN: f64 = 14.0;
const PADDING: f64 = 10.0;
const GAP: f64 = 8.0;
const ICON: f64 = 28.0;
const DOT: f64 = 7.0;
const SMALL_BUTTON: f64 = 20.0;
/// Under this width a card's button goes below its words.
const WIDE: f64 = 400.0;
/// How many tags each card takes.
const TAGS: usize = 8;

/// All that the window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub title: String,
    /// Beside the title: how many sessions.
    pub count: String,
    /// The line at the bottom.
    pub notice: Option<String>,
    /// Over the cards.
    pub group: String,
    pub cards: Vec<Card>,
    /// In place of the cards when there is none: a title and a hint.
    pub empty: [String; 2],
    pub words: CardWords,
    /// Quick select is on: Escape and Tab end it.
    pub quick: bool,
    /// The digits 1 to 9 are reported.
    pub digits: bool,
    /// The text size, 1 for the system's.
    pub scale: f64,
}

/// What VoiceOver and the pointer say of the small buttons.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardWords {
    pub rename: String,
    pub name: String,
    pub hide: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub session: String,
    pub digit: Option<u8>,
    /// Its session ended: only its digit, title and lines show.
    pub gone: bool,
    /// The end of its id, in a corner.
    pub tag: String,
    /// Two letters for the agent.
    pub initials: String,
    pub title: String,
    pub badge: Badge,
    /// The first one follows the dot.
    pub lines: Vec<String>,
    pub button: Option<CardButton>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardButton {
    pub action: CardAction,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    Focus,
    OpenFolder,
    Hide,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DashboardEvent {
    Pressed {
        session: String,
        action: CardAction,
    },
    /// The owner began to type a name.
    Editing,
    /// They stopped; `None` when the name is the one it had, or they gave up.
    Named {
        session: String,
        name: Option<String>,
    },
    Digit {
        key: DigitKey,
        down: bool,
        repeat: bool,
    },
    /// Escape or Tab in quick select.
    Cancel,
    /// The keyboard went to another window.
    LeftKeyboard,
    /// The window went away, from this place.
    Closed(Rect),
}

/// Boards alike in this differ only in words.
fn shape(board: &Board) -> impl PartialEq + use<> {
    let card = |card: &Card| {
        (
            card.session.clone(),
            card.gone,
            card.digit,
            card.lines.len(),
            card.button.clone(),
        )
    };
    (
        board.cards.iter().map(card).collect::<Vec<_>>(),
        board.group.is_empty(),
        (board.scale * 100.0) as u32,
        board.words.clone(),
    )
}

/// The digit of a key, by its place on the keyboard: a layout may need Shift for it.
fn digit_of(event: &NSEvent) -> Option<DigitKey> {
    const ROW: [u16; 9] = [18, 19, 20, 21, 23, 22, 26, 28, 25];
    const KEYPAD: [u16; 9] = [83, 84, 85, 86, 87, 88, 89, 91, 92];
    let code = event.keyCode();
    let find = |keys: [u16; 9]| keys.iter().position(|key| *key == code);
    let (at, keypad) = match (find(ROW), find(KEYPAD)) {
        (Some(at), _) => (at, false),
        (_, Some(at)) => (at, true),
        _ => return None,
    };
    let digit = u8::try_from(at + 1).ok()?;
    Some(DigitKey { digit, keypad })
}

const ESCAPE: u16 = 53;
const TAB: u16 = 48;

struct PanelIvars {
    controller: RefCell<Weak<Controller>>,
}

define_class!(
    // SAFETY: NSPanel has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdDashboardPanel"]
    #[ivars = PanelIvars]
    struct DashboardPanel;

    impl DashboardPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        // Before any control sees the key.
        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            if !self.heard(event) {
                // SAFETY: NSPanel's own method, with the event it was given.
                unsafe { msg_send![super(self), sendEvent: event] }
            }
        }

        // Escape closes a panel; not this one.
        #[unsafe(method(cancelOperation:))]
        fn cancel_operation(&self, _sender: Option<&AnyObject>) {}
    }
);

impl DashboardPanel {
    /// Whether a name is being typed.
    fn is_editing(&self) -> bool {
        let responder = self.firstResponder();
        responder.is_some_and(|it| it.downcast_ref::<NSTextView>().is_some())
    }

    fn heard(&self, event: &NSEvent) -> bool {
        let kind = event.r#type();
        if !matches!(kind, NSEventType::KeyDown | NSEventType::KeyUp) || self.is_editing() {
            return false;
        }
        let controller = self.ivars().controller.borrow().load();
        let Some(controller) = controller else {
            return false;
        };
        controller.key(event, kind == NSEventType::KeyDown)
    }
}

struct CardView {
    back: Retained<NSBox>,
    icon: Option<[Retained<NSView>; 2]>,
    digit: Option<[Retained<NSView>; 2]>,
    tag: Retained<NSTextField>,
    rename: Option<Retained<NSButton>>,
    hide: Option<Retained<NSButton>>,
    title: Retained<NSTextField>,
    dot: Option<Retained<NSBox>>,
    lines: Vec<Retained<NSTextField>>,
    button: Option<Retained<NSButton>>,
}

#[derive(Default)]
struct Built {
    board: Board,
    group: Option<Retained<NSTextField>>,
    empty: Vec<Retained<NSTextField>>,
    cards: Vec<CardView>,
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
    #[name = "ClawdDashboardColumn"]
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
        NSSize::new(w.max(0.0).round(), h.round()),
    ));
}

fn tall(view: &NSControl) -> f64 {
    view.intrinsicContentSize().height.ceil()
}

impl Column {
    fn lay_out(&self, width: f64) {
        self.ivars().laid_out_for.set(width);
        let Ok(built) = self.ivars().built.try_borrow() else {
            return;
        };
        let inner = width - 2.0 * MARGIN;
        let mut y = MARGIN;
        if let Some(group) = &built.group {
            put(group, MARGIN, y, inner, tall(group));
            y += tall(group) + GAP;
        }
        if !built.empty.is_empty() {
            y += 40.0;
        }
        for line in &built.empty {
            let room = NSRect::new(NSPoint::ZERO, NSSize::new(inner, 10_000.0));
            let height = (line.cell()).map_or(0.0, |cell| cell.cellSizeForBounds(room).height);
            put(line, MARGIN, y, inner, height.ceil());
            y += height + GAP;
        }
        for card in &built.cards {
            y += card.lay_out(MARGIN, y, inner, built.board.scale) + GAP;
        }
        self.ivars().height.set(y + MARGIN - GAP);
    }
}

impl CardView {
    /// Returns the card's height.
    fn lay_out(&self, x: f64, y: f64, width: f64, scale: f64) -> f64 {
        let icon = ICON * scale;
        let left = x + PADDING + icon + PADDING;
        let right = x + width - PADDING;
        let mut end = right;
        for button in [&self.hide, &self.rename].into_iter().flatten() {
            let side = SMALL_BUTTON * scale;
            end -= side;
            put(button, end, y + PADDING - 2.0, side, side);
        }
        let tag = self.tag.fittingSize();
        // A little more than it asks for, or it ends in "…".
        let wide = tag.width.ceil() + 4.0;
        end -= wide;
        put(&self.tag, end, y + PADDING, wide, tag.height);
        let title = tall(&self.title);
        let mut at = y + PADDING;
        put(&self.title, left, at, end - GAP - left, title);
        at += title + 3.0;

        let button = self.button.as_ref().map(|button| {
            let size = button.frame().size;
            (button, size, width >= WIDE * scale)
        });
        let words_end = match button {
            Some((_, size, true)) => right - size.width - GAP,
            _ => right,
        };
        for (place, line) in self.lines.iter().enumerate() {
            let height = tall(line);
            let mut start = left;
            if let Some(dot) = self.dot.as_ref().filter(|_| place == 0) {
                put(dot, left + 2.0, at + (height - DOT) / 2.0, DOT, DOT);
                start += DOT + 5.0;
            }
            put(line, start, at, words_end - start, height);
            at += height + 1.0;
        }
        if let Some((button, size, false)) = button {
            at += 5.0;
            put(button, left, at, size.width, size.height);
            at += size.height;
        }
        let height = (at + PADDING - y).max(icon + 2.0 * PADDING);
        if let Some((button, size, true)) = button {
            let top = y + height - PADDING - size.height;
            put(button, right - size.width, top, size.width, size.height);
        }
        if let Some([back, letters]) = &self.icon {
            let top = y + (height - icon) / 2.0;
            put(back, x + PADDING, top, icon, icon);
            let text = letters.fittingSize().height;
            put(letters, x + PADDING, top + (icon - text) / 2.0, icon, text);
        }
        if let Some([back, digit]) = &self.digit {
            let side = 18.0 * scale;
            put(back, x + 5.0, y + 5.0, side, side);
            let text = digit.fittingSize().height;
            put(digit, x + 5.0, y + 5.0 + (side - text) / 2.0, side, text);
        }
        put(&self.back, x, y, width, height);
        height
    }

    fn views(&self) -> Vec<&NSView> {
        let mut views: Vec<&NSView> = vec![&self.back];
        views.extend(self.icon.iter().flatten().map(|view| &**view));
        views.extend(self.digit.iter().flatten().map(|view| &**view));
        views.push(&self.title);
        views.push(&self.tag);
        views.extend(self.dot.iter().map(|dot| &***dot as &NSView));
        views.extend(self.lines.iter().map(|line| &****line as &NSView));
        let buttons = [&self.button, &self.rename, &self.hide];
        views.extend((buttons.into_iter().flatten()).map(|button| &****button as &NSView));
        views
    }

    fn say(&self, card: &Card) {
        let tell = |field: &NSTextField, text: &str| {
            let text = NSString::from_str(text);
            if field.stringValue() != text {
                field.setStringValue(&text);
                field.setToolTip(Some(&text));
            }
        };
        if self.title.currentEditor().is_none() {
            tell(&self.title, &card.title);
        }
        for (line, text) in self.lines.iter().zip(&card.lines) {
            tell(line, text);
        }
        if let Some(dot) = &self.dot {
            dot.setFillColor(&dot_colour(card.badge, system_is_dark()));
        }
        // The same words on every card: VoiceOver adds whose they are.
        for button in [&self.button, &self.rename, &self.hide]
            .into_iter()
            .flatten()
        {
            let what = button.toolTip().unwrap_or_else(|| button.title());
            let name = format!("{what}, {}", card.title);
            button.setAccessibilityLabel(Some(&NSString::from_str(&name)));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Main,
    Rename,
    Hide,
    Title,
}

const PARTS: [Part; 4] = [Part::Main, Part::Rename, Part::Hide, Part::Title];

fn tag_of(card: usize, part: Part) -> NSInteger {
    let part = PARTS.iter().position(|it| *it == part).unwrap_or(0);
    (card * TAGS + part) as NSInteger
}

struct Ivars {
    on_event: Box<dyn Fn(DashboardEvent)>,
    window: OnceCell<Retained<DashboardPanel>>,
    column: Retained<Column>,
    /// The session whose name is typed, and the name it had.
    editing: RefCell<Option<(String, String)>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdDashboardController"]
    #[ivars = Ivars]
    struct Controller;

    unsafe impl NSObjectProtocol for Controller {}

    impl Controller {
        #[unsafe(method(press:))]
        fn press(&self, sender: &NSButton) {
            self.pressed(sender.tag());
        }

        #[unsafe(method(twice:))]
        fn twice(&self, sender: &NSClickGestureRecognizer) {
            let field = sender.view().and_then(|it| it.downcast::<NSTextField>().ok());
            if let Some(field) = field {
                self.edit(field.tag());
            }
        }
    }

    unsafe impl NSControlTextEditingDelegate for Controller {
        #[unsafe(method(controlTextDidEndEditing:))]
        fn ended(&self, _note: &NSNotification) {
            self.end_edit(true);
        }

        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn command(&self, _field: &NSControl, _text: &NSTextView, command: Sel) -> Bool {
            let keep = command != sel!(cancelOperation:);
            if keep && command != sel!(insertNewline:) {
                return Bool::NO;
            }
            self.end_edit(keep);
            Bool::YES
        }
    }

    unsafe impl NSTextFieldDelegate for Controller {}

    unsafe impl NSWindowDelegate for Controller {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _note: &NSNotification) {
            // What was being typed counts.
            self.end_edit(true);
            if let Some(window) = self.ivars().window.get() {
                let frame = from_appkit(window.frame(), self.mtm());
                (self.ivars().on_event)(DashboardEvent::Closed(frame));
            }
        }

        #[unsafe(method(windowDidResignKey:))]
        fn window_did_resign_key(&self, _note: &NSNotification) {
            (self.ivars().on_event)(DashboardEvent::LeftKeyboard);
        }
    }
);

impl Controller {
    fn tell(&self, event: DashboardEvent) {
        (self.ivars().on_event)(event);
    }

    fn key(&self, event: &NSEvent, down: bool) -> bool {
        let (quick, digits) = {
            let built = self.ivars().column.ivars().built.borrow();
            (built.board.quick, built.board.digits)
        };
        let flags = event.modifierFlags();
        let command = NSEventModifierFlags::Command
            | NSEventModifierFlags::Control
            | NSEventModifierFlags::Option;
        // A key that goes up counts even so: it was held.
        if down && flags.intersects(command) {
            return false;
        }
        if quick && down && matches!(event.keyCode(), ESCAPE | TAB) {
            self.tell(DashboardEvent::Cancel);
            return true;
        }
        let Some(key) = digit_of(event).filter(|_| digits) else {
            return false;
        };
        let repeat = down && event.isARepeat();
        self.tell(DashboardEvent::Digit { key, down, repeat });
        true
    }

    fn card(&self, tag: NSInteger) -> Option<(usize, Part, Card)> {
        let tag = usize::try_from(tag).ok()?;
        let built = self.ivars().column.ivars().built.borrow();
        let card = built.board.cards.get(tag / TAGS)?.clone();
        Some((tag / TAGS, *PARTS.get(tag % TAGS)?, card))
    }

    fn pressed(&self, tag: NSInteger) {
        let Some((_, part, card)) = self.card(tag) else {
            return;
        };
        let action = match part {
            Part::Rename | Part::Title => return self.edit(tag),
            Part::Hide => CardAction::Hide,
            Part::Main => match &card.button {
                Some(button) => button.action,
                None => return,
            },
        };
        let session = card.session;
        self.tell(DashboardEvent::Pressed { session, action });
    }

    fn title_of(&self, session: &str) -> Option<Retained<NSTextField>> {
        let built = self.ivars().column.ivars().built.borrow();
        let at = (built.board.cards.iter()).position(|card| card.session == session)?;
        Some(built.cards.get(at)?.title.clone())
    }

    /// Makes the title of this tag's card a field.
    fn edit(&self, tag: NSInteger) {
        let Some((_, _, card)) = self.card(tag).filter(|(_, _, card)| !card.gone) else {
            return;
        };
        self.end_edit(true);
        let (Some(field), Some(window)) = (self.title_of(&card.session), self.ivars().window.get())
        else {
            return;
        };
        field.setStringValue(&NSString::from_str(&card.title));
        field.setEditable(true);
        field.setSelectable(true);
        field.setDrawsBackground(true);
        field.setBackgroundColor(Some(&NSColor::textBackgroundColor()));
        window.makeFirstResponder(Some(&field));
        // SAFETY: selects the field's own text; the sender is not used.
        unsafe { field.selectText(None) };
        // Last: taking the keyboard ends an edit that had not begun.
        (self.ivars().editing).replace(Some((card.session, card.title.clone())));
        self.tell(DashboardEvent::Editing);
    }

    fn end_edit(&self, keep: bool) {
        // Taken first: letting the field go ends the edit again.
        let Some((session, before)) = self.ivars().editing.take() else {
            return;
        };
        let mut name = None;
        if let Some(field) = self.title_of(&session) {
            let typed = field.stringValue().to_string();
            name = (keep && typed != before).then_some(typed);
            if let Some(window) = self.ivars().window.get() {
                window.makeFirstResponder(None);
            }
            field.setEditable(false);
            field.setSelectable(false);
            field.setDrawsBackground(false);
            field.setStringValue(&NSString::from_str(&before));
        }
        self.tell(DashboardEvent::Named { session, name });
    }

    fn wire(&self, button: &NSButton, tag: NSInteger) {
        let target: &AnyObject = self.as_ref();
        button.setTag(tag);
        // SAFETY: the action is this class's; the window holds the controller.
        unsafe {
            button.setTarget(Some(target));
            button.setAction(Some(sel!(press:)));
        }
    }

    fn small(&self, sign: &str, says: &str, tag: NSInteger, scale: f64) -> Retained<NSButton> {
        let button = NSButton::new(self.mtm());
        button.setTitle(&NSString::from_str(sign));
        button.setBordered(false);
        button.setFont(Some(&NSFont::systemFontOfSize(13.0 * scale)));
        button.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
        button.setToolTip(Some(&NSString::from_str(says)));
        self.wire(&button, tag);
        button
    }

    fn build_card(&self, at: usize, card: &Card, board: &Board) -> CardView {
        let mtm = self.mtm();
        let scale = board.scale;
        let box_of = |colour: &NSColor, radius: f64| {
            let back = NSBox::new(mtm);
            back.setBoxType(NSBoxType::Custom);
            back.setTitlePosition(NSTitlePosition::NoTitle);
            back.setCornerRadius(radius);
            back.setBorderWidth(0.0);
            back.setFillColor(colour);
            back
        };
        let back = box_of(&NSColor::quaternarySystemFillColor(), 10.0);
        back.setBorderWidth(1.0);
        back.setBorderColor(&NSColor::separatorColor());
        let sign = |text: &str, size: f64, letters: &NSColor, behind: &NSColor, radius: f64| {
            let words = label(
                mtm,
                text,
                &NSFont::boldSystemFontOfSize(size * scale),
                false,
            );
            words.setAlignment(NSTextAlignment::Center);
            words.setTextColor(Some(letters));
            // The agent is named in the first line, and the digit is only a key.
            words.setAccessibilityElement(false);
            [
                Retained::into_super(box_of(behind, radius)),
                words.into_super().into_super(),
            ]
        };
        let secondary = NSColor::secondaryLabelColor();
        let icon = (!card.gone).then(|| {
            sign(
                &card.initials,
                11.0,
                &secondary,
                &NSColor::tertiarySystemFillColor(),
                7.0,
            )
        });
        let digit = card.digit.map(|digit| {
            let behind = if card.gone {
                NSColor::systemGrayColor()
            } else {
                NSColor::controlAccentColor()
            };
            sign(
                &digit.to_string(),
                11.0,
                &NSColor::whiteColor(),
                &behind,
                5.0,
            )
        });
        let title = label(
            mtm,
            &card.title,
            &NSFont::boldSystemFontOfSize(13.0 * scale),
            false,
        );
        title.setTag(tag_of(at, Part::Title));
        title.setToolTip(Some(&NSString::from_str(&card.title)));
        title.setPlaceholderString(Some(&NSString::from_str(&board.words.name)));
        // SAFETY: the field holds its delegate weakly; the window holds the controller.
        unsafe { title.setDelegate(Some(ProtocolObject::from_ref(self))) };
        if !card.gone {
            let target: &AnyObject = self.as_ref();
            // SAFETY: the action is this class's, for a recognizer.
            let twice = unsafe {
                NSClickGestureRecognizer::initWithTarget_action(
                    NSClickGestureRecognizer::alloc(mtm),
                    Some(target),
                    Some(sel!(twice:)),
                )
            };
            twice.setNumberOfClicksRequired(2);
            title.addGestureRecognizer(&twice);
        }
        let lines = card.lines.iter().map(|line| {
            let field = label(mtm, line, &NSFont::systemFontOfSize(11.0 * scale), false);
            field.setTextColor(Some(&secondary));
            field.setToolTip(Some(&NSString::from_str(line)));
            field
        });
        let tag = label(
            mtm,
            &card.tag,
            &NSFont::monospacedSystemFontOfSize_weight(10.0 * scale, 0.0),
            false,
        );
        tag.setTextColor(Some(&NSColor::tertiaryLabelColor()));
        let button = card.button.as_ref().map(|it| {
            let button = NSButton::new(mtm);
            button.setTitle(&NSString::from_str(&it.title));
            button.setBezelStyle(NSBezelStyle::Push);
            button.setControlSize(if scale > 1.1 {
                NSControlSize::Large
            } else {
                NSControlSize::Regular
            });
            button.setFont(Some(&NSFont::systemFontOfSize(12.0 * scale)));
            button.sizeToFit();
            self.wire(&button, tag_of(at, Part::Main));
            button
        });
        let own = |sign: &str, says: &str, part: Part| {
            (!card.gone).then(|| self.small(sign, says, tag_of(at, part), scale))
        };
        let view = CardView {
            back,
            icon,
            digit,
            tag,
            rename: own("✎", &board.words.rename, Part::Rename),
            hide: own("×", &board.words.hide, Part::Hide),
            title,
            dot: (!card.gone).then(|| box_of(&secondary, DOT / 2.0)),
            lines: lines.collect(),
            button,
        };
        view.say(card);
        view
    }

    fn build(&self, board: &Board) -> Built {
        let mtm = self.mtm();
        let group = (!board.group.is_empty()).then(|| {
            let font = NSFont::boldSystemFontOfSize(12.0 * board.scale);
            let words = label(mtm, &board.group, &font, false);
            words.setTextColor(Some(&NSColor::secondaryLabelColor()));
            words
        });
        let empty = |(at, text): (usize, &String)| {
            let font = match at {
                0 => NSFont::boldSystemFontOfSize(14.0 * board.scale),
                _ => NSFont::systemFontOfSize(12.0 * board.scale),
            };
            let words = label(mtm, text, &font, true);
            words.setAlignment(NSTextAlignment::Center);
            if at > 0 {
                words.setTextColor(Some(&NSColor::secondaryLabelColor()));
            }
            words
        };
        let empty = match board.cards.is_empty() {
            true => board.empty.iter().enumerate().map(empty).collect(),
            false => vec![],
        };
        let cards = board.cards.iter().enumerate();
        Built {
            group,
            empty,
            cards: cards
                .map(|(at, card)| self.build_card(at, card, board))
                .collect(),
            board: board.clone(),
        }
    }
}

pub struct Dashboard {
    window: Retained<DashboardPanel>,
    controller: Retained<Controller>,
    scroll: Retained<NSScrollView>,
    notice: Retained<NSTextField>,
    notice_back: Retained<NSBox>,
}

impl Dashboard {
    /// Made hidden and empty, at `frame`. It never gets smaller than `least`.
    pub fn new(
        mtm: MainThreadMarker,
        frame: Rect,
        least: [f64; 2],
        on_event: impl Fn(DashboardEvent) + 'static,
    ) -> Self {
        let column = Column::alloc(mtm).set_ivars(ColumnIvars {
            built: RefCell::default(),
            laid_out_for: Cell::new(-1.0),
            height: Cell::new(0.0),
        });
        // SAFETY: the designated initializer of NSView.
        let column: Retained<Column> =
            unsafe { msg_send![super(column), initWithFrame: NSRect::ZERO] };
        let controller = Controller::alloc(mtm).set_ivars(Ivars {
            on_event: Box::new(on_event),
            window: OnceCell::new(),
            column: column.clone(),
            editing: RefCell::default(),
        });
        // SAFETY: NSObject's initializer.
        let controller: Retained<Controller> = unsafe { msg_send![super(controller), init] };

        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::NonactivatingPanel;
        let window = DashboardPanel::alloc(mtm).set_ivars(PanelIvars {
            controller: RefCell::new(Weak::from_retained(&controller)),
        });
        // SAFETY: the designated initializer of NSWindow, with a style of a panel.
        let window: Retained<DashboardPanel> = unsafe {
            msg_send![
                super(window),
                initWithContentRect: NSRect::new(NSPoint::ZERO, NSSize::new(480.0, 600.0)),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        // SAFETY: it is released with `self`.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setHidesOnDeactivate(false);
        window.setFloatingPanel(false);
        window.setBecomesKeyOnlyIfNeeded(false);
        window.setMinSize(NSSize::new(least[0], least[1]));
        window.setAutorecalculatesKeyViewLoop(true);
        window.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
        window.setFrame_display(to_appkit(frame, mtm), false);

        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDrawsBackground(false);
        scroll.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        column.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
        scroll.setDocumentView(Some(&column));

        // Over the end of the list, so that the cards stay where they are.
        let notice_back = NSBox::new(mtm);
        notice_back.setBoxType(NSBoxType::Custom);
        notice_back.setTitlePosition(NSTitlePosition::NoTitle);
        notice_back.setCornerRadius(8.0);
        notice_back.setBorderWidth(1.0);
        notice_back.setBorderColor(&NSColor::controlAccentColor());
        notice_back.setFillColor(&NSColor::windowBackgroundColor());
        notice_back.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMaxYMargin,
        );
        notice_back.setHidden(true);
        let notice = label(mtm, "", &NSFont::systemFontOfSize(12.0), false);
        notice.setAlignment(NSTextAlignment::Center);
        notice.setAutoresizingMask(notice_back.autoresizingMask());
        notice.setHidden(true);
        if let Some(content) = window.contentView() {
            scroll.setFrame(content.bounds());
            content.addSubview(&scroll);
            content.addSubview(&notice_back);
            content.addSubview(&notice);
        }
        let _ = controller.ivars().window.set(window.clone());
        Self {
            window,
            controller,
            scroll,
            notice,
            notice_back,
        }
    }

    fn column(&self) -> &Column {
        &self.controller.ivars().column
    }

    /// Shows this. While a name is typed, nothing moves unless its session is gone.
    pub fn show(&self, board: &Board) {
        self.window.setTitle(&NSString::from_str(&board.title));
        self.window.setSubtitle(&NSString::from_str(&board.count));
        self.show_notice(board);
        let editing = (self.controller.ivars().editing.borrow()).clone();
        if let Some((session, _)) = editing {
            if (board.cards.iter()).any(|card| card.session == session && !card.gone) {
                return;
            }
            self.controller.end_edit(false);
        }
        let same = shape(&self.column().ivars().built.borrow().board) == shape(board);
        if same {
            let mut built = self.column().ivars().built.borrow_mut();
            for (view, (old, new)) in
                (built.cards.iter()).zip(built.board.cards.iter().zip(&board.cards))
            {
                if old != new {
                    view.say(new);
                }
            }
            built.board = board.clone();
            return;
        }
        let focused = self.focused();
        let built = self.controller.build(board);
        self.window.makeFirstResponder(None);
        for view in self.column().subviews().iter() {
            view.removeFromSuperview();
        }
        for words in built.group.iter().chain(&built.empty) {
            self.column().addSubview(words);
        }
        for view in built.cards.iter().flat_map(CardView::views) {
            self.column().addSubview(view);
        }
        let old = self.column().ivars().built.replace(built);
        drop(old);
        self.column().ivars().laid_out_for.set(-1.0);
        let width = self.scroll.contentSize().width;
        self.column().setFrameSize(NSSize::new(width, 0.0));
        self.window.recalculateKeyViewLoop();
        if let Some((session, part)) = focused {
            let button = self.button(&session, part);
            if let Some(button) = button {
                self.window
                    .makeFirstResponder(Some(&*button as &NSResponder));
            }
        }
    }

    fn show_notice(&self, board: &Board) {
        let hidden = board.notice.is_none();
        self.notice.setHidden(hidden);
        self.notice_back.setHidden(hidden);
        let Some(words) = &board.notice else { return };
        let words = NSString::from_str(words);
        if self.notice.stringValue() == words {
            return;
        }
        self.notice.setStringValue(&words);
        self.notice.setToolTip(Some(&words));
        self.notice
            .setFont(Some(&NSFont::systemFontOfSize(12.0 * board.scale)));
        let text = tall(&self.notice);
        let width = self.scroll.frame().size.width;
        let height = text + 12.0;
        put(
            &self.notice_back,
            MARGIN,
            10.0,
            width - 2.0 * MARGIN,
            height,
        );
        put(
            &self.notice,
            MARGIN + 8.0,
            16.0,
            width - 2.0 * MARGIN - 16.0,
            text,
        );
    }

    fn button(&self, session: &str, part: Part) -> Option<Retained<NSButton>> {
        let built = self.column().ivars().built.borrow();
        let at = (built.board.cards.iter()).position(|card| card.session == session)?;
        let view = built.cards.get(at)?;
        match part {
            Part::Main => view.button.clone(),
            Part::Rename => view.rename.clone(),
            Part::Hide => view.hide.clone(),
            Part::Title => None,
        }
    }

    /// The button that has the keyboard.
    fn focused(&self) -> Option<(String, Part)> {
        let button = self.window.firstResponder()?.downcast::<NSButton>().ok()?;
        let (_, part, card) = self.controller.card(button.tag())?;
        Some((card.session, part))
    }

    /// In front with the keyboard; the app in front stays active.
    pub fn open(&self) {
        self.window.orderFrontRegardless();
        self.window.makeKeyWindow();
    }

    /// Gives the keyboard back to the window that had it, and stays on screen.
    pub fn let_keyboard_go(&self) {
        if self.window.isKeyWindow() {
            self.window.orderOut(None);
            self.window.orderFrontRegardless();
        }
    }

    /// As its close button.
    pub fn close(&self) {
        self.window.close();
    }

    pub fn is_visible(&self) -> bool {
        self.window.isVisible()
    }

    pub fn has_keyboard(&self) -> bool {
        self.window.isKeyWindow()
    }

    pub fn is_editing(&self) -> bool {
        self.controller.ivars().editing.borrow().is_some()
    }

    pub fn frame(&self) -> Rect {
        from_appkit(self.window.frame(), self.window.mtm())
    }

    /// The titles and lines on screen, for tests.
    pub fn words(&self) -> Vec<Vec<String>> {
        let built = self.column().ivars().built.borrow();
        let words = |field: &Retained<NSTextField>| field.stringValue().to_string();
        let card = |card: &CardView| {
            let fields = std::iter::once(&card.title).chain(&card.lines);
            fields.map(words).collect()
        };
        built.cards.iter().map(card).collect()
    }

    /// As if the owner pressed this button. Returns what VoiceOver calls it.
    pub fn press(&self, session: &str, action: CardAction) -> Option<String> {
        let part = match action {
            CardAction::Hide => Part::Hide,
            _ => Part::Main,
        };
        let button = self.button(session, part)?;
        let name = button.accessibilityLabel().map(|name| name.to_string());
        // SAFETY: its target is the controller, alive as long as `self`.
        unsafe { button.performClick(None) };
        name
    }

    /// As if the owner typed a name and pressed Return, or Escape.
    pub fn rename(&self, session: &str, name: &str, keep: bool) {
        let tag = self.button(session, Part::Rename).map(|it| it.tag());
        let Some(tag) = tag else { return };
        self.controller.pressed(tag);
        if let Some(field) = self.controller.title_of(session) {
            field.setStringValue(&NSString::from_str(name));
        }
        self.controller.end_edit(keep);
    }

    /// As if the owner began to type a name.
    pub fn begin_rename(&self, session: &str) {
        if let Some(button) = self.button(session, Part::Rename) {
            self.controller.pressed(button.tag());
        }
    }

    /// As if this key were pressed in the window.
    pub fn send_key(&self, event: &NSEvent) {
        self.window.sendEvent(event);
    }
}

impl Drop for Dashboard {
    fn drop(&mut self) {
        self.window.setDelegate(None);
        self.window.orderOut(None);
        self.window.setContentView(None);
    }
}
