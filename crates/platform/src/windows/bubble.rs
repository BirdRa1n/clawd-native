//! A bubble beside the pet that asks the owner something, with a few buttons.
//!
//! It never takes the keyboard: a click on a button answers without leaving the app in front.

use super::kit::{BIG, BODY, Back, CAPTION, Control, Event, Kind, WARNING, Words};
use super::main_loop::MainThreadMarker;
use super::popup::{Placed, Popup};
use super::scale::{scaled, text_scale};
use crate::{BubbleChoice, BubbleText, Rect};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub(super) const WIDTH: f64 = 340.0;
pub(super) const PADDING: f64 = 14.0;
pub(super) const GAP: f64 = 6.0;
pub(super) const BUTTON_HEIGHT: f64 = 28.0;
const SUMMARY_LINES: u32 = 4;

struct Shared {
    on_choice: Box<dyn Fn(BubbleChoice)>,
    /// Only the first click counts.
    chosen: Cell<bool>,
    buttons: RefCell<Vec<(BubbleChoice, Control)>>,
}

impl Shared {
    fn choose(&self, choice: BubbleChoice) {
        if self.chosen.replace(true) {
            return;
        }
        for (_, button) in self.buttons.borrow().iter() {
            button.enable(false);
        }
        (self.on_choice)(choice);
    }
}

pub struct Bubble {
    popup: Popup,
    shared: Rc<Shared>,
    placed: Rc<Placed>,
    words: f64,
    size: [f64; 2],
}

impl Bubble {
    /// Made hidden; [`Bubble::show`] puts it on screen.
    pub fn new(
        mtm: MainThreadMarker,
        text: &BubbleText,
        on_choice: impl Fn(BubbleChoice) + 'static,
    ) -> Self {
        let popup = Popup::new(mtm, [scaled(WIDTH), 100.0], |_| false);
        let shared = Rc::new(Shared {
            on_choice: Box::new(on_choice),
            chosen: Cell::new(false),
            buttons: RefCell::default(),
        });
        let placed = Rc::new(Placed::default());
        let inner = scaled(WIDTH) - 2.0 * scaled(PADDING);
        let scale = popup.scale();
        let mut y = scaled(PADDING);
        let mut label = |words: Words, text: &str, lines| {
            let height = words.height(text, inner / text_scale(), scale * text_scale(), lines)
                * text_scale();
            let control = Control::new(popup.window(), Kind::Label(words), Back::Card, text);
            let area = Rect {
                x: scaled(PADDING),
                y,
                w: inner,
                h: height,
            };
            placed.add(&control, area);
            y += height + scaled(GAP);
            control
        };
        label(CAPTION, &text.caption, None);
        label(BIG, &text.title, None);
        if !text.summary.is_empty() {
            let summary = label(BODY.wrapped(), &text.summary, Some(SUMMARY_LINES));
            // Someone listens: otherwise the pointer would go through it, and show no hint.
            let summary = summary.on(|_| {});
            popup.hints.set(summary.window(), &text.detail);
        }
        if !text.warning.is_empty() {
            label(WARNING.wrapped(), &text.warning, Some(2));
        }
        y += scaled(GAP);
        let add = |choice, title: &str, area| {
            let own: Weak<Shared> = Rc::downgrade(&shared);
            let strong = choice == BubbleChoice::Allow;
            let kind = Kind::Button { strong };
            let button = Control::new(popup.window(), kind, Back::Card, title).on(move |event| {
                if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                    shared.choose(choice);
                }
            });
            placed.add(&button, area);
            shared.buttons.borrow_mut().push((choice, button));
        };
        // Deny and Allow on one row, as on macOS: the owner's hand finds them where they were.
        let half = (inner - scaled(GAP)) / 2.0;
        let row = |x: f64, y: f64, w: f64| Rect {
            x: scaled(PADDING) + x,
            y,
            w,
            h: scaled(BUTTON_HEIGHT),
        };
        add(BubbleChoice::Deny, &text.deny, row(0.0, y, half));
        let right = half + scaled(GAP);
        add(BubbleChoice::Allow, &text.allow, row(right, y, half));
        y += scaled(BUTTON_HEIGHT) + scaled(GAP);
        for (index, suggestion) in text.suggestions.iter().enumerate() {
            let choice = BubbleChoice::Suggestion(index);
            add(choice, suggestion, row(0.0, y, inner));
            y += scaled(BUTTON_HEIGHT) + scaled(GAP);
        }
        let size = [scaled(WIDTH), (y - scaled(GAP) + scaled(PADDING)).ceil()];
        placed.fit(scale, text_scale());
        Self {
            popup,
            shared,
            placed,
            words: text_scale(),
            size,
        }
    }

    /// Its buttons work again after a choice that was given up.
    pub fn open_again(&self) {
        self.shared.chosen.set(false);
        for (_, button) in self.shared.buttons.borrow().iter() {
            button.enable(true);
        }
    }

    /// Width and height in points.
    pub fn size(&self) -> [f64; 2] {
        self.size
    }

    /// At this place, in top-left coordinates, without taking the keyboard.
    pub fn show(&self, frame: Rect) {
        self.popup
            .show(frame, |scale| self.placed.fit(scale, self.words));
    }

    pub fn close(&self) {
        self.popup.close();
    }

    pub fn set_on_top(&self, on_top: bool) {
        self.popup.set_on_top(on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.popup.is_visible()
    }

    pub fn is_key(&self) -> bool {
        self.popup.is_key()
    }

    /// As if the owner clicked this button.
    pub fn click(&self, choice: BubbleChoice) {
        let buttons = self.shared.buttons.borrow().clone();
        if let Some((_, button)) = buttons.iter().find(|(own, _)| *own == choice) {
            button.press();
        }
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.popup.window() as isize
    }
}
