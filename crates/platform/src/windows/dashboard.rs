//! The Dashboard's window: a column of cards with their buttons, a name that can be typed on
//! each, and the keys of quick select.

use super::kit::{self, Back, Control, Event, Ink, Kind, Side, Words, is_down, words};
use super::main_loop::MainThreadMarker;
use super::screen::{Mark, Said, Screen, put};
use super::text::{BOLD, HEAVY, REGULAR, sign};
use crate::screens::board_shape;
use crate::{Board, Card, CardAction, DashboardEvent, Rect};
use clawd_core::dashboard::DigitKey;
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_TAB,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HWND_TOP, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WM_KEYDOWN, WM_KEYUP,
};

const MARGIN: f64 = 16.0;
const PADDING: f64 = 14.0;
const GAP: f64 = 8.0;
const ICON: f64 = 32.0;
const DOT: f64 = 7.0;
const SMALL_BUTTON: f64 = 22.0;
const BUTTON: f64 = 30.0;
/// Under this width a card's button goes below its words.
const WIDE: f64 = 400.0;

const TITLE: Words = words(14.0, BOLD, Ink::Text);
const LINE: Words = words(12.0, REGULAR, Ink::Muted);
const TAG: Words = Words {
    fixed: true,
    ..words(10.0, REGULAR, Ink::Faint)
};
const HEADING: Words = words(12.0, BOLD, Ink::Muted);
const NOTICE: Words = words(12.0, REGULAR, Ink::Text).at(Side::Middle);

