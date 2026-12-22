//! A window with a title bar whose content scrolls, for the Dashboard and Settings.

use super::canvas::{Canvas, Colour, circle};
use super::displays;
use super::focus::bring_forward;
use super::kit::{self, Back, Control, Holder, Kind, is_down};
use super::main_loop::{Listener, MainThreadMarker, Told, filter_keys, listen};
use super::palette::Palette;
use super::popup::dress;
use super::text::{BOLD, DT_CENTER, Font, ONE_LINE};
use super::tooltip::Hints;
use super::window::{Make, wide};
use crate::Rect;
use clawd_core::hud::Badge;
use std::cell::{Cell, RefCell};
use std::ptr::null_mut;
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::MapWindowPoints;
use windows_sys::Win32::UI::Controls::SetScrollInfo;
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
    /// In pixels.
    height: Cell<i32>,
    offset: Cell<i32>,
    /// What is left of the turns of a wheel finer than a line.
    wheel: Cell<i32>,
}

fn client(window: HWND) -> [i32; 2] {
    let mut inside = RECT::default();
    // SAFETY: our own window.
    unsafe { GetClientRect(window, &mut inside) };
    [inside.right, inside.bottom]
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
        let info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMin: 0,
            nMax: (self.height.get() - 1).max(0),
            nPage: tall.max(0) as u32,
            nPos: offset,
            nTrackPos: 0,
        };
        // SAFETY: our own windows, and a structure with its size.
        unsafe {
            SetScrollInfo(self.view(), SB_VERT, &info, 1);
            if moved {
                let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE;
                SetWindowPos(self.page(), null_mut(), 0, -offset, 0, 0, how);
            }
        }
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
                SB_THUMBTRACK | SB_THUMBPOSITION => {
                    let mut info = SCROLLINFO {
                        cbSize: size_of::<SCROLLINFO>() as u32,
                        fMask: SIF_TRACKPOS,
                        ..SCROLLINFO::default()
                    };
                    // SAFETY: our own window, and a structure with its size.
                    unsafe { GetScrollInfo(window, SB_VERT, &mut info) };
                    self.to(info.nTrackPos);
                }
                _ => {}
            },
            _ => return None,
        }
        Some(0)
    }
}

pub(super) struct Screen {
    top: Holder,
    _view: Holder,
    page: Holder,
    pub hints: Hints,
    scroll: Rc<Scroll>,
    marks: Rc<RefCell<Vec<Mark>>>,
    /// Room at the left of the page for something else, in points.
    side: f64,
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
                canvas.fill_round(area, 7.0 * scale, palette.line);
                let font = Font::new(11.0 * scale * size, BOLD);
                let how = ONE_LINE | DT_CENTER;
                canvas.text(letters, font, area, how, palette.muted);
            }
            Mark::Digit(area, digit, gone, size) => {
                let area = place(area);
                let (behind, ink) = if *gone {
                    (Colour(130, 130, 138, 1.0), Colour::WHITE)
                } else {
                    (palette.accent, palette.on_accent)
                };
                canvas.fill_round(area, 5.0 * scale, behind);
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
        let hear = move |window: HWND, message, w: WPARAM, l: LPARAM| match message {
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
        let behind = if side > 0.0 { Back::Side } else { Back::Window };
        let top = Holder::new(make, behind, Box::new(hear), Box::new(|_, _, _| {}));
        let window = top.window();
        dress(window);

        let scroll = Rc::new(Scroll::default());
        let own = scroll.clone();
        let child = |parent: HWND, style| Make {
            style: WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
            parent,
            ..Make::default()
        };
        let view = Holder::new(
            child(window, WS_VSCROLL),
            Back::Window,
            Box::new(move |window, message, w, _| own.hear(window, message, w)),
            Box::new(|_, _, _| {}),
        );
        dress(view.window());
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
        let (own, inner) = (window as isize, view.window() as isize);
        let colours = listen(mtm, move |told| {
            if *told == Told::Settings {
                dress(own as HWND);
                dress(inner as HWND);
                kit::redraw_all(own as HWND);
            }
        });
        Self {
            hints: Hints::new(window),
            top,
            _view: view,
            page,
            scroll,
            marks,
            side,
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

    /// Inside the title bar and the borders, in points.
    pub fn size(&self) -> [f64; 2] {
        let scale = self.scale();
        client(self.window()).map(|n| f64::from(n) / scale)
    }

    pub fn set_title(&self, title: &str) {
        // SAFETY: our own window, and a text that lives through the call.
        unsafe { SetWindowTextW(self.window(), wide(title).as_ptr()) };
    }

    /// Places everything again. `fit` gets the width there is, and gives the height it takes
    /// and what is drawn behind the controls.
    pub fn lay_out(&self, fit: impl Fn(f64) -> (f64, Vec<Mark>)) {
        let scale = self.scale();
        let [w, h] = client(self.window());
        let side = (self.side * scale).round() as i32;
        let view = self.scroll.view();
        // SAFETY: our own windows. Nothing is drawn until everything is in place.
        unsafe {
            SendMessageW(self.page(), WM_SETREDRAW, 0, 0);
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(view, null_mut(), side, 0, (w - side).max(0), h, how);
            // The scroll bar comes or goes with the height, and takes some of the width.
            for _ in 0..2 {
                let [room, tall] = client(view);
                let (height, marks) = fit(f64::from(room) / scale);
                self.marks.replace(marks);
                let height = (height * scale).ceil() as i32;
                self.scroll.height.set(height);
                self.scroll.to(self.scroll.offset.get());
                let y = -self.scroll.offset.get();
                SetWindowPos(self.page(), null_mut(), 0, y, room, height.max(tall), how);
                if client(view)[0] == room {
                    break;
                }
            }
            SendMessageW(self.page(), WM_SETREDRAW, 1, 0);
        }
        kit::redraw_all(self.page());
    }

    /// Draws again what is behind the controls.
    pub fn set_marks(&self, marks: Vec<Mark>) {
        if *self.marks.borrow() != marks {
            self.marks.replace(marks);
            use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
            // SAFETY: our own window.
            unsafe { InvalidateRect(self.page(), std::ptr::null(), 0) };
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
