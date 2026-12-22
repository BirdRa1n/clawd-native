//! A window with a title bar whose content scrolls, for the Dashboard and Settings.

use super::canvas::{Canvas, Colour, circle};
use super::caption::{Caption, TALL};
use super::displays;
use super::focus::bring_forward;
use super::kit::{self, Back, Control, Holder, Kind, is_down};
use super::main_loop::{FrameClock, Listener, MainThreadMarker, Told, filter_keys, listen};
use super::motion::{self as moves, now, to_go};
use super::palette::Palette;
use super::popup::dress;
use super::text::{BOLD, DT_CENTER, Font, ONE_LINE};
use super::tooltip::Hints;
use super::window::{Make, point_of, wide};
use crate::Rect;
use clawd_core::hud::Badge;
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// What happened to the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Said {
    /// It is about to go away.
    Closing,
    /// The keyboard went to another window.
    LeftKeyboard,
    /// It has another size, or is on a display of another scale.
    Resized,
}

/// What is drawn behind the controls, in points of the page.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Mark {
    Card(Rect),
    Line(Rect),
    Dot(Rect, Badge),
    /// Letters for an agent, this many times as large as usual.
    Letters(Rect, String, f64),
    /// The key of a card; grey when it is gone.
    Digit(Rect, u8, bool, f64),
}

/// The page inside its view, which moves as it scrolls.
#[derive(Default)]
struct Scroll {
    view: Cell<isize>,
    page: Cell<isize>,
    bar: Cell<isize>,
    /// Where on the knob of the bar the pointer took it.
    held: Cell<Option<i32>>,
    over: Cell<bool>,
    /// In pixels.
    height: Cell<i32>,
    offset: Cell<i32>,
    /// How far below its place the page is on its way in.
    below: Cell<i32>,
    /// What is left of the turns of a wheel finer than a line.
    wheel: Cell<i32>,
}

fn client(window: HWND) -> [i32; 2] {
    let mut inside = RECT::default();
    // SAFETY: our own window.
    unsafe { GetClientRect(window, &mut inside) };
    [inside.right, inside.bottom]
}

fn redraw(window: HWND) {
    // SAFETY: our own window.
    unsafe { windows_sys::Win32::Graphics::Gdi::InvalidateRect(window, std::ptr::null(), 0) };
}

fn scale_of(window: HWND) -> f64 {
    // SAFETY: a question about our own window.
    f64::from(unsafe { GetDpiForWindow(window) }.max(96)) / 96.0
}

impl Scroll {
    fn view(&self) -> HWND {
        self.view.get() as HWND
    }

    fn page(&self) -> HWND {
        self.page.get() as HWND
    }

    fn to(&self, offset: i32) {
        let [_, tall] = client(self.view());
        let offset = offset.clamp(0, (self.height.get() - tall).max(0));
        let moved = self.offset.replace(offset) != offset;
        redraw(self.bar.get() as HWND);
        if moved {
            self.place();
        }
    }

    fn top(&self) -> i32 {
        self.below.get() - self.offset.get()
    }

