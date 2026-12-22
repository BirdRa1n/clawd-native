//! A bubble beside the pet that asks the owner something, with a few buttons.
//!
//! It is a non-activating panel shown without becoming key, so the app in front keeps the
//! keyboard: a click on a button answers without bringing the app forward.

use super::garden::{Look, Pill, Weight, dress, enter, plate, rounded, shade, with_shadow};
use super::panel::floating_panel;
use super::text_scale::scaled;
use super::to_appkit;
use crate::Rect;
pub use crate::{BubbleChoice, BubbleText};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSButton, NSFont, NSFontWeightRegular, NSLineBreakMode, NSPanel, NSTextField, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};

const WIDTH: f64 = 340.0;
const PADDING: f64 = 18.0;
const GAP: f64 = 6.0;
const BUTTON_HEIGHT: f64 = 32.0;
/// Around what is asked, inside its own box.
const INSET: f64 = 10.0;
const SUMMARY_LINES: isize = 4;

struct Ivars {
    on_choice: Box<dyn Fn(BubbleChoice)>,
    /// Only the first click counts.
    chosen: Cell<bool>,
    buttons: RefCell<Vec<(BubbleChoice, Retained<NSButton>)>>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdBubbleView"]
    #[ivars = Ivars]
    struct BubbleView;

    impl BubbleView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        // A click on a button answers at once, without a first click to activate.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&AnyObject>) -> bool {
            true
        }

        #[unsafe(method(chooseAllow:))]
        fn choose_allow(&self, _sender: Option<&AnyObject>) {
            self.choose(BubbleChoice::Allow);
        }

        #[unsafe(method(chooseDeny:))]
        fn choose_deny(&self, _sender: Option<&AnyObject>) {
            self.choose(BubbleChoice::Deny);
        }

        #[unsafe(method(chooseSuggestion:))]
        fn choose_suggestion(&self, sender: Option<&NSButton>) {
            if let Some(sender) = sender {
                self.choose(BubbleChoice::Suggestion(sender.tag().max(0) as usize));
            }
        }
    }
);

impl BubbleView {
    fn open_again(&self) {
        self.ivars().chosen.set(false);
        for (_, button) in self.ivars().buttons.borrow().iter() {
            button.setEnabled(true);
        }
    }

    fn choose(&self, choice: BubbleChoice) {
        if self.ivars().chosen.replace(true) {
            return;
        }
        for (_, button) in self.ivars().buttons.borrow().iter() {
            button.setEnabled(false);
        }
        (self.ivars().on_choice)(choice);
    }

    fn button(&self, title: &str, action: Sel, choice: BubbleChoice) -> Retained<NSButton> {
        let look = match choice {
            BubbleChoice::Allow => Look::Main,
            BubbleChoice::Deny => Look::Plain,
            BubbleChoice::Suggestion(_) => Look::Quiet,
        };
        let button = Pill::new(self.mtm(), title, look, scaled(13.0));
        let target: &AnyObject = self.as_ref();
        // SAFETY: the view answers the action, and outlives the buttons it holds.
        unsafe {
            button.setTarget(Some(target));
            button.setAction(Some(action));
        }
        if let BubbleChoice::Suggestion(index) = choice {
            button.setTag(index as isize);
            button.setToolTip(Some(&NSString::from_str(title)));
        }
        self.addSubview(&button);
        let button = button.into_super();
        self.ivars()
            .buttons
            .borrow_mut()
            .push((choice, button.clone()));
        button
    }
}

pub(super) fn label(
    mtm: MainThreadMarker,
    text: &str,
    font: &NSFont,
    wraps: bool,
) -> Retained<NSTextField> {
    let text = NSString::from_str(text);
    let label = if wraps {
        NSTextField::wrappingLabelWithString(&text, mtm)
    } else {
        NSTextField::labelWithString(&text, mtm)
    };
    label.setFont(Some(font));
    if wraps {
        // The mode that truncates keeps everything on one line; the cell ends the last one in "…".
        label.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
        if let Some(cell) = label.cell() {
            cell.setTruncatesLastVisibleLine(true);
        }
    } else {
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    }
    label
}

pub struct Bubble {
    panel: Retained<NSPanel>,
    view: Retained<BubbleView>,
    size: [f64; 2],
}

impl Bubble {
    /// Its buttons work again after a choice that was given up.
    pub fn open_again(&self) {
        self.view.open_again();
    }