/// The digit of a key, by its place on the keyboard: a layout may need Shift for it.
fn digit_of(message: &MSG) -> Option<DigitKey> {
    const KEYPAD: [u32; 9] = [0x4F, 0x50, 0x51, 0x4B, 0x4C, 0x4D, 0x47, 0x48, 0x49];
    let l = message.lParam as u32;
    let (scan, extended) = (l >> 16 & 0xff, l & 1 << 24 != 0);
    if (0x02..=0x0A).contains(&scan) {
        let digit = scan as u8 - 1;
        return Some(DigitKey {
            digit,
            keypad: false,
        });
    }
    // The arrows have the same places as these, and say so.
    let at = KEYPAD.iter().position(|it| *it == scan && !extended)?;
    Some(DigitKey {
        digit: at as u8 + 1,
        keypad: true,
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Main,
    Second,
    Rename,
    Hide,
}

struct CardView {
    heading: Vec<(Control, Words)>,
    tag: Control,
    rename: Option<Control>,
    hide: Option<Control>,
    title: Control,
    /// Where the title is, for the field over it.
    title_at: Cell<Rect>,
    lines: Vec<Control>,
    buttons: Vec<Control>,
    picker: Option<(Control, Control)>,
}

#[derive(Default)]
struct Built {
    board: Board,
    empty: Vec<(Control, Words)>,
    cards: Vec<CardView>,
}

struct Editing {
    session: String,
    before: String,
    field: Control,
}

struct Shared {
    mtm: MainThreadMarker,
    on_event: Box<dyn Fn(DashboardEvent)>,
    screen: OnceCell<Screen>,
    built: RefCell<Built>,
    editing: RefCell<Option<Editing>>,
    notice: OnceCell<Control>,
}

impl CardView {
    fn controls(&self) -> Vec<&Control> {
        let mut all: Vec<&Control> = self.heading.iter().map(|(it, _)| it).collect();
        all.extend([&self.title, &self.tag]);
        all.extend(self.all_buttons());
        all.extend(&self.lines);
        if let Some((words, choice)) = &self.picker {
            all.extend([words, choice]);
        }
        all
    }

    fn all_buttons(&self) -> impl Iterator<Item = &Control> {
        (self.buttons.iter()).chain(&self.rename).chain(&self.hide)
    }

    /// Returns the card's height, with its heading.
    fn lay_out(&self, card: &Card, fit: &Fit, y: f64, width: f64, marks: &mut Vec<Mark>) -> f64 {
        let mut top = y;
        for (control, words) in &self.heading {
            let height = fit.height(*words, &control.text(), width);
            fit.put(control, MARGIN, top, width, height);
            top += height + 2.0;
        }
        if !self.heading.is_empty() {
            top += GAP - 2.0;
        }
        top - y + self.lay_out_card(card, fit, top, width, marks)
    }

    fn lay_out_card(
        &self,
        card: &Card,
        fit: &Fit,
        y: f64,
        width: f64,
        marks: &mut Vec<Mark>,
    ) -> f64 {
        let (x, size) = (MARGIN, fit.size);
        // The card goes behind what is on it.
        let first = marks.len();
        let icon = ICON * size;
        let has_icon = !card.initials.is_empty();
        let left = x
            + PADDING
            + if has_icon || card.digit.is_some() {
                icon + PADDING
            } else {
                0.0
            };
        let right = x + width - PADDING;
        let mut end = right;
        for button in [&self.hide, &self.rename].into_iter().flatten() {
            let side = SMALL_BUTTON * size;
            end -= side;
            fit.put(button, end, y + PADDING - 3.0, side, side);
        }
        let tag = TAG.width(&card.tag, fit.dense()) * size + 2.0;
        let title = fit.height(TITLE, "", 0.0);
        end -= tag;
        fit.put(&self.tag, end, y + PADDING, tag, title);
        let mut at = y + PADDING;
        let title_at = Rect {
            x: left,
            y: at,
            w: (end - GAP - left).max(20.0),
            h: title,
        };
        self.title_at.set(title_at);
        // A card may have nothing but a button, which an empty title would cover.
        let is_bare = card.title.is_empty() && card.tag.is_empty();
        if is_bare {
            self.title.show(false);
            self.tag.show(false);
        } else {
            fit.put(&self.title, title_at.x, title_at.y, title_at.w, title);
            at += title + 3.0;
        }

        let tall = BUTTON * size;
        let wide = |button: &Control| {
            let title = words(kit::BUTTON_SIZE, BOLD, Ink::Text);
            title.width(&button.text(), fit.dense()) * size + 30.0
        };
        let widest = self.buttons.iter().map(wide).fold(0.0, f64::max);
        let stacked = self.buttons.len() as f64 * (tall + 4.0);
        let beside = width >= WIDE * size;
        let words_end = if beside && !self.buttons.is_empty() {
            right - widest - GAP
        } else {
            right
        };
        let line = fit.height(LINE, "", 0.0);
        for (place, control) in self.lines.iter().enumerate() {
            let mut start = left;
            if place == 0 && !card.gone && !card.plain {
                let dot = Rect {
                    x: left + 1.0,
                    y: at + (line - DOT) / 2.0,
                    w: DOT,
                    h: DOT,
                };
                marks.push(Mark::Dot(dot, card.badge));
                start += DOT + 6.0;
            }
            fit.put(control, start, at, words_end - start, line);
            at += line + 1.0;
        }
        if let (Some((label, choice)), Some(picker)) = (&self.picker, &card.picker) {
            at += 4.0;
            let named = LINE.width(&picker.label, fit.dense()) * size + 2.0;
            let start = left + named + 6.0;
            fit.put(label, left, at, named, tall);
            let own = choice_width(&picker.options, fit);
            fit.put(choice, start, at, own.min(words_end - start), tall);
            at += tall;
        }
        if !beside && !self.buttons.is_empty() {
            at += 5.0;
            let mut start = left;
            for button in &self.buttons {
                let own = wide(button).min(right - left);
                if start > left && start + own > right {
                    (start, at) = (left, at + tall + 4.0);
                }
                fit.put(button, start, at, own, tall);
                start += own + 6.0;
            }
            at += tall;
        }
        let least = if has_icon { icon + 2.0 * PADDING } else { 0.0 };
        let mut height = (at + PADDING - y).max(least);
        if beside && !self.buttons.is_empty() {
            // Under the small buttons in the corner.
            let corner = if self.hide.is_some() || !card.tag.is_empty() {
                title + 6.0
            } else {
                0.0
            };
            height = height.max(corner + stacked - 4.0 + 2.0 * PADDING);
            let mut under = y + height - PADDING;
            for button in &self.buttons {
                let own = wide(button);
                under -= tall;
                fit.put(button, right - own, under, own, tall);
                under -= 4.0;
            }
        }
        if has_icon {
            let area = Rect {
                x: x + PADDING,
                y: y + (height - icon) / 2.0,
                w: icon,
                h: icon,
            };
            marks.push(Mark::Letters(area, card.initials.clone(), size));
        }
        if let Some(digit) = card.digit {
            let side = 18.0 * size;
            let area = Rect {
                x: x + 5.0,
                y: y + 5.0,
                w: side,
                h: side,
            };
            marks.push(Mark::Digit(area, digit, card.gone, size));
        }
        let back = Rect {
            x,
            y,
            w: width,
            h: height,
        };
        marks.insert(first, Mark::Card(back));
        height
    }

    fn say(&self, hints: &super::tooltip::Hints, card: &Card, words: &crate::CardWords) {
        let tell = |label: &Control, text: &str| {
            if label.text() != text {
                label.set_text(text);
                hints.set(label.window(), text);
            }
        };
        tell(&self.title, &card.title);
        for (line, text) in self.lines.iter().zip(&card.lines) {
            tell(line, text);
        }
        // The same words on every card: screen readers add whose they are.
        for button in &self.buttons {
            button.set_name(&format!("{}, {}", button.text(), card.title));
        }
        for (button, what) in [(&self.rename, &words.rename), (&self.hide, &words.hide)] {
            if let Some(button) = button {
                button.set_name(&format!("{what}, {}", card.title));
            }
        }
        if let (Some((_, choice)), Some(picker)) = (&self.picker, &card.picker) {
            let picked = picker.options.get(picker.picked);
            let picked = picked.map(String::as_str).unwrap_or_default();
            choice.set_text(picked);
            choice.set_name(&format!("{}, {}, {picked}", picker.label, card.title));
        }
    }
}

fn choice_width(options: &[String], fit: &Fit) -> f64 {
    let font = words(13.0, REGULAR, Ink::Text);
    let widest = (options.iter())
        .map(|it| font.width(it, fit.dense()) * fit.size)
        .fold(0.0, f64::max);
    widest + 44.0
}

/// How points become pixels, and how large the words are.
struct Fit {
    scale: f64,
    size: f64,
}

impl Fit {
    fn dense(&self) -> f64 {
        self.scale * self.size
    }

    fn height(&self, words: Words, text: &str, width: f64) -> f64 {
        words.height(text, width / self.size, self.dense(), None) * self.size
    }

    fn put(&self, control: &Control, x: f64, y: f64, w: f64, h: f64) {
        put(control, x, y, w, h, self.scale, self.size);
    }
}

impl Shared {
    fn tell(&self, event: DashboardEvent) {
        (self.on_event)(event);
    }

    fn screen(&self) -> &Screen {
        self.screen.get().expect("set when made")
    }

    /// Whether the key was for it.
    fn key(&self, message: &MSG) -> bool {
        let down = message.message == WM_KEYDOWN;
        if !down && message.message != WM_KEYUP {
            return false;
        }
        let key = message.wParam as u16;
        if self.editing.borrow().is_some() {
            match key {
                VK_RETURN | VK_ESCAPE if down => self.end_edit(key == VK_RETURN),
                _ => return false,
            }
            return true;
        }
        let (quick, digits) = {
            let built = self.built.borrow();
            (built.board.quick, built.board.digits)
        };
        // A key that goes up counts even so: it was held.
        if down && (is_down(VK_CONTROL) || is_down(VK_MENU)) {
            return false;
        }
        if quick && down && matches!(key, VK_ESCAPE | VK_TAB) {
            self.tell(DashboardEvent::Cancel);
            return true;
        }
        let Some(key) = digit_of(message).filter(|_| digits) else {
            return false;
        };
        let repeat = down && message.lParam & 1 << 30 != 0;
        self.tell(DashboardEvent::Digit { key, down, repeat });
        true
    }

    fn card(&self, session: &str) -> Option<(usize, Card)> {
        let built = self.built.borrow();
        let mut cards = built.board.cards.iter().enumerate();
        let (at, card) = cards.find(|(_, card)| card.session == session)?;
        Some((at, card.clone()))
    }

    fn pressed(&self, session: &str, part: Part) {
        let Some((_, card)) = self.card(session) else {
            return;
        };
        let action = match part {
            Part::Rename => return self.edit(session),
            Part::Hide => CardAction::Hide,
            Part::Main | Part::Second => {
                match card.buttons.get(usize::from(part == Part::Second)) {
                    Some(button) => button.action,
                    None => return,
                }
            }
        };
        let session = card.session;
        self.tell(DashboardEvent::Pressed { session, action });
    }

    fn picked(&self, session: &str, option: usize) {
        // Shown at once; the caller says again what there is.
        {
            let mut built = self.built.borrow_mut();
            let Some(at) = (built.board.cards.iter()).position(|it| it.session == session) else {
                return;
            };
            if let Some(picker) = &mut built.board.cards[at].picker {
                picker.picked = option;
                let text = picker.options.get(option).cloned().unwrap_or_default();
                if let Some((_, choice)) = &built.cards[at].picker {
                    choice.set_text(&text);
                }
            }
        }
        let session = session.to_owned();
        self.tell(DashboardEvent::Picked { session, option });
    }

    fn open_choice(&self, session: &str) {
        let found = self.card(session).and_then(|(at, card)| {
            let choice = self
                .built
                .borrow()
                .cards
                .get(at)?
                .picker
                .as_ref()?
                .1
                .clone();
            Some((choice, card.picker?))
        });
        if let Some((choice, picker)) = found
            && let Some(option) = kit::choose(self.mtm, &choice, &picker.options, picker.picked)
        {
            self.picked(session, option);
        }
    }

    /// Puts a field over the title of this session's card.
    fn edit(self: &Shared, session: &str) {
        let Some((at, card)) = self
            .card(session)
            .filter(|(_, card)| !card.gone && !card.plain)
        else {
            return;
        };
        self.end_edit(true);
        let kind = Kind::Field {
            many: false,
            secret: false,
        };
        let field = Control::new(self.screen().page(), kind, Back::Card, &card.title);
        {
            let built = self.built.borrow();
            field.set_placeholder(&built.board.words.name);
            built.cards[at].title.show(false);
        }
        self.editing.replace(Some(Editing {
            session: card.session,
            before: card.title,
            field: field.clone(),
        }));
        self.place_field();
        field.focus();
        field.select_all();
        self.tell(DashboardEvent::Editing);
    }

    fn place_field(&self) {
        let editing = self.editing.borrow();
        let Some(editing) = &*editing else { return };
        let built = self.built.borrow();
        let at = (built.board.cards.iter()).position(|it| it.session == editing.session);
        let Some(view) = at.and_then(|at| built.cards.get(at)) else {
            return;
        };
        let title = view.title_at.get();
        let area = Rect {
            x: title.x - 6.0,
            y: title.y - 5.0,
            w: title.w + 6.0,
            h: title.h + 10.0,
        };
        let size = built.board.scale;
        editing.field.place(area, self.screen().scale(), size);
    }

    fn end_edit(&self, keep: bool) {
        // Taken first: letting the field go ends the edit again.
        let Some(editing) = self.editing.take() else {
            return;
        };
        let typed = editing.field.text();
        let name = (keep && typed != editing.before).then_some(typed);
        let title = self.card(&editing.session).and_then(|(at, _)| {
            let built = self.built.borrow();
            Some(built.cards.get(at)?.title.clone())
        });
        title.inspect(|title| title.show(true));
        self.screen().leave_controls();
        editing.field.remove();
        let session = editing.session;
        self.tell(DashboardEvent::Named { session, name });
    }

    fn lay_out(&self) {
        let Some(screen) = self.screen.get() else {
            return;
        };
        {
            let Ok(built) = self.built.try_borrow() else {
                return;
            };
            let fit = Fit {
                scale: screen.scale(),
                size: built.board.scale.max(0.1),
            };
            screen.lay_out(|width| built.lay_out(&fit, width));
        }
        self.place_notice();
        self.place_field();
    }

    fn place_notice(&self) {
        let (Some(notice), Some(screen)) = (self.notice.get(), self.screen.get()) else {
            return;
        };
        let words = self.built.borrow().board.notice.clone();
        notice.show(words.is_some());
        let Some(words) = words else { return };
        notice.set_name(&words);
        screen.hints.set(notice.window(), &words);
        let size = self.built.borrow().board.scale;
        let [w, h] = screen.size();
        let tall = NOTICE.height("", 0.0, screen.scale() * size, None) * size + 14.0;
        let y = h - tall - 10.0;
        put(
            notice,
            MARGIN,
            y,
            w - 2.0 * MARGIN,
            tall,
            screen.scale(),
            size,
        );
        notice.redraw();
    }
}

impl Built {
    fn lay_out(&self, fit: &Fit, width: f64) -> (f64, Vec<Mark>) {
        let inner = width - 2.0 * MARGIN;
        let mut marks = Vec::new();
        let mut y = GAP / 2.0;
        if !self.empty.is_empty() {
            y += 40.0;
        }
        for (control, words) in &self.empty {
            let height = fit.height(*words, &control.text(), inner);
            fit.put(control, MARGIN, y, inner, height);
            y += height + GAP;
        }
        if !self.empty.is_empty() {
            y += 24.0;
        }
        for (view, card) in self.cards.iter().zip(&self.board.cards) {
            y += view.lay_out(card, fit, y, inner, &mut marks) + GAP;
        }
        let notice = if self.board.notice.is_some() {
            40.0
        } else {
            0.0
        };
        (y + MARGIN - GAP + notice, marks)
    }
}

fn build_card(own: &Weak<Shared>, screen: &Screen, card: &Card, board: &Board) -> CardView {
    let page = screen.page();
    let hints = &screen.hints;
    let live = !card.gone && !card.plain;
    let label = |words: Words, text: &str, back| {
        let label = Control::new(page, Kind::Label(words), back, text).on(|_| {});
        hints.set(label.window(), text);
        label
    };
    let button = |kind: Kind, title: &str, part: Part| {
        let (own, session) = (own.clone(), card.session.clone());
        Control::new(page, kind, Back::Card, title).on(move |event| {
            if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                shared.pressed(&session, part);
            }
        })
    };
    let heading = (card.heading.iter().flatten().enumerate())
        .filter(|(_, text)| !text.is_empty())
        .map(|(place, text)| {
            let words = if place == 0 { HEADING } else { LINE };
            (label(words.wrapped(), text, Back::Window), words.wrapped())
        })
        .collect();
    let title = Control::new(page, Kind::Label(TITLE), Back::Card, &card.title);
    hints.set(title.window(), &card.title);
    let (whose, session) = (own.clone(), card.session.clone());
    let title = title.on(move |event| {
        if let (Event::Twice, Some(shared)) = (event, whose.upgrade()) {
            shared.edit(&session);
        }
    });
    let buttons = (card.buttons.iter().take(2).enumerate())
        .map(|(place, it)| {
            let part = [Part::Main, Part::Second][place];
            let button = button(Kind::Button { strong: false }, &it.title, part);
            button.enable(it.ready);
            button
        })
        .collect();
    let small = |sign: &str, says: &str, part| {
        live.then(|| {
            let button = button(Kind::Bare, sign, part);
            hints.set(button.window(), says);
            button
        })
    };
    let lines = card
        .lines
        .iter()
        .map(|it| label(LINE, it, Back::Card))
        .collect();
    let picker = card.picker.as_ref().map(|it| {
        let (own, session) = (own.clone(), card.session.clone());
        let choice = Control::new(page, Kind::Choice, Back::Card, "").on(move |event| {
            if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                shared.open_choice(&session);
            }
        });
        (label(LINE, &it.label, Back::Card), choice)
    });
    let view = CardView {
        heading,
        tag: Control::new(page, Kind::Label(TAG), Back::Card, &card.tag),
        rename: small(sign::PENCIL, &board.words.rename, Part::Rename),
        hide: small(sign::CROSS, &board.words.hide, Part::Hide),
        title,
        title_at: Cell::default(),
        lines,
        buttons,
        picker,
    };
    view.say(hints, card, &board.words);
    view
}