    fn place(&self) {
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE;
            SetWindowPos(self.page(), null_mut(), 0, self.top(), 0, 0, how);
        }
    }

    /// Where the knob of the bar begins and how long it is; nothing when all of the page shows.
    fn knob(&self) -> Option<[i32; 2]> {
        let [_, tall] = client(self.view());
        knob_in(tall, self.height.get(), self.offset.get())
    }

    /// What happens to the bar at the right of the page.
    fn hear_bar(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let y = point_of(l)[1];
        match message {
            WM_MOUSEWHEEL => return self.hear(window, message, w),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let [top, long] = self.knob()?;
                if (top..top + long).contains(&y) {
                    self.held.set(Some(y - top));
                    // SAFETY: our own window.
                    unsafe { SetCapture(window) };
                } else {
                    let [_, tall] = client(self.view());
                    self.by(tall * 9 / 10 * (y - top).signum());
                }
            }
            WM_LBUTTONUP => {
                self.held.set(None);
                // SAFETY: a plain call.
                unsafe { ReleaseCapture() };
            }
            WM_CAPTURECHANGED => self.held.set(None),
            WM_MOUSEMOVE => {
                if !self.over.replace(true) {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    };
                    // SAFETY: a structure with its size, about our own window.
                    unsafe { TrackMouseEvent(&mut track) };
                }
                if let (Some(held), Some([_, long])) = (self.held.get(), self.knob()) {
                    let [_, tall] = client(self.view());
                    let room = f64::from((tall - long).max(1));
                    let hidden = f64::from(self.height.get() - tall);
                    self.to((f64::from(y - held) / room * hidden).round() as i32);
                }
            }
            WM_MOUSELEAVE => self.over.set(false),
            _ => return None,
        }
        redraw(window);
        Some(0)
    }

    fn draw_bar(&self, canvas: &mut Canvas, from: [f64; 2], [wide, _]: [f64; 2]) {
        let Some([top, long]) = self.knob() else {
            return;
        };
        let looked_at = self.over.get() || self.held.get().is_some();
        let thick = wide * if looked_at { 0.55 } else { 0.4 };
        let area = [
            (wide - thick) / 2.0 - from[0],
            f64::from(top) + 2.0 - from[1],
            thick,
            f64::from(long) - 4.0,
        ];
        let ink = (Palette::now().muted).alpha(if looked_at { 0.75 } else { 0.4 });
        canvas.fill_round(area, thick / 2.0, ink);
    }

    fn by(&self, pixels: i32) {
        self.to(self.offset.get() + pixels);
    }

    /// So that this control can be seen.
    fn show(&self, control: HWND) {
        let mut area = RECT::default();
        // SAFETY: our own windows; a rectangle is two points.
        unsafe {
            if IsChild(self.page(), control) == 0 {
                return;
            }
            GetClientRect(control, &mut area);
            MapWindowPoints(control, self.page(), (&raw mut area).cast::<POINT>(), 2);
        }
        let room = (24.0 * scale_of(control)) as i32;
        let [_, tall] = client(self.view());
        if area.top - room < self.offset.get() {
            self.to(area.top - room);
        } else if area.bottom + room > self.offset.get() + tall {
            self.to(area.bottom + room - tall);
        }
    }

    fn hear(&self, window: HWND, message: u32, w: WPARAM) -> Option<LRESULT> {
        let line = (40.0 * scale_of(window)) as i32;
        let [_, tall] = client(window);
        match message {
            WM_MOUSEWHEEL => {
                let mut lines = 3_u32;
                // SAFETY: a place for the result, of the kind this question has.
                unsafe {
                    SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, (&raw mut lines).cast(), 0);
                }
                let turned = self.wheel.get() + i32::from((w >> 16) as u16 as i16);
                let each = if lines == u32::MAX {
                    tall
                } else {
                    line * lines as i32
                };
                let pixels = turned * each / 120;
                // The rest counts with the next turn.
                self.wheel.set(if each == 0 {
                    0
                } else {
                    turned - pixels * 120 / each
                });
                self.by(-pixels);
            }
            WM_VSCROLL => match (w & 0xffff) as i32 {
                SB_LINEUP => self.by(-line),
                SB_LINEDOWN => self.by(line),
                SB_PAGEUP => self.by(-tall * 9 / 10),
                SB_PAGEDOWN => self.by(tall * 9 / 10),
                SB_TOP => self.to(0),
                SB_BOTTOM => self.to(self.height.get()),
                _ => {}
            },
            _ => return None,
        }
        Some(0)
    }
}

/// The bar at the right of the page, in points.
pub(super) const BAR: f64 = 12.0;

