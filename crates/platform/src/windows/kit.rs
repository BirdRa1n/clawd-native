//! The controls of the screens. Each is the system's own kind of control, so that screen readers
//! know it, but painted here and moved by the mouse and the keyboard here: that way they look
//! alike in light and dark, and work in a window that never takes the keyboard.

use super::canvas::{Canvas, Colour, Drawn, circle, line, paint_window, round, round_line};
use super::main_loop::{FrameClock, MainThreadMarker};
use super::menu::popup_menu_at;
use super::motion::{Slide, enters, frame_time, now};
use super::palette::Palette;
use super::text::{
    self, BOLD, DT_CENTER, DT_RIGHT, DT_VCENTER, Face, Font, HEAVY, ONE_LINE, REGULAR, SEMIBOLD,
    WRAPPED, handle, sign,
};
use super::window::{Make, Window, point_of, wide};
use crate::{MenuItem, Rect};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::rc::{Rc, Weak};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, CreateSolidBrush, GetDC, HBRUSH, HDC, InvalidateRect, ReleaseDC, SelectObject,
    SetBkColor, SetBkMode, SetTextColor, TRANSPARENT, ValidateRect,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemServices::{SS_NOPREFIX, SS_NOTIFY};
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// What a control is and shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Label(Words),
    /// `strong` is the one that Enter presses.
    Button {
        strong: bool,
    },
    /// Only a sign or a word, with something behind it under the pointer.
    Bare,
    /// Only words, beside a button that matters more.
    Quiet,
    /// The same, at the left and with a line under them.
    Link,
    /// A button that its parent draws.
    Clear,
    /// One of a few choices side by side, which share what is behind them.
    Segment {
        first: bool,
        last: bool,
    },
    /// Words in a box of their own.
    Plate(Words),
    /// A line in the list at the side.
    Tab,
    Check,
    Radio,
    Switch,
    /// Opens a menu of choices.
    Choice,
    /// An arrow at the left of the room it takes, which goes behind the words of a row.
    Fold {
        open: bool,
    },
    /// From the first to the second, in steps.
    Slider([f64; 3]),
    /// One line to type in, or many.
    Field {
        many: bool,
        secret: bool,
    },
    /// Words on as many lines as they need, which can be selected.
    Quote(Words),
    /// Drawn by whoever made it.
    Drawing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Words {
    pub size: f64,
    pub weight: i32,
    pub ink: Ink,
    pub wraps: bool,
    pub place: Side,
    /// Every letter as wide.
    pub fixed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Side {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ink {
    Text,
    Muted,
    Faint,
    Warning,
}

pub(super) const fn words(size: f64, weight: i32, ink: Ink) -> Words {
    Words {
        size,
        weight,
        ink,
        wraps: false,
        place: Side::Left,
        fixed: false,
    }
}

impl Words {
    pub const fn wrapped(self) -> Self {
        Self {
            wraps: true,
            ..self
        }
    }

    pub const fn at(self, place: Side) -> Self {
        Self { place, ..self }
    }

    pub const fn inked(self, ink: Ink) -> Self {
        Self { ink, ..self }
    }

    pub fn font(self, scale: f64) -> Font {
        Font {
            face: if self.fixed { Face::Fixed } else { Face::Words },
            ..Font::new(self.size * scale, self.weight)
        }
    }

    /// In points, for this many lines at most.
    pub fn height(self, text: &str, width: f64, scale: f64, lines: Option<u32>) -> f64 {
        let font = self.font(scale);
        if self.wraps {
            // A little narrower than it is shown, so that rounding never costs a line.
            (text::height(text, font, width * scale - 1.0, lines) + 1.0) / scale
        } else {
            (text::line_height(font) + 1.0) / scale
        }
    }

    pub fn width(self, text: &str, scale: f64) -> f64 {
        (text::width(text, self.font(scale)) + 2.0).ceil() / scale
    }
}

/// A drawing as tall as a letter.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Sign {
    #[default]
    None,
    /// From the system's own font.
    Letter(&'static str),
    Pet,
}

/// What is behind a control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Back {
    Window,
    Side,
    Card,
}

impl Back {
    pub fn colour(self, palette: Palette) -> Colour {
        match self {
            Self::Window => palette.window,
            Self::Side => palette.side,
            Self::Card => palette.card,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Event {
    /// Clicked, or pressed by the keyboard or a screen reader.
    Press,
    /// Twice in a row.
    Twice,
    /// Words were typed, or a slider moved.
    Changed,
    /// A slider was let go of.
    Settled,
    Focus,
    Blur,
}

type React = Rc<dyn Fn(Event)>;
type Paint = Box<dyn Fn(&mut Canvas, [f64; 2], [f64; 2], f64)>;

struct Inner {
    kind: Cell<Kind>,
    back: Cell<Back>,
    /// Pixels per point.
    scale: Cell<f64>,
    /// How large the words are, 1 for the usual size.
    size: Cell<f64>,
    old: Cell<WNDPROC>,
    react: RefCell<Option<React>>,
    paint: RefCell<Option<Paint>>,
    over: Cell<bool>,
    down: Cell<bool>,
    text: RefCell<String>,
    /// Said by screen readers in place of the words on it.
    name: RefCell<Option<String>>,
    placeholder: RefCell<String>,
    /// Under the words of a choice, small.
    about: RefCell<String>,
    /// Before the words of a tab.
    sign: RefCell<Sign>,
    value: Cell<f64>,
    checked: Cell<bool>,
    /// Its window in the pixels of its parent.
    frame: Cell<[i32; 4]>,
    /// The knob on its way, and what draws it until it is there. For a switch, where it is; for a
    /// slider, how far from its value.
    slide: Cell<Option<Slide>>,
    clock: RefCell<Option<FrameClock>>,
    /// While what is behind the picked one of a few goes from one to another.
    group: RefCell<Option<Rc<Group>>>,
    /// Words are being put in by the program.
    quiet: Cell<bool>,
    /// The frame drawn around a field, in the pixels of its parent.
    around: Cell<[i32; 4]>,
}

thread_local! {
    static CONTROLS: RefCell<HashMap<isize, Rc<Inner>>> = RefCell::default();
    /// The last way to move was the keyboard: what has it shows so.
    static KEYBOARD: Cell<bool> = const { Cell::new(false) };
    static BRUSHES: RefCell<HashMap<u32, HBRUSH>> = RefCell::default();
}

fn inner(window: HWND) -> Option<Rc<Inner>> {
    let found = CONTROLS.try_with(|all| all.borrow().get(&(window as isize)).cloned());
    found.ok().flatten()
}

/// A control. It lives as long as its window, or until [`Control::remove`].
#[derive(Clone)]
pub(super) struct Control {
    window: HWND,
    inner: Weak<Inner>,
}

impl PartialEq for Control {
    fn eq(&self, other: &Self) -> bool {
        self.window == other.window
    }
}

impl Control {
    pub fn new(parent: HWND, kind: Kind, back: Back, text: &str) -> Self {
        let (class, style) = match kind {
            Kind::Label(_) | Kind::Plate(_) | Kind::Drawing => ("STATIC", SS_NOPREFIX | SS_NOTIFY),
            Kind::Button { .. }
            | Kind::Bare
            | Kind::Quiet
            | Kind::Link
            | Kind::Choice
            | Kind::Fold { .. } => ("BUTTON", BS_PUSHBUTTON as u32 | WS_TABSTOP),
            Kind::Check | Kind::Switch => ("BUTTON", BS_CHECKBOX as u32 | WS_TABSTOP),
            Kind::Radio | Kind::Tab | Kind::Clear | Kind::Segment { .. } => {
                ("BUTTON", BS_RADIOBUTTON as u32 | WS_TABSTOP)
            }
            Kind::Slider(_) => {
                // SAFETY: a plain structure with its size.
                unsafe {
                    InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                        dwICC: ICC_BAR_CLASSES,
                    });
                }
                ("msctls_trackbar32", TBS_NOTICKS | WS_TABSTOP)
            }
            Kind::Quote(_) => ("EDIT", (ES_MULTILINE | ES_READONLY) as u32),
            Kind::Field { many, secret } => {
                let mut style = WS_TABSTOP;
                style |= if many {
                    (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32
                } else {
                    ES_AUTOHSCROLL as u32
                };
                if secret {
                    style |= ES_PASSWORD as u32;
                }
                ("EDIT", style)
            }
        };
        // SAFETY: the strings live through the call; the classes are the system's own.
        let window = unsafe {
            CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
                0,
                0,
                0,
                0,
                parent,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        let made = Rc::new(Inner {
            kind: Cell::new(kind),
            back: Cell::new(back),
            scale: Cell::new(1.0),
            size: Cell::new(1.0),
            old: Cell::new(None),
            react: RefCell::default(),
            paint: RefCell::default(),
            over: Cell::new(false),
            down: Cell::new(false),
            text: RefCell::new(text.to_owned()),
            name: RefCell::default(),
            placeholder: RefCell::default(),
            about: RefCell::default(),
            sign: RefCell::default(),
            value: Cell::new(0.0),
            checked: Cell::new(false),
            frame: Cell::new([0; 4]),
            slide: Cell::new(None),
            clock: RefCell::default(),
            group: RefCell::default(),
            quiet: Cell::new(false),
            around: Cell::new([0; 4]),
        });
        CONTROLS.with(|all| all.borrow_mut().insert(window as isize, made.clone()));
        // SAFETY: from now on its messages come here, and go on to the function they went to,
        // which is kept in the control.
        unsafe {
            let ours: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = receive;
            let old = SetWindowLongPtrW(window, GWLP_WNDPROC, ours as usize as isize);
            made.old.set(std::mem::transmute::<isize, WNDPROC>(old));
        }
        Self {
            window,
            inner: Rc::downgrade(&made),
        }
    }

    pub fn on(self, react: impl Fn(Event) + 'static) -> Self {
        if let Some(inner) = self.inner.upgrade() {
            inner.react.replace(Some(Rc::new(react)));
        }
        self
    }

    /// `paint` gets where the part to draw starts, the whole size, and pixels per point.
    pub fn drawn_by(self, paint: impl Fn(&mut Canvas, [f64; 2], [f64; 2], f64) + 'static) -> Self {
        if let Some(inner) = self.inner.upgrade() {
            inner.paint.replace(Some(Box::new(paint)));
        }
        self
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    /// Takes it away. Safe to call from what it reports: it goes a moment later.
    pub fn remove(&self) {
        if let Some(inner) = self.inner.upgrade() {
            inner.react.take();
        }
        self.show(false);
        // SAFETY: a window of ours; the message only goes unheard when it is gone.
        unsafe { PostMessageW(self.window, WM_CLOSE, 0, 0) };
    }

    /// In points of its parent. The words are `size` times as large as usual.
    pub fn place(&self, area: Rect, scale: f64, size: f64) {
        let Some(inner) = self.inner.upgrade() else {
            return;
        };
        let changed = inner.scale.replace(scale) != scale || inner.size.replace(size) != size;
        let [left, top, right, bottom] = pixels(area, scale);
        let mut frame = [left, top, right - left, bottom - top];
        if let Kind::Field { many, .. } = inner.kind.get() {
            inner.around.set([left, top, right, bottom]);
            let font = inner.font();
            let across = (9.0 * scale).round() as i32;
            let line = text::line_height(font) as i32;
            let down = if many {
                (5.0 * scale).round() as i32
            } else {
                ((frame[3] - line) / 2).max(1)
            };
            let tall = if many { frame[3] - 2 * down } else { line };
            frame = [left + across, top + down, frame[2] - 2 * across, tall];
            if changed || self.send(WM_GETFONT, 0, 0) == 0 {
                self.send(WM_SETFONT, handle(font) as usize, 0);
            }
        }
        if let Kind::Quote(_) = inner.kind.get()
            && (changed || self.send(WM_GETFONT, 0, 0) == 0)
        {
            self.send(WM_SETFONT, handle(inner.font()) as usize, 0);
            self.send(EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0);
        }
        inner.frame.set(frame);
        let [x, y, w, h] = frame;
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(self.window, null_mut(), x, y, w.max(0), h.max(0), how);
        }
        if changed {
            self.redraw();
        }
    }

    fn send(&self, message: u32, w: usize, l: isize) -> isize {
        // SAFETY: a message to our own window; pointers in it live through the call.
        unsafe { SendMessageW(self.window, message, w, l) }
    }

    pub fn redraw(&self) {
        // SAFETY: our own window.
        unsafe { InvalidateRect(self.window, null(), 0) };
    }

    pub fn text(&self) -> String {
        let Some(inner) = self.inner.upgrade() else {
            return String::new();
        };
        if !matches!(inner.kind.get(), Kind::Field { .. } | Kind::Quote(_)) {
            return inner.text.borrow().clone();
        }
        let length = self.send(WM_GETTEXTLENGTH, 0, 0).max(0) as usize;
        let mut words = vec![0_u16; length + 1];
        let read = self.send(WM_GETTEXT, words.len(), words.as_mut_ptr() as isize);
        let words = String::from_utf16_lossy(&words[..read.max(0) as usize]);
        words.replace("\r\n", "\n")
    }

    /// Reports nothing.
    pub fn set_text(&self, text: &str) {
        let Some(inner) = self.inner.upgrade() else {
            return;
        };
        let field = matches!(inner.kind.get(), Kind::Field { .. } | Kind::Quote(_));
        if (field && self.text() == text) || (!field && *inner.text.borrow() == text) {
            return;
        }
        inner.text.replace(text.to_owned());
        inner.quiet.set(true);
        let shown = if field {
            text.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            inner
                .name
                .borrow()
                .clone()
                .unwrap_or_else(|| text.to_owned())
        };
        self.send(WM_SETTEXT, 0, wide(&shown).as_ptr() as isize);
        inner.quiet.set(false);
        self.redraw();
    }

    /// What screen readers say of it, when its words are not enough. Not for a field.
    pub fn set_name(&self, name: &str) {
        let Some(inner) = self.inner.upgrade() else {
            return;
        };
        if inner.name.borrow().as_deref() != Some(name) {
            inner.name.replace(Some(name.to_owned()));
            inner.quiet.set(true);
            self.send(WM_SETTEXT, 0, wide(name).as_ptr() as isize);
            inner.quiet.set(false);
        }
    }

    pub fn name(&self) -> String {
        let Some(inner) = self.inner.upgrade() else {
            return String::new();
        };
        let name = inner.name.borrow().clone();
        name.unwrap_or_else(|| inner.text.borrow().clone())
    }

    /// Shown in an empty field.
    pub fn set_placeholder(&self, text: &str) {
        if let Some(inner) = self.inner.upgrade() {
            inner.placeholder.replace(text.to_owned());
            self.redraw();
        }
    }

    /// Whether the pointer is over it, and whether it has the keyboard and shows it.
    pub fn is_looked_at(&self) -> (bool, bool) {
        let over = (self.inner.upgrade()).is_some_and(|inner| inner.over.get());
        (over, self.has_focus() && KEYBOARD.get())
    }

    /// Under the words of a choice.
    pub fn set_about(&self, about: &str) {
        if let Some(inner) = self.inner.upgrade() {
            inner.about.replace(about.to_owned());
            self.redraw();
        }
    }

    pub fn set_sign(&self, sign: Sign) {
        if let Some(inner) = self.inner.upgrade() {
            inner.sign.replace(sign);
            self.redraw();
        }
    }

    pub fn is_checked(&self) -> bool {
        self.inner
            .upgrade()
            .is_some_and(|inner| inner.checked.get())
    }

    pub fn set_checked(&self, on: bool) {
        if let Some(inner) = self.inner.upgrade()
            && inner.checked.get() != on
        {
            let from = inner.knob();
            inner.checked.set(on);
            if inner.kind.get() == Kind::Switch {
                inner.slide(self.window, from, inner.side());
            }
            let state = if on { BST_CHECKED } else { BST_UNCHECKED };
            self.send(BM_SETCHECK, state as usize, 0);
            self.redraw();
        }
    }

    /// Takes the place of a switch or a slider that goes, with its knob where that one had it.
    pub fn goes_on_from(&self, old: &Self) {
        let (Some(inner), Some(old)) = (self.inner.upgrade(), old.inner.upgrade()) else {
            return;
        };
        let slider = matches!(inner.kind.get(), Kind::Slider(_));
        let same = if slider {
            old.value.get() == inner.value.get()
        } else {
            old.checked.get() == inner.checked.get()
        };
        match old.slide.get() {
            Some(slide) if same => inner.run(self.window, slide),
            _ if slider => inner.slide(self.window, old.shown() - inner.value.get(), 0.0),
            _ => inner.slide(self.window, old.knob(), inner.side()),
        }
    }

    pub fn value(&self) -> f64 {
        self.inner.upgrade().map_or(0.0, |inner| inner.value.get())
    }

    pub fn set_value(&self, value: f64) {
        if let Some(inner) = self.inner.upgrade()
            && inner.value.get() != value
        {
            let from = inner.shown();
            inner.value.set(value);
            inner.slide(self.window, from - value, 0.0);
            inner.tell_value(self.window);
            self.redraw();
        }
    }

    /// Another range or look of the same kind.
    pub fn set_kind(&self, kind: Kind) {
        if let Some(inner) = self.inner.upgrade()
            && inner.kind.replace(kind) != kind
        {
            inner.tell_value(self.window);
            self.redraw();
        }
    }

    pub fn is_enabled(&self) -> bool {
        // SAFETY: a question about our own window.
        unsafe { IsWindowEnabled(self.window) != 0 }
    }

    pub fn enable(&self, on: bool) {
        if self.is_enabled() != on {
            // SAFETY: our own window.
            unsafe { EnableWindow(self.window, i32::from(on)) };
            self.redraw();
        }
    }

    /// Whether the Tab key stops at it.
    pub fn set_tab_stop(&self, on: bool) {
        // SAFETY: our own window, with a style it can change at any time.
        unsafe {
            let style = GetWindowLongW(self.window, GWL_STYLE) as u32;
            let style = if on {
                style | WS_TABSTOP
            } else {
                style & !WS_TABSTOP
            };
            SetWindowLongW(self.window, GWL_STYLE, style as i32);
        }
    }

    pub fn show(&self, on: bool) {
        // SAFETY: our own window.
        unsafe { ShowWindow(self.window, if on { SW_SHOWNA } else { SW_HIDE }) };
    }

    pub fn focus(&self) {
        // SAFETY: our own window.
        unsafe { SetFocus(self.window) };
    }

    pub fn has_focus(&self) -> bool {
        // SAFETY: a plain question.
        unsafe { GetFocus() == self.window }
    }

    pub fn select_all(&self) {
        self.send(EM_SETSEL, 0, -1);
    }

    /// The cursor is before the first letter, with nothing selected.
    pub fn at_start(&self) -> bool {
        let (mut from, mut to) = (0_u32, 0_u32);
        self.send(EM_GETSEL, (&raw mut from) as usize, (&raw mut to) as isize);
        (from, to) == (0, 0)
    }

    /// As if the owner clicked it. Nothing when it cannot be pressed now.
    pub fn press(&self) -> bool {
        let Some(inner) = self.inner.upgrade().filter(|_| self.is_enabled()) else {
            return false;
        };
        inner.tell(Event::Press);
        true
    }

    /// As if the owner typed this in place of what was there.
    pub fn type_text(&self, text: &str) {
        self.set_text(text);
        if let Some(inner) = self.inner.upgrade() {
            inner.tell(Event::Changed);
        }
    }

    /// As if the owner moved the slider there.
    pub fn slide(&self, value: f64) {
        if let Some(inner) = self.inner.upgrade() {
            inner.slide_to(self.window, value, false);
            inner.tell(Event::Settled);
        }
    }

    /// The pixel of the screen under its bottom left corner.
    pub fn below(&self) -> [i32; 2] {
        let mut inside = RECT::default();
        // SAFETY: our own window.
        unsafe {
            GetClientRect(self.window, &mut inside);
            let mut at = POINT {
                x: 0,
                y: inside.bottom + 2,
            };
            ClientToScreen(self.window, &mut at);
            [at.x, at.y]
        }
    }
}

/// Left, top, right and bottom, so that neighbours in points are neighbours in pixels.
pub(super) fn pixels(area: Rect, scale: f64) -> [i32; 4] {
    [area.x, area.y, area.x + area.w, area.y + area.h].map(|n| (n * scale).round() as i32)
}

/// Whether what has the keyboard shows it.
pub(super) fn set_keyboard(on: bool) {
    KEYBOARD.set(on);
}

impl Inner {
    fn tell(&self, event: Event) {
        // It may take the control away, and this with it.
        let react = self.react.borrow().clone();
        if let Some(react) = react {
            react(event);
        }
    }

    fn font(&self) -> Font {
        let times = self.scale.get() * self.size.get();
        match self.kind.get() {
            Kind::Label(words) | Kind::Plate(words) | Kind::Quote(words) => words.font(times),
            Kind::Button { .. } | Kind::Quiet => Font::new(BUTTON_SIZE * times, BOLD),
            Kind::Check | Kind::Radio => CHOICE.font(times),
            Kind::Tab => Font::new(13.0 * times, SEMIBOLD),
            Kind::Segment { .. } => Font::new(13.0 * times, SEMIBOLD),
            _ => Font::new(13.0 * times, REGULAR),
        }
    }

    /// The system's own control counts whole steps.
    fn tell_value(&self, window: HWND) {
        if let Kind::Slider([least, most, step]) = self.kind.get() {
            let steps = |value: f64| ((value - least) / step).round() as isize;
            // SAFETY: messages without pointers to our own window.
            unsafe {
                quietly(window, || {
                    SendMessageW(window, TBM_SETRANGEMIN, 0, 0);
                    SendMessageW(window, TBM_SETRANGEMAX, 0, steps(most));
                    SendMessageW(window, TBM_SETPOS, 1, steps(self.value.get()));
                });
            }
        }
    }

    /// `held` is under the mouse already, and stays there.
    fn slide_to(&self, window: HWND, value: f64, held: bool) {
        let Kind::Slider([least, most, step]) = self.kind.get() else {
            return;
        };
        let value = least + ((value - least) / step).round() * step;
        let value = value.clamp(least, most);
        if self.value.get() != value {
            let from = self.shown();
            self.value.set(value);
            if !held {
                self.slide(window, from - value, 0.0);
            }
            self.tell_value(window);
            redraw(window);
            self.tell(Event::Changed);
        }
    }

    fn slide_by_mouse(&self, window: HWND, x: i32, held: bool) {
        let Kind::Slider([least, most, _]) = self.kind.get() else {
            return;
        };
        let mut inside = RECT::default();
        // SAFETY: our own window.
        unsafe { GetClientRect(window, &mut inside) };
        let knob = KNOB * self.scale.get();
        let share = (f64::from(x) - knob) / (f64::from(inside.right) - 2.0 * knob).max(1.0);
        let value = least + (most - least) * share.clamp(0.0, 1.0);
        self.slide_to(window, value, held);
    }

    /// Where the knob of a switch belongs: 0 at the left, 1 at the right.
    fn side(&self) -> f64 {
        f64::from(u8::from(self.checked.get()))
    }

    /// Where it is now.
    fn knob(&self) -> f64 {
        (self.slide.get()).map_or_else(|| self.side(), |slide| slide.at(now()))
    }

    /// The value where the knob of a slider is now.
    fn shown(&self) -> f64 {
        self.value.get() + self.slide.get().map_or(0.0, |slide| slide.at(now()))
    }

    /// Brings the knob from here to there, at once where nothing moves or nobody sees it.
    fn slide(&self, window: HWND, from: f64, to: f64) {
        if from != to && moves(window) {
            self.run(window, Slide::new(from, to));
        } else {
            self.slide.set(None);
            self.clock.take();
        }
    }

    fn run(&self, window: HWND, slide: Slide) {
        self.slide.set(Some(slide));
        let clock = FrameClock::new(frame_time(), move || {
            if let Some(it) = inner(window) {
                it.step(window);
            }
        });
        clock.start();
        self.clock.replace(Some(clock));
    }

    fn step(&self, window: HWND) {
        self.slide
            .set(self.slide.get().and_then(|it| it.next(now())));
        if self.slide.get().is_none() {
            self.clock.take();
        }
        redraw(window);
    }

    /// What is behind this one of a few when it is the one picked, in pixels.
    fn bed(&self, [w, h]: [f64; 2]) -> [f64; 4] {
        let scale = self.scale.get();
        let Kind::Segment { first, last } = self.kind.get() else {
            return [0.0, 0.0, w, h - (TAB_GAP * scale).round().max(1.0)];
        };
        let inset = 3.0 * scale;
        let left = if first { inset } else { inset / 2.0 };
        let right = if last { inset } else { inset / 2.0 };
        // Those between two others share the room between them.
        [left, inset, w - left - right, h - 2.0 * inset]
    }

    /// The part of it that shows here now, and how much of this one it covers.
    fn mark(&self, window: HWND, size: [f64; 2]) -> ([f64; 4], f64) {
        let bed = self.bed(size);
        let group = self.group.borrow();
        let Some(mark) = group.as_ref().and_then(|it| it.mark(window)) else {
            return (bed, self.side());
        };
        let over = |at: usize| {
            let end = (bed[at] + bed[at + 2]).min(mark[at] + mark[at + 2]);
            ((end - bed[at].max(mark[at])) / bed[at + 2].max(1.0)).clamp(0.0, 1.0)
        };
        (mark, over(0) * over(1))
    }

    /// Takes a message, or leaves it to the system's own control.
    fn hear(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let kind = self.kind.get();
        if let Kind::Quote(_) = kind {
            return match message {
                WM_MOUSEWHEEL => Some(pass_up(window, message, w, l)),
                _ => None,
            };
        }
        let field = matches!(kind, Kind::Field { .. });
        match message {
            WM_ERASEBKGND if !field => return Some(1),
            WM_PAINT if kind == Kind::Clear => {
                // SAFETY: our own window, which has nothing to draw.
                unsafe { ValidateRect(window, null()) };
                self.tell(Event::Changed);
                return Some(0);
            }
            WM_PAINT if !field => {
                paint_window(window, |canvas, from, size| {
                    self.paint(window, canvas, from, size)
                });
                return Some(0);
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let event = if message == WM_SETFOCUS {
                    Event::Focus
                } else {
                    Event::Blur
                };
                if field {
                    // Its frame shows it; the system's own control does the rest first.
                    let answer = pass(self.old.get(), window, message, w, l);
                    self.redraw_frame(window);
                    self.tell(event);
                    return Some(answer);
                }
                redraw(window);
                self.tell(event);
                return Some(0);
            }
            WM_MOUSEMOVE => {
                if !self.over.replace(true) {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    };
                    // SAFETY: a structure with its size.
                    unsafe { TrackMouseEvent(&mut track) };
                    redraw(window);
                }
                if self.down.get() && matches!(kind, Kind::Slider(_)) {
                    self.slide_by_mouse(window, point_of(l)[0], true);
                }
            }
            WM_MOUSELEAVE => {
                self.over.set(false);
                redraw(window);
            }
            _ => {}
        }
        if field {
            return self.hear_field(window, message, w, l);
        }
        if matches!(kind, Kind::Label(_) | Kind::Plate(_) | Kind::Drawing) {
            return match message {
                WM_LBUTTONDBLCLK => {
                    self.tell(Event::Twice);
                    Some(0)
                }
                // A click on words is a click on what is behind them, unless someone listens.
                WM_NCHITTEST if self.react.borrow().is_none() && kind != Kind::Drawing => {
                    Some(HTTRANSPARENT as LRESULT)
                }
                WM_SETTEXT => Some(quietly(window, || {
                    pass(self.old.get(), window, message, w, l)
                })),
                _ => None,
            };
        }
        let slider = matches!(kind, Kind::Slider(_));
        match message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                set_keyboard(false);
                self.down.set(true);
                // SAFETY: our own window. Only a window that takes the keyboard gives it on.
                unsafe {
                    SetCapture(window);
                    if GetActiveWindow() == GetAncestor(window, GA_ROOT) {
                        SetFocus(window);
                    }
                }
                if slider {
                    self.slide_by_mouse(window, point_of(l)[0], false);
                }
                redraw(window);
                Some(0)
            }
            WM_LBUTTONUP => {
                let pressed = self.down.replace(false);
                // SAFETY: a plain call, and a question about our own window.
                let inside = unsafe {
                    ReleaseCapture();
                    let mut inside = RECT::default();
                    GetClientRect(window, &mut inside);
                    let [x, y] = point_of(l);
                    (0..inside.right).contains(&x) && (0..inside.bottom).contains(&y)
                };
                redraw(window);
                if pressed && slider {
                    self.tell(Event::Settled);
                } else if pressed && inside {
                    self.tell(Event::Press);
                }
                Some(0)
            }
            WM_CAPTURECHANGED => {
                if self.down.replace(false) {
                    redraw(window);
                }
                Some(0)
            }
            // What a screen reader sends.
            BM_CLICK => {
                self.tell(Event::Press);
                Some(0)
            }
            WM_KEYDOWN if slider => {
                let Kind::Slider([least, most, step]) = kind else {
                    return None;
                };
                let value = self.value.get();
                let ten = ((most - least) / 10.0).max(step);
                let to = match w as u16 {
                    VK_LEFT | VK_DOWN => value - step,
                    VK_RIGHT | VK_UP => value + step,
                    VK_NEXT => value - ten,
                    VK_PRIOR => value + ten,
                    VK_HOME => least,
                    VK_END => most,
                    _ => return None,
                };
                self.slide_to(window, to, false);
                self.tell(Event::Settled);
                Some(0)
            }
            WM_KEYDOWN if w as u16 == VK_SPACE => {
                // Once, however long it is held.
                if l & (1 << 30) == 0 {
                    self.tell(Event::Press);
                }
                Some(0)
            }
            WM_KEYDOWN | WM_KEYUP | WM_CHAR => Some(0),
            WM_SETTEXT | WM_ENABLE | BM_SETCHECK | BM_SETSTATE | BM_SETSTYLE | TBM_SETPOS
            | WM_UPDATEUISTATE | WM_CHANGEUISTATE => Some(quietly(window, || {
                pass(self.old.get(), window, message, w, l)
            })),
            // A slider moved by a screen reader.
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => Some(pass_up(window, message, w, l)),
            _ => None,
        }
    }

    fn hear_field(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let Kind::Field { many, .. } = self.kind.get() else {
            return None;
        };
        match message {
            WM_LBUTTONDOWN => {
                set_keyboard(false);
                None
            }
            WM_MOUSEWHEEL if !many => Some(pass_up(window, message, w, l)),
            WM_PAINT => {
                let answer = pass(self.old.get(), window, message, w, l);
                let placeholder = self.placeholder.borrow();
                // SAFETY: a question about our own window.
                let empty = unsafe { SendMessageW(window, WM_GETTEXTLENGTH, 0, 0) } == 0;
                if empty && !placeholder.is_empty() {
                    write_over(window, &placeholder, self.font(), Palette::now().faint);
                }
                Some(answer)
            }
            // The placeholder comes and goes with the first letter.
            WM_CHAR | WM_KEYDOWN | WM_PASTE | WM_CUT | WM_CLEAR | EM_UNDO => {
                if message == WM_CHAR && w == 1 {
                    // Ctrl+A, which a field of many lines does not know.
                    // SAFETY: a message without pointers to our own window.
                    unsafe { SendMessageW(window, EM_SETSEL, 0, -1) };
                    return Some(0);
                }
                // SAFETY: as above.
                let length = || unsafe { SendMessageW(window, WM_GETTEXTLENGTH, 0, 0) };
                let before = length() == 0;
                let answer = pass(self.old.get(), window, message, w, l);
                if (length() == 0) != before {
                    redraw(window);
                }
                Some(answer)
            }
            _ => None,
        }
    }

    fn redraw_frame(&self, window: HWND) {
        let [left, top, right, bottom] = self.around.get();
        let frame = RECT {
            left,
            top,
            right,
            bottom,
        };
        // SAFETY: our own window's parent, which draws the frame.
        unsafe { InvalidateRect(GetParent(window), &frame, 0) };
    }

    fn paint(&self, window: HWND, canvas: &mut Canvas, from: [f64; 2], size: [f64; 2]) {
        let palette = Palette::now();
        let scale = self.scale.get();
        canvas.fill_all(self.back.get().colour(palette));
        if let Some(paint) = &*self.paint.borrow() {
            return paint(canvas, from, size, scale);
        }
        // SAFETY: questions about our own window.
        let (enabled, focused) = unsafe { (IsWindowEnabled(window) != 0, GetFocus() == window) };
        let ring = focused && KEYBOARD.get();
        let text = self.text.borrow();
        let font = self.font();
        let [w, h] = size;
        // The whole control, seen from the part to draw.
        let whole = [-from[0], -from[1], w, h];
        let [x0, y0, ..] = whole;
        let (over, down) = (self.over.get() && enabled, self.down.get());
        let ink = if enabled { palette.text } else { palette.faint };
        match self.kind.get() {
            Kind::Label(words) | Kind::Plate(words) => {
                let whole = if let Kind::Plate(_) = self.kind.get() {
                    canvas.fill_round(whole, 12.0 * scale, palette.line);
                    let [across, down] = PLATE.map(|n| n * scale * self.size.get());
                    // A little more, as the words were measured.
                    let room = [w - 2.0 * across + 1.0, h - 2.0 * down + scale];
                    [x0 + across, y0 + down, room[0], room[1]]
                } else {
                    whole
                };
                let ink = match words.ink {
                    Ink::Text => palette.text,
                    Ink::Muted => palette.muted,
                    Ink::Faint => palette.faint,
                    Ink::Warning => palette.warning,
                };
                let side = match words.place {
                    Side::Left => 0,
                    Side::Middle => DT_CENTER,
                    Side::Right => DT_RIGHT,
                };
                let how = if words.wraps { WRAPPED } else { ONE_LINE };
                text::draw(canvas, &text, font, whole, how | side, ink);
            }
            Kind::Button { strong } => {
                let (fill, ink) = if strong && !enabled {
                    let behind = self.back.get().colour(palette);
                    let fade = |colour: Colour| colour.alpha(0.45).over(behind);
                    (fade(palette.accent), fade(palette.on_accent))
                } else if strong {
                    let fill = if down {
                        Colour::BLACK.alpha(0.18).over(palette.accent)
                    } else if over {
                        Colour::BLACK.alpha(0.08).over(palette.accent)
                    } else {
                        palette.accent
                    };
                    (fill, palette.on_accent)
                } else {
                    (button_colour(palette, over, down), ink)
                };
                let radius = (h / 2.0).min(18.0 * scale);
                canvas.fill_round(whole, radius, fill);
                let room = [x0 + 6.0 * scale, y0, w - 12.0 * scale, h];
                text::draw(canvas, &text, font, room, ONE_LINE | DT_CENTER, ink);
                if ring {
                    self.ring(canvas, whole, radius, palette);
                }
            }
            Kind::Quiet => {
                let radius = (h / 2.0).min(18.0 * scale);
                if over || down {
                    canvas.fill_round(whole, radius, button_colour(palette, false, down));
                }
                let ink = if enabled { palette.muted } else { ink };
                let room = [x0 + 6.0 * scale, y0, w - 12.0 * scale, h];
                text::draw(canvas, &text, font, room, ONE_LINE | DT_CENTER, ink);
                if ring {
                    self.ring(canvas, whole, radius, palette);
                }
            }
            Kind::Link => {
                let ink = match (enabled, over || down) {
                    (false, _) => palette.faint,
                    (true, false) => palette.muted,
                    (true, true) => palette.text,
                };
                text::draw(canvas, &text, font, whole, ONE_LINE, ink);
                let long = text::width(&text, font).min(w);
                let y = y0 + (h + text::line_height(font)) / 2.0 - scale;
                canvas.fill_round([x0, y.round(), long, scale.round().max(1.0)], 0.0, ink);
                if ring {
                    self.ring(canvas, whole, 6.0 * scale, palette);
                }
            }
            Kind::Segment { first, last } => {
                let radius = h * 0.35;
                // The ends go over the edges where the next one follows.
                let left = if first { 0.0 } else { 2.0 * radius };
                let right = if last { 0.0 } else { 2.0 * radius };
                let track = [x0 - left, y0, w + left + right, h];
                canvas.fill_round(track, radius, palette.line);
                let here = |[x, y, w, h]: [f64; 4]| [x0 + x, y0 + y, w, h];
                let inside = here(self.bed(size));
                let (mark, share) = self.mark(window, size);
                let near = radius - 3.0 * scale * 0.7;
                if !self.checked.get() && (over || down) {
                    canvas.fill_round(inside, near, button_colour(palette, over, down));
                }
                if share > 0.0 {
                    let [x, y, w, h] = here(mark);
                    let below = [x, y + scale, w, h];
                    canvas.fill_round(below, near, Colour::BLACK.alpha(0.12));
                    canvas.fill_round([x, y, w, h], near, palette.picked);
                }
                let ink = if enabled {
                    ink.alpha(share).over(palette.muted)
                } else {
                    ink
                };
                text::draw(canvas, &text, font, whole, ONE_LINE | DT_CENTER, ink);
                if ring {
                    self.ring(canvas, inside, near, palette);
                }
            }
            Kind::Bare => {
                if over || down {
                    canvas.fill_round(whole, 6.0 * scale, button_colour(palette, over, down));
                }
                let is_sign = text.chars().all(|c| ('\u{E000}'..'\u{F8FF}').contains(&c));
                let font = if is_sign {
                    Font::signs(font.size)
                } else {
                    font
                };
                let ink = if over { palette.text } else { palette.muted };
                let ink = if enabled { ink } else { palette.faint };
                text::draw(canvas, &text, font, whole, ONE_LINE | DT_CENTER, ink);
                if ring {
                    self.ring(canvas, whole, 6.0 * scale, palette);
                }
            }
            Kind::Fold { open } => {
                let ink = match (open, over) {
                    (true, _) => palette.accent,
                    (false, true) => palette.text,
                    (false, false) => palette.muted,
                };
                let sign = if open { "\u{E70D}" } else { "\u{E76C}" };
                let times = scale * self.size.get();
                let arrow = [x0 + 14.0 * scale, y0, 16.0 * scale, h];
                let font = Font::signs(11.0 * times);
                text::draw(canvas, sign, font, arrow, ONE_LINE | DT_CENTER, ink);
                if ring {
                    let around = [arrow[0] - 4.0 * scale, y0 + h / 2.0 - 12.0 * scale];
                    let side = 24.0 * scale;
                    self.ring(
                        canvas,
                        [around[0], around[1], side, side],
                        6.0 * scale,
                        palette,
                    );
                }
            }
            Kind::Tab => {
                let here = |[x, y, w, h]: [f64; 4]| [x0 + x, y0 + y, w, h];
                let whole = here(self.bed(size));
                let h = whole[3];
                let (mark, share) = self.mark(window, size);
                let radius = 10.0 * scale;
                if !self.checked.get() && (over || down) {
                    let shade = palette.text.alpha(if down { 0.12 } else { 0.07 });
                    canvas.fill_round(whole, radius, shade);
                }
                let sign = *self.sign.borrow();
                let left = if sign == Sign::None { 14.0 } else { 36.0 } * scale;
                let place = [x0 + 10.0 * scale, y0 + scale, 17.0 * scale, h];
                let room = [x0 + left, y0, w - left - 6.0 * scale, h];
                let write = |canvas: &mut Canvas, ink: Colour| {
                    match sign {
                        Sign::None => {}
                        Sign::Letter(sign) => {
                            let signs = Font::signs(15.0 * scale);
                            text::draw(canvas, sign, signs, place, ONE_LINE | DT_CENTER, ink);
                        }
                        Sign::Pet => little_pet(canvas, place, scale, ink),
                    }
                    text::draw(canvas, &text, font, room, ONE_LINE, ink);
                };
                let mark = here(mark);
                if share < 1.0 {
                    write(canvas, palette.muted);
                }
                // Also where it only passes the room between two tabs.
                if share > 0.0 || self.group.borrow().is_some() {
                    canvas.fill_round(mark, radius, palette.accent);
                }
                // Each part of the words is read against what is behind it.
                if share > 0.0 {
                    canvas.within([mark[1], mark[1] + mark[3]], |canvas| {
                        write(canvas, palette.on_accent);
                    });
                }
                if ring {
                    self.ring(canvas, whole, radius, palette);
                }
            }
            Kind::Check | Kind::Radio => {
                let round = 12.0 * scale;
                let behind = if over || down {
                    button_colour(palette, over, down)
                } else {
                    palette.line
                };
                canvas.fill_round(whole, round, behind);
                let side = 15.0 * scale;
                let mark = [x0 + 10.0 * scale, y0 + (h - side) / 2.0, side, side];
                let radio = self.kind.get() == Kind::Radio;
                let radius = if radio { side / 2.0 } else { 4.0 * scale };
                let on = self.checked.get();
                if on {
                    let fill = if enabled {
                        palette.accent
                    } else {
                        palette.faint
                    };
                    canvas.fill_round(mark, radius, fill);
                    let [x, y, ..] = mark;
                    if radio {
                        let dot = circle([x + side / 2.0, y + side / 2.0], side * 0.22);
                        dot.inspect(|dot| canvas.fill(dot, palette.on_accent));
                    } else {
                        let mut tick = Drawn::default();
                        tick.go(x + side * 0.26, y + side * 0.53);
                        tick.to(x + side * 0.43, y + side * 0.70);
                        tick.to(x + side * 0.75, y + side * 0.33);
                        if let Some(tick) = tick.finish() {
                            canvas.stroke(&tick, palette.on_accent, &round_line(1.7 * scale));
                        }
                    }
                } else {
                    canvas.stroke_round(mark, radius, palette.muted, 1.8 * scale);
                }
                let times = scale * self.size.get();
                let [left, right, down] = CHOICE_ROOM.map(|n| n * times);
                let wide = w - left - right;
                let about = self.about.borrow();
                let small = ABOUT.font(times);
                let under = if about.is_empty() {
                    0.0
                } else {
                    text::height(&about, small, wide, None)
                };
                let room = [x0 + left, y0 + down, wide, h - 2.0 * down - under];
                let tall = text::height(&text, font, wide, None).min(room[3]);
                let words = [room[0], room[1] + (room[3] - tall) / 2.0, wide, tall + 1.0];
                text::draw(canvas, &text, font, words, WRAPPED, ink);
                if under > 0.0 {
                    let place = [room[0], y0 + h - down - under, wide, under + 1.0];
                    text::draw(canvas, &about, small, place, WRAPPED, palette.muted);
                }
                if ring {
                    self.ring(canvas, whole, round, palette);
                }
            }
            Kind::Switch => {
                let at = self.knob();
                let inset = 2.0 * scale;
                let track = [x0 + inset, y0 + inset, w - 2.0 * inset, h - 2.0 * inset];
                let [tx, ty, tw, th] = track;
                let radius = th / 2.0;
                let fill = palette.accent.alpha(at).over(palette.off);
                let behind = self.back.get().colour(palette);
                let strong = if enabled { 1.0 } else { 0.45 };
                canvas.fill_round(track, radius, fill.alpha(strong).over(behind));
                let gap = 3.0 * scale;
                let [wide, tall] = [tw * 0.58, th - 2.0 * gap];
                let x = tx + gap + (tw - 2.0 * gap - wide) * at;
                let below = [x, ty + gap + scale, wide, tall];
                canvas.fill_round(below, tall / 2.0, Colour::BLACK.alpha(0.16 * strong));
                let knob = Colour::WHITE.alpha(if enabled { 1.0 } else { 0.7 });
                canvas.fill_round([x, ty + gap, wide, tall], tall / 2.0, knob);
                if ring {
                    self.ring(canvas, whole, h / 2.0, palette);
                }
            }
            Kind::Choice => {
                let radius = h * 0.35;
                canvas.fill_round(whole, radius, button_colour(palette, over, down));
                let room = [x0 + 12.0 * scale, y0, w - 36.0 * scale, h];
                text::draw(canvas, &text, font, room, ONE_LINE, ink);
                let place = [x0 + w - 24.0 * scale, y0, 14.0 * scale, h];
                let signs = Font::signs(9.0 * scale);
                let how = ONE_LINE | DT_CENTER;
                text::draw(canvas, sign::DOWN, signs, place, how, palette.muted);
                if ring {
                    self.ring(canvas, whole, radius, palette);
                }
            }
            Kind::Slider([least, most, _]) => {
                let knob = KNOB * scale;
                let share = (self.shown() - least) / (most - least).max(1e-9);
                let (left, room) = (x0 + knob, w - 2.0 * knob);
                let middle = y0 + h / 2.0;
                let thick = 4.0 * scale;
                let track = [left, middle - thick / 2.0, room, thick];
                canvas.fill_round(track, thick / 2.0, palette.field_line);
                let done = [left, middle - thick / 2.0, room * share, thick];
                let fill = if enabled {
                    palette.accent
                } else {
                    palette.faint
                };
                canvas.fill_round(done, thick / 2.0, fill);
                let at = [left + room * share, middle];
                let outer = circle(at, knob - 1.0);
                outer.inspect(|it| canvas.fill(it, palette.pick(Colour::WHITE, palette.button)));
                let edge = circle(at, knob - 1.5);
                edge.inspect(|it| canvas.stroke(it, palette.field_line, &round_line(1.0)));
                let core = if over || down { 0.62 } else { 0.5 };
                let core = circle(at, knob * core);
                core.inspect(|it| canvas.fill(it, fill));
                if ring {
                    self.ring(canvas, whole, 6.0 * scale, palette);
                }
            }
            Kind::Field { .. } | Kind::Quote(_) | Kind::Drawing | Kind::Clear => {}
        }
    }

    /// Around what has the keyboard.
    fn ring(&self, canvas: &mut Canvas, whole: [f64; 4], radius: f64, palette: Palette) {
        let scale = self.scale.get();
        canvas.stroke_round(whole, radius, palette.text, 2.0 * scale.max(1.0));
    }
}

/// A few controls side by side of which one is picked, while what is behind it slides from one to
/// another. Each draws the part that passes it, all from the same place.
struct Group {
    all: Vec<Control>,
    /// Counted in controls: 1.5 is half way from the second to the third.
    slide: Cell<Slide>,
    at: Cell<f64>,
    clock: RefCell<Option<FrameClock>>,
}

impl Group {
    fn start(all: &[Control], slide: Slide) {
        if !all.first().is_some_and(|it| moves(it.window)) {
            return;
        }
        let group = Rc::new(Self {
            all: all.to_vec(),
            slide: Cell::new(slide),
            at: Cell::new(slide.at(now())),
            clock: RefCell::default(),
        });
        let own = Rc::downgrade(&group);
        let clock = FrameClock::new(frame_time(), move || {
            if let Some(group) = own.upgrade() {
                group.step();
            }
        });
        clock.start();
        group.clock.replace(Some(clock));
        for inner in all.iter().filter_map(|it| it.inner.upgrade()) {
            inner.group.replace(Some(group.clone()));
        }
        group.redraw(group.at.get());
    }

    fn step(&self) {
        let now = now();
        let before = self.at.get();
        if let Some(slide) = self.slide.get().next(now) {
            self.slide.set(slide);
            self.at.set(slide.at(now));
        } else {
            self.at.set(self.slide.get().to);
            self.clock.take();
            leave(&self.all);
        }
        self.redraw(before);
        self.redraw(self.at.get());
    }

    /// Those it touches when it is here.
    fn redraw(&self, at: f64) {
        let [first, last] = [at.floor(), at.ceil()].map(|n| n as usize);
        let touched = self.all.iter().take(last + 1).skip(first);
        touched.for_each(Control::redraw);
    }

    /// Where it is now, in the pixels of the parent.
    fn place(&self) -> Option<[f64; 4]> {
        let of = |at: f64| {
            let inner = self.all.get(at as usize)?.inner.upgrade()?;
            let [x, y, w, h] = inner.frame.get().map(f64::from);
            let [left, top, wide, tall] = inner.bed([w, h]);
            Some([x + left, y + top, wide, tall])
        };
        let at = self.at.get();
        let (from, to) = (of(at.floor())?, of(at.ceil())?);
        Some([0, 1, 2, 3].map(|n| from[n] + (to[n] - from[n]) * at.fract()))
    }

    /// The same, seen from the corner of one of them.
    fn mark(&self, window: HWND) -> Option<[f64; 4]> {
        let one = self.all.iter().find(|it| it.window == window)?;
        let [left, top, ..] = one.inner.upgrade()?.frame.get().map(f64::from);
        let [x, y, w, h] = self.place()?;
        Some([x - left, y - top, w, h])
    }
}

/// None of these is on the way any more.
fn leave(all: &[Control]) {
    for inner in all.iter().filter_map(|it| it.inner.upgrade()) {
        inner.group.take();
    }
}

/// Where what is behind the picked one of these is, and its way if it is on one.
fn picked_at(all: &[Control]) -> Option<(f64, Option<Slide>)> {
    let first = all.first()?.inner.upgrade()?;
    if let Some(group) = &*first.group.borrow() {
        return Some((group.at.get(), Some(group.slide.get())));
    }
    let picked = all.iter().position(Control::is_checked)?;
    Some((picked as f64, None))
}

/// Picks one of these, or none. What is behind it slides there from the one before.
pub(super) fn pick(all: &[Control], picked: Option<usize>) {
    if all.iter().position(Control::is_checked) == picked {
        return;
    }
    let from = picked_at(all);
    for (at, one) in all.iter().enumerate() {
        one.set_checked(picked == Some(at));
    }
    leave(all);
    if let (Some((from, _)), Some(to)) = (from, picked) {
        Group::start(all, Slide::new(from, to as f64));
    }
}

/// These take the place of others that go, with what is behind the picked one where it was.
pub(super) fn go_on_from(all: &[Control], old: &[Control]) {
    let to = all.iter().position(Control::is_checked);
    let (Some(to), Some((from, slide))) = (to.map(|to| to as f64), picked_at(old)) else {
        return;
    };
    match slide {
        Some(slide) if slide.to == to => Group::start(all, slide),
        _ if from != to => Group::start(all, Slide::new(from, to)),
        _ => {}
    }
}

/// Whether what changes in this window goes there bit by bit.
fn moves(window: HWND) -> bool {
    // SAFETY: a question about our own window.
    enters() && unsafe { IsWindowVisible(window) != 0 }
}

/// Between two tabs, in points. It belongs to the one above.
const TAB_GAP: f64 = 1.0;
/// Half the width of a slider's knob.
const KNOB: f64 = 9.0;
/// Around the words of a choice: at the left with its mark, at the right, above and below.
pub(super) const CHOICE_ROOM: [f64; 3] = [34.0, 12.0, 8.0];
/// Around the words of a plate: at the sides, above and below.
pub(super) const PLATE: [f64; 2] = [10.0, 8.0];
pub(super) const BUTTON_SIZE: f64 = 13.0;

/// The pet as a sign: a body with arms and legs.
fn little_pet(canvas: &mut Canvas, [x, y, w, h]: [f64; 4], scale: f64, ink: Colour) {
    let (left, top) = (x + w / 2.0 - 7.0 * scale, y + h / 2.0 - 5.0 * scale);
    let mut lines = Drawn::default();
    let path: [&[[f64; 2]]; 5] = [
        &[[3.0, 1.0], [11.0, 1.0], [11.0, 7.0], [3.0, 7.0], [3.0, 0.3]],
        &[[0.4, 4.0], [3.0, 4.0]],
        &[[11.0, 4.0], [13.6, 4.0]],
        &[[5.0, 7.0], [5.0, 9.8]],
        &[[9.0, 7.0], [9.0, 9.8]],
    ];
    for line in path {
        for (at, [x, y]) in line.iter().enumerate() {
            let (x, y) = (left + x * scale, top + y * scale);
            if at == 0 {
                lines.go(x, y);
            } else {
                lines.to(x, y);
            }
        }
    }
    if let Some(lines) = lines.finish() {
        canvas.stroke(&lines, ink, &line(1.5 * scale));
    }
}

fn button_colour(palette: Palette, over: bool, down: bool) -> Colour {
    if down {
        palette.button_down
    } else if over {
        palette.button_over
    } else {
        palette.button
    }
}

fn redraw(window: HWND) {
    // SAFETY: our own window.
    unsafe { InvalidateRect(window, null(), 0) };
}

/// Some of the system's controls draw themselves at once when told something. Not here.
fn quietly<T>(window: HWND, work: impl FnOnce() -> T) -> T {
    // SAFETY: our own window; the style is put back as it was.
    unsafe {
        let style = GetWindowLongW(window, GWL_STYLE);
        let visible = style as u32 & WS_VISIBLE != 0;
        if visible {
            DefWindowProcW(window, WM_SETREDRAW, 0, 0);
        }
        let done = work();
        if visible {
            DefWindowProcW(window, WM_SETREDRAW, 1, 0);
            InvalidateRect(window, null(), 0);
        }
        done
    }
}

fn pass(to: WNDPROC, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the function the control had, with what the system gave.
    unsafe { CallWindowProcW(to, window, message, w, l) }
}

fn pass_up(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the same message for the parent, which scrolls.
    unsafe { SendMessageW(GetParent(window), message, w, l) }
}

fn write_over(window: HWND, words: &str, font: Font, ink: Colour) {
    let text = wide(words);
    // SAFETY: our own window's context, given back, with the font it had.
    unsafe {
        let to = GetDC(window);
        let mut inside = RECT::default();
        GetClientRect(window, &mut inside);
        let before = SelectObject(to, handle(font));
        SetBkMode(to, TRANSPARENT as i32);
        SetTextColor(to, ink.reference());
        let how = ONE_LINE & !DT_VCENTER;
        windows_sys::Win32::Graphics::Gdi::DrawTextW(
            to,
            text.as_ptr(),
            text.len() as i32 - 1,
            &mut inside,
            how,
        );
        SelectObject(to, before);
        ReleaseDC(window, to);
    }
}

unsafe extern "system" fn receive(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(control) = inner(window) else {
        // SAFETY: the system's own handling.
        return unsafe { DefWindowProcW(window, message, w, l) };
    };
    if message == WM_CLOSE {
        // SAFETY: our own window, asked to go by `remove`.
        unsafe { DestroyWindow(window) };
        return 0;
    }
    if let Some(answer) = control.hear(window, message, w, l) {
        return answer;
    }
    let answer = pass(control.old.get(), window, message, w, l);
    if message == WM_NCDESTROY {
        let gone = CONTROLS.try_with(|all| all.borrow_mut().remove(&(window as isize)));
        drop(gone);
    }
    answer
}

fn brush(colour: Colour) -> HBRUSH {
    BRUSHES.with(|all| {
        // SAFETY: a plain call. A few colours, kept as long as the program.
        *(all.borrow_mut().entry(colour.reference()))
            .or_insert_with(|| unsafe { CreateSolidBrush(colour.reference()) })
    })
}

/// A window that holds controls.
pub(super) struct Holder(Window);

type Hear = dyn Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT>;
/// Draws over the background: the canvas, where it starts, the whole size.
type Draw = dyn Fn(&mut Canvas, [f64; 2], [f64; 2]);

impl Holder {
    /// `hear` gets each message first, and `draw` puts what is behind the controls.
    pub fn new(make: Make, back: Back, hear: Box<Hear>, draw: Box<Draw>) -> Self {
        let make = Make {
            style: make.style | WS_CLIPCHILDREN,
            extended: make.extended | WS_EX_CONTROLPARENT,
            ..make
        };
        Self(Window::new(make, move |window, message, w, l| {
            hear(window, message, w, l).or_else(|| match message {
                WM_ERASEBKGND => Some(1),
                WM_PAINT => {
                    paint_window(window, |canvas, from, size| {
                        let palette = Palette::now();
                        canvas.fill_all(back.colour(palette));
                        draw(canvas, from, size);
                        frames(window, canvas, from, palette);
                    });
                    Some(0)
                }
                WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                    let palette = Palette::now();
                    let behind = match inner(l as HWND) {
                        Some(it) if matches!(it.kind.get(), Kind::Quote(_)) => {
                            it.back.get().colour(palette)
                        }
                        _ => palette.field,
                    };
                    // SAFETY: the system gives the context of the control about to draw.
                    unsafe {
                        SetTextColor(w as HDC, palette.text.reference());
                        SetBkColor(w as HDC, behind.reference());
                    }
                    Some(brush(behind) as LRESULT)
                }
                WM_COMMAND if l != 0 => {
                    let control = inner(l as HWND)?;
                    if (w >> 16) as u32 == EN_CHANGE && !control.quiet.get() {
                        control.tell(Event::Changed);
                    }
                    Some(0)
                }
                WM_LBUTTONDOWN => {
                    set_keyboard(false);
                    None
                }
                _ => None,
            })
        }))
    }

    pub fn window(&self) -> HWND {
        self.0.hwnd()
    }
}