fn build(own: &Weak<Shared>, screen: &Screen, board: &Board) -> Built {
    let empty = if board.cards.iter().all(|card| card.plain) {
        (board.empty.iter().enumerate())
            .map(|(at, text)| {
                let words = if at == 0 {
                    words(17.0, HEAVY, Ink::Text)
                } else {
                    words(13.0, REGULAR, Ink::Muted)
                };
                let words = words.wrapped().at(Side::Middle);
                let kind = Kind::Label(words);
                (Control::new(screen.page(), kind, Back::Window, text), words)
            })
            .collect()
    } else {
        Vec::new()
    };
    Built {
        empty,
        cards: (board.cards.iter())
            .map(|card| build_card(own, screen, card, board))
            .collect(),
        board: board.clone(),
    }
}

pub struct Dashboard {
    shared: Rc<Shared>,
}

impl Dashboard {
    /// Made hidden and empty, at `frame`. It never gets smaller than `least`.
    pub fn new(
        mtm: MainThreadMarker,
        frame: Rect,
        least: [f64; 2],
        on_event: impl Fn(DashboardEvent) + 'static,
    ) -> Self {
        let shared = Rc::new(Shared {
            mtm,
            on_event: Box::new(on_event),
            screen: OnceCell::new(),
            built: RefCell::default(),
            editing: RefCell::default(),
            notice: OnceCell::new(),
        });
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let said = move |said| {
            let Some(shared) = own.upgrade().filter(|it| it.screen.get().is_some()) else {
                return;
            };
            match said {
                Said::Resized => shared.lay_out(),
                Said::LeftKeyboard => shared.tell(DashboardEvent::LeftKeyboard),
                Said::Closing => {
                    // What was being typed counts.
                    shared.end_edit(true);
                    shared.tell(DashboardEvent::Closed(shared.screen().frame()));
                }
            }
        };
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let key = move |message: &MSG| own.upgrade().is_some_and(|it| it.key(message));
        let screen = Screen::new(mtm, "", frame, least, 0.0, said, key);
        // Over the end of the list, so that the cards stay where they are.
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let notice = Control::new(screen.window(), Kind::Drawing, Back::Window, "").drawn_by(
            move |canvas, [x, y], [w, h], scale| {
                let Some(shared) = own.upgrade() else { return };
                let board = &shared.built.borrow().board;
                let palette = super::palette::Palette::now();
                let area = [-x, -y, w, h];
                canvas.fill_round(area, 12.0 * scale, palette.card);
                canvas.stroke_round(area, 12.0 * scale, palette.accent, scale);
                let words = board.notice.as_deref().unwrap_or_default();
                let font = NOTICE.font(scale * board.scale);
                let how = super::text::ONE_LINE | super::text::DT_CENTER;
                let room = [8.0 * scale - x, -y, w - 16.0 * scale, h];
                canvas.text(words, font, room, how, palette.text);
            },
        );
        notice.show(false);
        // SAFETY: our own window, over its neighbour.
        unsafe {
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            SetWindowPos(notice.window(), HWND_TOP, 0, 0, 0, 0, how);
        }
        let _ = shared.notice.set(notice);
        let _ = shared.screen.set(screen);
        Self { shared }
    }