/// Where the knob begins and how long it is, for a page this high seen through this much.
fn knob_in(tall: i32, height: i32, offset: i32) -> Option<[i32; 2]> {
    const LEAST: i32 = 36;
    let hidden = height - tall;
    if hidden <= 0 || tall <= LEAST {
        return None;
    }
    let part =
        |of: i32, by: i32, whole: i32| (i64::from(of) * i64::from(by) / i64::from(whole)) as i32;
    let long = part(tall, tall, height).max(LEAST);
    Some([part(tall - long, offset, hidden), long])
}

/// A page that appears as it comes up to its place.
struct Coming {
    /// Since when, how long it waits, and from how far below in points.
    since: Cell<Option<(f64, f64, f64)>>,
    scroll: Rc<Scroll>,
    clock: std::cell::OnceCell<FrameClock>,
}

impl Coming {
    const LASTS: f64 = 420.0;
    const APPEARS: f64 = 260.0;

    fn new(scroll: Rc<Scroll>) -> Rc<Self> {
        let this = Rc::new(Self {
            since: Cell::new(None),
            scroll,
            clock: std::cell::OnceCell::new(),
        });
        let own = Rc::downgrade(&this);
        let clock = FrameClock::new(moves::frame_time(), move || {
            if let Some(this) = own.upgrade() {
                this.step();
            }
        });
        let _ = this.clock.set(clock);
        this
    }

    fn start(&self, wait: f64, far: f64) {
        self.since.set(Some((now(), wait, far)));
        self.step();
        self.clock.get().inspect(|clock| clock.start());
    }

    fn step(&self) {
        let Some((since, wait, far)) = self.since.get() else {
            return;
        };
        let (now, start) = (now(), since + wait);
        let done = now >= start + Self::LASTS;
        let scale = scale_of(self.scroll.page());
        let below = far * to_go(now, start, Self::LASTS) * scale;
        self.scroll.below.set(below.round() as i32);
        self.scroll.place();
        show_through(
            self.scroll.page(),
            (!done).then(|| 1.0 - to_go(now, start, Self::APPEARS)),
        );
        if done {
            self.since.set(None);
            self.clock.get().inspect(|clock| clock.stop());
        }
    }
}

/// How much a window inside another one shows; `None` for all, as any window.
fn show_through(window: HWND, shows: Option<f64>) {
    // SAFETY: our own window. A system that knows this only for whole windows refuses it.
    unsafe {
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        match shows {
            Some(shows) => {
                if style & WS_EX_LAYERED == 0 {
                    SetWindowLongW(window, GWL_EXSTYLE, (style | WS_EX_LAYERED) as i32);
                }
                let alpha = (shows.clamp(0.0, 1.0) * 255.0) as u8;
                SetLayeredWindowAttributes(window, 0, alpha, LWA_ALPHA);
            }
            None if style & WS_EX_LAYERED != 0 => {
                SetWindowLongW(window, GWL_EXSTYLE, (style & !WS_EX_LAYERED) as i32);
                kit::redraw_all(window);
            }
            None => {}
        }
    }
}

pub(super) struct Screen {
    coming: Rc<Coming>,
    caption: Rc<Caption>,
    /// It stays open whatever is pressed.
    held: Rc<Cell<bool>>,
    top: Holder,
    _view: Holder,
    bar: Holder,
    page: Holder,
    pub hints: Hints,
    scroll: Rc<Scroll>,
    marks: Rc<RefCell<Vec<Mark>>>,
    /// Room at the left of the page, over it and below it for something else, in points.
    room: Cell<[f64; 3]>,
    /// Where it was put, and the pixels that made.
    given: Cell<(Rect, [i32; 4])>,
    /// The window that had the keyboard before.
    before: Cell<isize>,
    _colours: Listener,
}

type OnSaid = Rc<dyn Fn(Said)>;
type OnKey = dyn Fn(&MSG) -> bool;