    /// Made hidden; [`Bubble::show`] puts it on screen.
    pub fn new(
        mtm: MainThreadMarker,
        text: &BubbleText,
        on_choice: impl Fn(BubbleChoice) + 'static,
    ) -> Self {
        let view = BubbleView::alloc(mtm).set_ivars(Ivars {
            on_choice: Box::new(on_choice),
            chosen: Cell::new(false),
            buttons: RefCell::default(),
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<BubbleView> = unsafe {
            msg_send![super(view), initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(scaled(WIDTH), 100.0))]
        };
        let inner = scaled(WIDTH) - 2.0 * scaled(PADDING);
        let mut y = scaled(PADDING);
        let place = |item: &NSView, height: f64, y: &mut f64| {
            item.setFrame(NSRect::new(
                NSPoint::new(scaled(PADDING), *y),
                NSSize::new(inner, height),
            ));
            *y += height + scaled(GAP);
        };

        let caption = label(
            mtm,
            &text.caption,
            &NSFont::systemFontOfSize(scaled(11.0)),
            false,
        );
        caption.setTextColor(Some(&shade(|g| g.muted)));
        view.addSubview(&caption);
        place(&caption, caption.fittingSize().height, &mut y);
        let title = label(
            mtm,
            &text.title,
            &rounded(scaled(17.0), Weight::Heavy),
            false,
        );
        title.setTextColor(Some(&shade(|g| g.ink)));
        view.addSubview(&title);
        place(&title, title.fittingSize().height, &mut y);
        if !text.summary.is_empty() {
            // SAFETY: a constant exported by AppKit.
            let regular = unsafe { NSFontWeightRegular };
            let font = NSFont::monospacedSystemFontOfSize_weight(scaled(11.5), regular);
            let summary = label(mtm, &text.summary, &font, true);
            let room = inner - 2.0 * scaled(INSET);
            summary.setTextColor(Some(&shade(|g| g.ink)));
            summary.setMaximumNumberOfLines(SUMMARY_LINES);
            summary.setPreferredMaxLayoutWidth(room);
            summary.setSelectable(false);
            if !text.detail.is_empty() {
                summary.setToolTip(Some(&NSString::from_str(&text.detail)));
            }
            let height = summary.fittingSize().height;
            y += scaled(GAP) / 2.0;
            let back = plate(mtm, |g| g.soft, 12.0);
            view.addSubview(&back);
            view.addSubview(&summary);
            summary.setFrame(NSRect::new(
                NSPoint::new(scaled(PADDING + INSET), y + scaled(INSET) * 0.8),
                NSSize::new(room, height),
            ));
            place(&back, height + scaled(INSET) * 1.6, &mut y);
        }
        if !text.warning.is_empty() {
            let warning = label(
                mtm,
                &text.warning,
                &NSFont::boldSystemFontOfSize(scaled(11.0)),
                true,
            );
            warning.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
            warning.setMaximumNumberOfLines(2);
            warning.setPreferredMaxLayoutWidth(inner);
            warning.setTextColor(Some(&shade(|g| g.danger)));
            view.addSubview(&warning);
            place(&warning, warning.fittingSize().height, &mut y);
        }
        y += scaled(GAP);
        // Deny and Allow on one row, Allow at the right as macOS puts the default.
        let half = (inner - scaled(GAP)) / 2.0;
        let deny = view.button(&text.deny, sel!(chooseDeny:), BubbleChoice::Deny);
        deny.setFrame(NSRect::new(
            NSPoint::new(scaled(PADDING), y),
            NSSize::new(half, scaled(BUTTON_HEIGHT)),
        ));
        let allow = view.button(&text.allow, sel!(chooseAllow:), BubbleChoice::Allow);
        allow.setFrame(NSRect::new(
            NSPoint::new(scaled(PADDING) + half + scaled(GAP), y),
            NSSize::new(half, scaled(BUTTON_HEIGHT)),
        ));
        allow.setKeyEquivalent(&NSString::from_str("\r"));
        y += scaled(BUTTON_HEIGHT) + scaled(GAP);
        for (index, suggestion) in text.suggestions.iter().enumerate() {
            let choice = BubbleChoice::Suggestion(index);
            let button = view.button(suggestion, sel!(chooseSuggestion:), choice);
            place(&button, scaled(BUTTON_HEIGHT), &mut y);
        }
        let size = [scaled(WIDTH), (y - scaled(GAP) + scaled(PADDING)).ceil()];
        view.setFrameSize(NSSize::new(size[0], size[1]));

        let panel = floating_panel(
            mtm,
            Rect {
                x: 0.0,
                y: 0.0,
                w: size[0],
                h: size[1],
            },
        );
        let size = dress(&panel, size, &view, text.pet.as_ref());
        Self { panel, view, size }
    }

    /// Width and height in points.
    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// At this place, in top-left coordinates, without taking the keyboard.
    pub fn show(&self, frame: Rect) {
        let mtm = self.view.mtm();
        let frame = to_appkit(with_shadow(frame), mtm);
        // It follows the pet frame by frame: nothing to do when it is already there.
        if self.panel.isVisible() && self.panel.frame() == frame {
            return;
        }
        let comes = !self.panel.isVisible();
        self.panel.setFrame_display(frame, true);
        self.panel.orderFrontRegardless();
        if comes {
            enter(&self.panel);
        }
    }

    pub fn close(&self) {
        self.panel.orderOut(None);
    }

    pub fn set_on_top(&self, on_top: bool) {
        super::panel::set_on_top(&self.panel, on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.panel.isVisible()
    }

    pub fn is_key(&self) -> bool {
        self.panel.isKeyWindow()
    }

    /// As if the owner clicked this button.
    pub fn click(&self, choice: BubbleChoice) {
        let buttons = self.view.ivars().buttons.borrow().clone();
        if let Some((_, button)) = buttons.iter().find(|(own, _)| *own == choice) {
            // SAFETY: the button's target is the view, alive as long as `self`.
            unsafe { button.performClick(None) };
        }
    }
}

impl Drop for Bubble {
    fn drop(&mut self) {
        self.panel.orderOut(None);
    }
}