    /// Shows this. While a name is typed, nothing moves unless its session is gone.
    pub fn show(&self, board: &Board) {
        let shared = &self.shared;
        let screen = shared.screen();
        let title = if board.count.is_empty() {
            board.title.clone()
        } else {
            format!("{} — {}", board.title, board.count)
        };
        screen.set_title(&title);
        screen.show_title(&title);
        let editing = {
            let editing = shared.editing.borrow();
            editing.as_ref().map(|it| it.session.clone())
        };
        if let Some(session) = editing {
            if (board.cards.iter()).any(|card| card.session == session && !card.gone) {
                shared
                    .built
                    .borrow_mut()
                    .board
                    .notice
                    .clone_from(&board.notice);
                shared.place_notice();
                return;
            }
            shared.end_edit(false);
        }
        let same = board_shape(&shared.built.borrow().board) == board_shape(board);
        if same {
            let noticed = {
                let mut built = shared.built.borrow_mut();
                let cards = built.board.cards.iter().zip(&board.cards);
                for (view, (old, new)) in built.cards.iter().zip(cards) {
                    if old != new {
                        view.say(&screen.hints, new, &board.words);
                    }
                }
                // The dots have the colours of what each does now.
                let mut badges = (board.cards.iter())
                    .filter(|card| !card.gone && !card.plain && !card.lines.is_empty())
                    .map(|card| card.badge);
                let mut marks = screen.marks();
                for mark in &mut marks {
                    if let (Mark::Dot(_, badge), Some(new)) = (mark, badges.next()) {
                        *badge = new;
                    }
                }
                screen.set_marks(marks);
                let noticed = built.board.notice != board.notice;
                let appears = built.board.notice.is_some() != board.notice.is_some();
                built.board = board.clone();
                (noticed, appears)
            };
            match noticed {
                (_, true) => shared.lay_out(),
                (true, _) => shared.place_notice(),
                _ => {}
            }
            return;
        }
        let focused = self.focused();
        screen.leave_controls();
        let built = build(&Rc::downgrade(shared), screen, board);
        let old = shared.built.replace(built);
        for (label, _) in &old.empty {
            label.remove();
        }
        for control in old.cards.iter().flat_map(CardView::controls) {
            screen.hints.set(control.window(), "");
            control.remove();
        }
        shared.lay_out();
        if let Some((session, part)) = focused
            && let Some(button) = self.button(&session, part)
        {
            button.focus();
        }
    }