fn draw_marks(canvas: &mut Canvas, from: [f64; 2], scale: f64, marks: &[Mark]) {
    let palette = Palette::now();
    let place = |area: &Rect| {
        let [left, top, right, bottom] = kit::pixels(*area, scale).map(f64::from);
        [left - from[0], top - from[1], right - left, bottom - top]
    };
    for mark in marks {
        match mark {
            Mark::Card(area) => kit::round_card(canvas, place(area), scale, palette),
            Mark::Line(area) => canvas.fill_round(place(area), 0.0, palette.line),
            Mark::Dot(area, badge) => {
                let [x, y, w, h] = place(area);
                let dot = circle([x + w / 2.0, y + h / 2.0], w / 2.0);
                dot.inspect(|dot| canvas.fill(dot, palette.dot(*badge)));
            }
            Mark::Letters(area, letters, size) => {
                let area = place(area);
                canvas.fill_round(area, 10.0 * scale, palette.line);
                let font = Font::new(11.0 * scale * size, BOLD);
                let how = ONE_LINE | DT_CENTER;
                canvas.text(letters, font, area, how, palette.text);
            }
            Mark::Digit(area, digit, gone, size) => {
                let area = place(area);
                let (behind, ink) = if *gone {
                    (Colour(130, 130, 138, 1.0), Colour::WHITE)
                } else {
                    (palette.accent, palette.on_accent)
                };
                canvas.fill_round(area, 7.0 * scale, behind);
                let font = Font::new(11.0 * scale * size, BOLD);
                canvas.text(&digit.to_string(), font, area, ONE_LINE | DT_CENTER, ink);
            }
        }
    }
}