pub(super) fn redraw_all(window: HWND) {
    use windows_sys::Win32::Graphics::Gdi::{RDW_ALLCHILDREN, RDW_INVALIDATE, RedrawWindow};
    // SAFETY: our own window.
    unsafe { RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN) };
}

/// The frames of the fields in this window.
fn frames(window: HWND, canvas: &mut Canvas, from: [f64; 2], palette: Palette) {
    let mut child = null_mut();
    loop {
        // SAFETY: goes through the children of our own window.
        child = unsafe { FindWindowExW(window, child, null(), null()) };
        if child.is_null() {
            return;
        }
        let Some(control) = inner(child) else {
            continue;
        };
        // SAFETY: questions about our own window.
        let (shown, focused) = unsafe {
            let style = GetWindowLongW(child, GWL_STYLE) as u32;
            (style & WS_VISIBLE != 0, GetFocus() == child)
        };
        if !shown || !matches!(control.kind.get(), Kind::Field { .. }) {
            continue;
        }
        let scale = control.scale.get();
        let [left, top, right, bottom] = control.around.get().map(f64::from);
        let area = [left - from[0], top - from[1], right - left, bottom - top];
        canvas.fill_round(area, 8.0 * scale, palette.field);
        let (line, width) = if focused {
            (palette.accent, 2.0 * scale)
        } else {
            (palette.field_line, scale.max(1.0))
        };
        canvas.stroke_round(area, 8.0 * scale, line, width);
    }
}