    fn button(&self, session: &str, part: Part) -> Option<Control> {
        let built = self.shared.built.borrow();
        let at = (built.board.cards.iter()).position(|card| card.session == session)?;
        let view = built.cards.get(at)?;
        match part {
            Part::Main => view.buttons.first().cloned(),
            Part::Second => view.buttons.get(1).cloned(),
            Part::Rename => view.rename.clone(),
            Part::Hide => view.hide.clone(),
        }
    }

    /// The button that has the keyboard.
    fn focused(&self) -> Option<(String, Part)> {
        let built = self.shared.built.borrow();
        let parts = [Part::Main, Part::Second, Part::Rename, Part::Hide];
        built
            .board
            .cards
            .iter()
            .zip(&built.cards)
            .find_map(|(card, view)| {
                let buttons = [
                    view.buttons.first(),
                    view.buttons.get(1),
                    view.rename.as_ref(),
                    view.hide.as_ref(),
                ];
                let at = (buttons.iter()).position(|it| it.is_some_and(Control::has_focus))?;
                Some((card.session.clone(), parts[at]))
            })
    }

    /// In front with the keyboard.
    pub fn open(&self) {
        let screen = self.shared.screen();
        if !screen.is_visible() {
            screen.page_comes(0.0, 18.0);
        }
        screen.open();
    }