impl Screen {
    /// Made hidden. `least` is the smallest it gets.
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        frame: Rect,
        least: [f64; 2],
        side: f64,
        on_said: impl Fn(Said) + 'static,
        on_key: impl Fn(&MSG) -> bool + 'static,
    ) -> Self {
        let on_said: OnSaid = Rc::new(on_said);
        let place = displays::place(frame);
        let make = Make {
            title,
            style: WS_OVERLAPPEDWINDOW,
            frame: place.pixels,
            ..Make::default()
        };
        // What had the keyboard when the window lost it.
        let had = Cell::new(0_isize);
        let said = on_said.clone();
        let caption = Rc::new(Caption::default());
        let held = Rc::new(Cell::new(false));
        let (own, stays) = (caption.clone(), held.clone());
        let hear = move |window: HWND, message, w: WPARAM, l: LPARAM| match message {
            _ if let Some(answer) = own.hear(window, message, w, l) => Some(answer),
            WM_CLOSE if stays.get() => Some(0),
            WM_CLOSE => {
                said(Said::Closing);
                // SAFETY: our own window.
                unsafe { ShowWindow(window, SW_HIDE) };
                Some(0)
            }
            WM_ACTIVATE if w & 0xffff == WA_INACTIVE as usize => {
                // SAFETY: questions about our own windows.
                let focus = unsafe {
                    let focus = GetFocus();
                    if IsChild(window, focus) != 0 {
                        focus
                    } else {
                        null_mut()
                    }
                };
                had.set(focus as isize);
                said(Said::LeftKeyboard);
                None
            }
            WM_SETFOCUS => {
                let focus = had.replace(0) as HWND;
                // SAFETY: only a child of ours that still shows gets the keyboard.
                unsafe {
                    if IsChild(window, focus) != 0 && IsWindowVisible(focus) != 0 {
                        SetFocus(focus);
                    }
                }
                Some(0)
            }
            WM_SIZE => {
                if w as u32 != SIZE_MINIMIZED {
                    redraw(window);
                    said(Said::Resized);
                }
                Some(0)
            }
            WM_DPICHANGED => {
                // SAFETY: the system gives the place it proposes with this message.
                unsafe {
                    let to = *(l as *const RECT);
                    let (w, h) = (to.right - to.left, to.bottom - to.top);
                    let how = SWP_NOZORDER | SWP_NOACTIVATE;
                    SetWindowPos(window, null_mut(), to.left, to.top, w, h, how);
                }
                said(Said::Resized);
                Some(0)
            }
            WM_GETMINMAXINFO => {
                let scale = scale_of(window);
                // SAFETY: the system gives this structure to change.
                let info = unsafe { &mut *(l as *mut MINMAXINFO) };
                info.ptMinTrackSize = POINT {
                    x: (least[0] * scale) as i32,
                    y: (least[1] * scale) as i32,
                };
                Some(0)
            }
            _ => None,
        };
        let own = caption.clone();
        let made = Rc::new(Cell::new(0_isize));
        let top_window = made.clone();
        let draw = move |canvas: &mut Canvas, from: [f64; 2], [w, h]: [f64; 2]| {
            let window = top_window.get() as HWND;
            let scale = scale_of(window);
            let list = [-from[0], -from[1], (side * scale).round(), h];
            canvas.fill_round(list, 0.0, Palette::now().side);
            own.draw(window, canvas, from, w, scale);
        };
        let top = Holder::new(make, Back::Window, Box::new(hear), Box::new(draw));
        let window = top.window();
        made.set(window as isize);
        dress(window);
        let own = window as isize;
        caption.on_change.replace(Some(Box::new(move || {
            redraw(own as HWND);
        })));
        // SAFETY: our own window, which now answers how much of it is its edge.
        unsafe {
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            SetWindowPos(window, null_mut(), 0, 0, 0, 0, how);
        }

        let scroll = Rc::new(Scroll::default());
        let own = scroll.clone();
        let child = |parent: HWND, style| Make {
            style: WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
            parent,
            ..Make::default()
        };
        let view = Holder::new(
            child(window, 0),
            Back::Window,
            Box::new(move |window, message, w, _| own.hear(window, message, w)),
            Box::new(|_, _, _| {}),
        );
        let (own, seen) = (scroll.clone(), scroll.clone());
        let bar = Holder::new(
            child(window, 0),
            Back::Window,
            Box::new(move |window, message, w, l| own.hear_bar(window, message, w, l)),
            Box::new(move |canvas, from, size| seen.draw_bar(canvas, from, size)),
        );
        let marks: Rc<RefCell<Vec<Mark>>> = Rc::default();
        let own = marks.clone();
        let page = Holder::new(
            child(view.window(), 0),
            Back::Window,
            Box::new(|_, _, _, _| None),
            Box::new(move |canvas, from, _| {
                draw_marks(canvas, from, scale_of(window), &own.borrow());
            }),
        );
        scroll.view.set(view.window() as isize);
        scroll.page.set(page.window() as isize);
        scroll.bar.set(bar.window() as isize);

        let own = scroll.clone();
        let keys = move |message: &MSG| {
            if on_key(message) {
                return true;
            }
            if message.message != WM_KEYDOWN {
                return false;
            }
            let [_, tall] = client(own.view());
            // A field, a slider or a choice has its own use for these.
            let free = !matches!(
                kit::focused_kind(),
                Some(Kind::Field { .. } | Kind::Slider(_) | Kind::Quote(_))
            );
            match message.wParam as u16 {
                VK_TAB => own.show(kit::tab(window, is_down(VK_SHIFT))),
                VK_RETURN => return kit::press_focused(),
                VK_PRIOR if free => own.by(-tall * 9 / 10),
                VK_NEXT if free => own.by(tall * 9 / 10),
                VK_HOME if free => own.to(0),
                VK_END if free => own.to(i32::MAX / 2),
                _ => return false,
            }
            true
        };
        let keys: Rc<OnKey> = Rc::new(keys);
        filter_keys(window, Some(keys));
        let own = window as isize;
        let colours = listen(mtm, move |told| {
            if *told == Told::Settings {
                dress(own as HWND);
                kit::redraw_all(own as HWND);
            }
        });
        Self {
            hints: Hints::new(window),
            top,
            _view: view,
            bar,
            page,
            coming: Coming::new(scroll.clone()),
            caption,
            held,
            scroll,
            marks,
            room: Cell::new([side, TALL, 0.0]),
            given: Cell::new((frame, place.pixels)),
            before: Cell::new(0),
            _colours: colours,
        }
    }

    pub fn window(&self) -> HWND {
        self.top.window()
    }

    /// The parent of what scrolls.
    pub fn page(&self) -> HWND {
        self.page.window()
    }

    /// Pixels per point.
    pub fn scale(&self) -> f64 {
        scale_of(self.window())
    }

    /// The part it is dragged by, with its buttons.
    pub fn caption(&self) -> Rc<Caption> {
        self.caption.clone()
    }

    /// One size, for a window whose content always fits.
    pub fn fix_size(&self) {
        self.caption.fixed.set(true);
        // SAFETY: our own window, with styles it can change at any time.
        unsafe {
            let style = GetWindowLongW(self.window(), GWL_STYLE) as u32;
            let style = style & !(WS_THICKFRAME | WS_MAXIMIZEBOX);
            SetWindowLongW(self.window(), GWL_STYLE, style as i32);
            let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            SetWindowPos(self.window(), null_mut(), 0, 0, 0, 0, how);
        }
    }

    /// While `held`, its close button does nothing.
    pub fn hold(&self, held: bool) {
        self.held.set(held);
    }

    /// Room over the page and below it, in points.
    pub fn set_room(&self, above: f64, below: f64) {
        let [side, ..] = self.room.get();
        self.room.set([side, above, below]);
    }

    /// The page comes up from `far` below and appears, after `wait` milliseconds.
    pub fn page_comes(&self, wait: f64, far: f64) {
        if moves::enters() {
            self.coming.start(wait, far);
        }
    }

    /// Inside the borders, in points.
    pub fn size(&self) -> [f64; 2] {
        let scale = self.scale();
        client(self.window()).map(|n| f64::from(n) / scale)
    }

    pub fn set_title(&self, title: &str) {
        // SAFETY: our own window, and a text that lives through the call.
        unsafe { SetWindowTextW(self.window(), wide(title).as_ptr()) };
    }

    /// The title at the top of the window, for one whose page does not say it.
    pub fn show_title(&self, title: &str) {
        if self.caption.title.replace(title.to_owned()) != title {
            redraw(self.window());
        }
    }

    /// Places everything again. `fit` gets the width there is, and gives the height it takes
    /// and what is drawn behind the controls.
    pub fn lay_out(&self, fit: impl Fn(f64) -> (f64, Vec<Mark>)) {
        let scale = self.scale();
        let [w, h] = client(self.window());
        let [side, above, below] = (self.room.get()).map(|n| (n * scale).round() as i32);
        let view = self.scroll.view();
        // SAFETY: our own windows. Nothing is drawn until everything is in place.
        unsafe {
            SendMessageW(self.page(), WM_SETREDRAW, 0, 0);
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            let tall = (h - above - below).max(0);
            // Beside the page: there is always room for the bar, so nothing moves as it comes.
            let bar = (BAR * scale).round() as i32;
            let room = (w - side - bar).max(0);
            SetWindowPos(view, null_mut(), side, above, room, tall, how);
            SetWindowPos(
                self.bar.window(),
                null_mut(),
                w - bar,
                above,
                bar,
                tall,
                how,
            );
            let (height, marks) = fit(f64::from(room) / scale);
            self.marks.replace(marks);
            let height = (height * scale).ceil() as i32;
            self.scroll.height.set(height);
            self.scroll.to(self.scroll.offset.get());
            let y = self.scroll.top();
            SetWindowPos(self.page(), null_mut(), 0, y, room, height.max(tall), how);
            SendMessageW(self.page(), WM_SETREDRAW, 1, 0);
        }
        kit::redraw_all(self.page());
    }

    /// Draws again what is behind the controls.
    pub fn set_marks(&self, marks: Vec<Mark>) {
        if *self.marks.borrow() != marks {
            self.marks.replace(marks);
            redraw(self.page());
        }
    }

    pub fn marks(&self) -> Vec<Mark> {
        self.marks.borrow().clone()
    }

    pub fn scroll_to_top(&self) {
        self.scroll.to(0);
    }

    /// Lets go of what has the keyboard, which ends what is being typed.
    pub fn leave_controls(&self) {
        // SAFETY: questions about our own windows; the keyboard only moves within this one.
        unsafe {
            if IsChild(self.window(), GetFocus()) != 0 {
                SetFocus(self.window());
            }
        }
    }

    /// In front with the keyboard.
    pub fn open(&self) {
        // SAFETY: our own window, and a question about the one in front.
        unsafe {
            let front = GetForegroundWindow();
            if front != self.window() {
                self.before.set(front as isize);
            }
            if IsIconic(self.window()) != 0 {
                ShowWindow(self.window(), SW_RESTORE);
            } else {
                ShowWindow(self.window(), SW_SHOW);
            }
        }
        super::window::raise(self.window());
        bring_forward(self.window() as isize);
    }

    /// Gives the keyboard back to the window that had it, and stays on screen.
    pub fn let_keyboard_go(&self) {
        let before = self.before.get() as HWND;
        // SAFETY: only while the keyboard is ours; a window that is gone refuses it.
        unsafe {
            if self.has_keyboard() && IsWindow(before) != 0 && IsWindowVisible(before) != 0 {
                SetForegroundWindow(before);
            }
        }
    }

    pub fn has_keyboard(&self) -> bool {
        // SAFETY: a plain question.
        unsafe { GetForegroundWindow() == self.window() }
    }

    /// As its close button.
    pub fn close(&self) {
        if self.is_visible() {
            // SAFETY: a message without pointers to our own window.
            unsafe { SendMessageW(self.window(), WM_CLOSE, 0, 0) };
        }
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: a question about our own window.
        unsafe { IsWindowVisible(self.window()) != 0 }
    }

    /// With its title bar and borders.
    pub fn frame(&self) -> Rect {
        let mut now = RECT::default();
        // SAFETY: questions about our own window, with a structure of the size given.
        unsafe {
            if IsIconic(self.window()) != 0 || IsZoomed(self.window()) != 0 {
                // Where it goes back to.
                let mut place = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..WINDOWPLACEMENT::default()
                };
                GetWindowPlacement(self.window(), &mut place);
                now = place.rcNormalPosition;
            } else {
                GetWindowRect(self.window(), &mut now);
            }
        }
        let (given, pixels) = self.given.get();
        let own = [
            now.left,
            now.top,
            now.right - now.left,
            now.bottom - now.top,
        ];
        if own == pixels {
            given
        } else {
            displays::points(now)
        }
    }

    /// As if this key went down or up in the window, for tests.
    pub fn send_key(&self, on_key: &OnKey, key: u32, scan: u32, down: bool, repeat: bool) {
        let message = MSG {
            hwnd: self.window(),
            message: if down { WM_KEYDOWN } else { WM_KEYUP },
            wParam: key as usize,
            lParam: (scan << 16 | u32::from(repeat) << 30) as i32 as isize,
            time: 0,
            pt: POINT::default(),
        };
        on_key(&message);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        filter_keys(self.window(), None);
        // SAFETY: our own window.
        unsafe { ShowWindow(self.window(), SW_HIDE) };
    }
}

/// Controls beside each other in points.
pub(super) fn put(control: &Control, x: f64, y: f64, w: f64, h: f64, scale: f64, size: f64) {
    let area = Rect {
        x,
        y,
        w: w.max(0.0),
        h,
    };
    control.place(area, scale, size);
}

#[cfg(test)]
mod tests {
    use super::knob_in;

    #[test]
    fn the_knob_goes_from_end_to_end() {
        assert_eq!(knob_in(400, 400, 0), None, "all of the page shows");
        assert_eq!(knob_in(400, 800, 0), Some([0, 200]));
        assert_eq!(knob_in(400, 800, 400), Some([200, 200]));
        assert_eq!(knob_in(400, 100_000, 99_600), Some([364, 36]));
    }
}