/// Moves the keyboard to the next control, or the one before. Returns the window it went to.
pub(super) fn tab(root: HWND, back: bool) -> HWND {
    set_keyboard(true);
    // SAFETY: questions about our own windows.
    unsafe {
        let from = GetFocus();
        let from = if IsChild(root, from) != 0 {
            from
        } else {
            null_mut()
        };
        let next = GetNextDlgTabItem(root, from, i32::from(back));
        if !next.is_null() {
            SetFocus(next);
            if matches!(
                inner(next).map(|it| it.kind.get()),
                Some(Kind::Field { many: false, .. })
            ) {
                SendMessageW(next, EM_SETSEL, 0, -1);
            }
            redraw_all(root);
        }
        next
    }
}

/// The control that has the keyboard, when it is one of these.
pub(super) fn focused_kind() -> Option<Kind> {
    // SAFETY: a plain question.
    let window = unsafe { GetFocus() };
    inner(window).map(|inner| inner.kind.get())
}

pub(super) fn is_down(key: u16) -> bool {
    // SAFETY: a plain question about the key at the time of the message.
    unsafe { GetKeyState(i32::from(key)) < 0 }
}

pub(super) const BIG: Words = words(16.0, HEAVY, Ink::Text).wrapped();
pub(super) const CAPTION: Words = words(12.0, REGULAR, Ink::Muted);
pub(super) const BODY: Words = words(13.0, REGULAR, Ink::Text);
pub(super) const WARNING: Words = words(12.0, BOLD, Ink::Warning);
/// A choice of a form, and what is under it.
pub(super) const CHOICE: Words = words(13.5, SEMIBOLD, Ink::Text).wrapped();
pub(super) const ABOUT: Words = words(12.5, REGULAR, Ink::Muted).wrapped();

pub(super) fn round_card(canvas: &mut Canvas, area: [f64; 4], scale: f64, palette: Palette) {
    if let Some(path) = round(area, 18.0 * scale) {
        canvas.fill(&path, palette.card);
    }
}

/// Opens the choices under their control. Returns the one picked, unless it was already.
pub(super) fn choose(
    mtm: MainThreadMarker,
    control: &Control,
    options: &[String],
    picked: usize,
) -> Option<usize> {
    let items: Vec<MenuItem> = (options.iter().enumerate())
        .map(|(at, title)| MenuItem::Action {
            title: title.clone(),
            checked: at == picked,
        })
        .collect();
    // SAFETY: a question about our own window.
    let root = unsafe { GetAncestor(control.window(), GA_ROOT) };
    popup_menu_at(mtm, &items, control.below(), root).filter(|it| *it != picked)
}

/// Enter presses what has the keyboard, as Space does.
pub(super) fn press_focused() -> bool {
    match focused_kind() {
        None | Some(Kind::Field { .. } | Kind::Quote(_) | Kind::Slider(_)) => false,
        // SAFETY: a message without pointers to our own window.
        Some(_) => unsafe {
            SendMessageW(GetFocus(), BM_CLICK, 0, 0);
            true
        },
    }
}