    /// Gives the keyboard back to the window that had it, and stays on screen.
    pub fn let_keyboard_go(&self) {
        self.shared.screen().let_keyboard_go();
    }

    /// As its close button.
    pub fn close(&self) {
        self.shared.screen().close();
    }

    pub fn is_visible(&self) -> bool {
        self.shared.screen().is_visible()
    }

    pub fn has_keyboard(&self) -> bool {
        self.shared.screen().has_keyboard()
    }

    pub fn is_editing(&self) -> bool {
        self.shared.editing.borrow().is_some()
    }

    pub fn frame(&self) -> Rect {
        self.shared.screen().frame()
    }

    /// The titles and lines on screen, for tests.
    pub fn words(&self) -> Vec<Vec<String>> {
        let built = self.shared.built.borrow();
        let card = |card: &CardView| {
            let fields = std::iter::once(&card.title).chain(&card.lines);
            fields.map(Control::text).collect()
        };
        built.cards.iter().map(card).collect()
    }

    /// As if the owner pressed this button. Returns what a screen reader calls it.
    pub fn press(&self, session: &str, action: CardAction) -> Option<String> {
        let (_, card) = self.shared.card(session)?;
        let second = card.buttons.iter().position(|it| it.action == action) == Some(1);
        let part = match action {
            CardAction::Hide => Part::Hide,
            _ if second => Part::Second,
            _ => Part::Main,
        };
        let button = self.button(session, part)?;
        let name = button.name();
        button.press();
        Some(name)
    }

    /// As if the owner chose this option. Returns the option shown before.
    pub fn pick(&self, session: &str, option: usize) -> Option<usize> {
        let before = self.shared.card(session)?.1.picker?.picked;
        self.shared.picked(session, option);
        Some(before)
    }

    /// As if the owner typed a name and pressed Return, or Escape.
    pub fn rename(&self, session: &str, name: &str, keep: bool) {
        self.begin_rename(session);
        let field = self
            .shared
            .editing
            .borrow()
            .as_ref()
            .map(|it| it.field.clone());
        field.inspect(|field| field.set_text(name));
        self.shared.end_edit(keep);
    }

    /// As if the owner began to type a name.
    pub fn begin_rename(&self, session: &str) {
        if self.button(session, Part::Rename).is_some() {
            self.shared.pressed(session, Part::Rename);
        }
    }

    /// As if this key went down or up in the window, for tests.
    pub fn send_key(&self, key: u32, scan: u32, down: bool, repeat: bool) {
        let own = self.shared.clone();
        let hear = move |message: &MSG| own.key(message);
        self.shared
            .screen()
            .send_key(&hear, key, scan, down, repeat);
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.shared.screen().window() as isize
    }
}
