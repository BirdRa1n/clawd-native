//! Windows whose messages go to Rust closures, and the panels that float over every app.

use super::canvas::Canvas;
use super::displays::{self, Place};
use super::main_loop::{Listener, MainThreadMarker, Told, listen};
use crate::Rect;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// For the system: UTF-16 with a zero at the end.
pub(super) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|c| *c != 0).chain([0]).collect()
}

/// Takes a message, or leaves it to the system with `None`.
type Handler = dyn Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT>;

thread_local! {
    static HANDLERS: RefCell<HashMap<isize, Rc<Handler>>> = RefCell::default();
    static CLASSES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn receive(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Kept through the call, in which the window may go.
    let handler = HANDLERS
        .try_with(|handlers| handlers.borrow().get(&(hwnd as isize)).cloned())
        .ok()
        .flatten();
    let answer = handler.and_then(|handler| handler(hwnd, message, w, l));
    // SAFETY: the system's own handling, with what it gave us.
    answer.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, message, w, l) })
}

fn register(class: &str) {
    let known = CLASSES.with(|classes| classes.borrow().iter().any(|own| own == class));
    if known {
        return;
    }
    let name = wide(class);
    // SAFETY: the structure has its size, and the name lives through the call.
    unsafe {
        let instance = GetModuleHandleW(null());
        let mut info: WNDCLASSEXW = std::mem::zeroed();
        info.cbSize = size_of::<WNDCLASSEXW>() as u32;
        info.style = CS_DBLCLKS;
        info.lpfnWndProc = Some(receive);
        info.hInstance = instance;
        info.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        // The program's own icon, when it has one.
        info.hIcon = LoadIconW(instance, std::ptr::without_provenance(1));
        info.lpszClassName = name.as_ptr();
        RegisterClassExW(&info);
    }
    CLASSES.with(|classes| classes.borrow_mut().push(class.into()));
}

const CLASS: &str = "ClawdNative";

/// How a window is made.
pub(super) struct Make<'a> {
    pub class: &'a str,
    pub title: &'a str,
    pub style: u32,
    pub extended: u32,
    /// In pixels: left, top, width and height.
    pub frame: [i32; 4],
    pub parent: HWND,
}

impl Default for Make<'_> {
    fn default() -> Self {
        Self {
            class: CLASS,
            title: "",
            style: WS_POPUP,
            extended: 0,
            frame: [0; 4],
            parent: null_mut(),
        }
    }
}

/// A window of this program, destroyed when dropped.
pub(super) struct Window(HWND);

impl Window {
    pub fn new(
        make: Make,
        handler: impl Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT> + 'static,
    ) -> Self {
        super::prepare_process();
        register(make.class);
        let [x, y, w, h] = make.frame;
        // SAFETY: the strings live through the call, and the class is registered.
        let hwnd = unsafe {
            CreateWindowExW(
                make.extended,
                wide(make.class).as_ptr(),
                wide(make.title).as_ptr(),
                make.style,
                x,
                y,
                w,
                h,
                make.parent,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        assert!(!hwnd.is_null(), "Windows made no window");
        HANDLERS.with(|handlers| {
            (handlers.borrow_mut()).insert(hwnd as isize, Rc::new(handler));
        });
        Self(hwnd)
    }

    /// Never shown, but told what every program is.
    pub fn hidden(
        class: &str,
        handler: impl Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT> + 'static,
    ) -> Self {
        let make = Make {
            class,
            extended: WS_EX_TOOLWINDOW,
            ..Make::default()
        };
        Self::new(make, handler)
    }

    pub fn hwnd(&self) -> HWND {
        self.0
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: made by `new` on this thread and destroyed once.
        unsafe { DestroyWindow(self.0) };
        let gone = HANDLERS
            .try_with(|handlers| handlers.borrow_mut().remove(&(self.0 as isize)))
            .ok();
        drop(gone);
    }
}

/// The low and high halves of a message's number, as signed coordinates.
pub(super) fn point_of(l: LPARAM) -> [i32; 2] {
    [
        i32::from(l as u16 as i16),
        i32::from((l >> 16) as u16 as i16),
    ]
}

/// A borderless panel over every app that never becomes the active window. It shows a picture
/// with transparency.
pub(super) struct Panel {
    window: Window,
    on_top: Rc<Cell<bool>>,
    visible: Rc<Cell<bool>>,
    frame: Cell<Rect>,
    place: Cell<Place>,
    /// Goes above the others again when another window comes to the front.
    _front: Listener,
}

impl Panel {
    /// Hidden. `through` lets the mouse reach what is below.
    pub fn new(
        mtm: MainThreadMarker,
        frame: Rect,
        through: bool,
        handler: impl Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT> + 'static,
    ) -> Self {
        let place = displays::place(frame);
        let through = if through { WS_EX_TRANSPARENT } else { 0 };
        let make = Make {
            extended: FLOATING | WS_EX_LAYERED | through,
            frame: place.pixels,
            ..Make::default()
        };
        let window = Window::new(make, move |hwnd, message, w, l| {
            handler(hwnd, message, w, l).or(match message {
                WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as LRESULT),
                _ => None,
            })
        });
        let (on_top, visible) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(false)));
        let front = stay_above(mtm, window.hwnd(), on_top.clone(), visible.clone());
        Self {
            window,
            on_top,
            visible,
            frame: Cell::new(frame),
            place: Cell::new(place),
            _front: front,
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    pub fn show(&self) {
        if !self.visible.replace(true) {
            show_without_focus(self.hwnd(), self.on_top.get());
        }
    }

    pub fn hide(&self) {
        if self.visible.replace(false) {
            // SAFETY: our own window.
            unsafe { ShowWindow(self.hwnd(), SW_HIDE) };
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }

    pub fn set_on_top(&self, on_top: bool) {
        if self.on_top.replace(on_top) != on_top {
            set_level(self.hwnd(), on_top);
        }
    }

    pub fn frame(&self) -> Rect {
        self.frame.get()
    }

    /// Pixels per point where it is.
    pub fn scale(&self) -> f64 {
        self.place.get().scale
    }

    /// Its size in pixels.
    pub fn pixels(&self) -> [i32; 2] {
        let [.., w, h] = self.place.get().pixels;
        [w, h]
    }

    /// Moves it. Whether it needs another picture, because of its size or its display.
    pub fn set_frame(&self, frame: Rect) -> bool {
        self.frame.set(frame);
        let place = displays::place(frame);
        let before = self.place.replace(place);
        if before == place {
            return false;
        }
        let [x, y, w, h] = place.pixels;
        let same = before.pixels[2..] == place.pixels[2..] && before.scale == place.scale;
        let resize = if same { SWP_NOSIZE } else { 0 };
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | resize;
            SetWindowPos(self.hwnd(), null_mut(), x, y, w, h, how);
        }
        !same
    }

    /// Shows this picture, of the panel's size.
    pub fn present(&self, canvas: &Canvas) {
        self.present_as(canvas, 1.0, 0.0);
    }

    /// The same, showing only this much of it, this far below its place in points.
    pub fn present_as(&self, canvas: &Canvas, shows: f64, down: f64) {
        let [x, y, ..] = self.place.get().pixels;
        let y = y + (down * self.scale()).round() as i32;
        let [w, h] = canvas.size();
        let size = SIZE { cx: w, cy: h };
        let at = POINT { x, y };
        let from = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (shows * 255.0).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: the canvas holds its bitmap in this context, with colours multiplied by alpha.
        unsafe {
            UpdateLayeredWindow(
                self.hwnd(),
                null_mut(),
                &at,
                &size,
                canvas.context(),
                &from,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

/// What every floating window has: no button in the taskbar, and it never takes the keyboard.
pub(super) const FLOATING: u32 = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;

/// Where a window above every other goes: to the front, or right behind a menu of ours that is
/// open. Opening a menu changes the window in front, and what floats would cover it.
fn front() -> HWND {
    let class = wide("#32768");
    let mut behind = null_mut();
    let mut menu = null_mut();
    loop {
        // SAFETY: plain questions, with a name that lives through the call and a place for the
        // result. The windows come from the front one down, so the last is a menu's first list.
        unsafe {
            menu = FindWindowExW(null_mut(), menu, class.as_ptr(), null());
            if menu.is_null() {
                break;
            }
            let mut process = 0;
            GetWindowThreadProcessId(menu, &mut process);
            if process == std::process::id() && IsWindowVisible(menu) != 0 {
                behind = menu;
            }
        }
    }
    if behind.is_null() {
        HWND_TOPMOST
    } else {
        behind
    }
}

pub(super) fn show_without_focus(hwnd: HWND, on_top: bool) {
    let level = if on_top { front() } else { HWND_TOP };
    // SAFETY: our own window.
    unsafe {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER;
        SetWindowPos(hwnd, level, 0, 0, 0, 0, how);
    }
}

/// Above every window, or among the other apps' windows.
pub(super) fn set_level(hwnd: HWND, on_top: bool) {
    let level = if on_top { front() } else { HWND_NOTOPMOST };
    // SAFETY: our own window.
    unsafe {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        SetWindowPos(hwnd, level, 0, 0, 0, 0, how);
    }
}

/// Over the other programs' windows, for a window the owner asked for. Windows may refuse to make
/// it the active one, and then would leave it behind them.
pub(super) fn raise(hwnd: HWND) {
    // SAFETY: our own window.
    unsafe {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, how);
        SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, how);
    }
}

/// Another program's window above every window can cover it: it goes above again when the window
/// in front changes.
pub(super) fn stay_above(
    mtm: MainThreadMarker,
    hwnd: HWND,
    on_top: Rc<Cell<bool>>,
    visible: Rc<Cell<bool>>,
) -> Listener {
    let hwnd = hwnd as isize;
    listen(mtm, move |told| {
        if *told == Told::Front && on_top.get() && visible.get() {
            set_level(hwnd as HWND, true);
        }
    })
}

/// Whether this window is above every other kind, for tests.
pub fn is_topmost(hwnd: isize) -> bool {
    // SAFETY: a plain question; a window that is gone answers zero.
    unsafe { GetWindowLongW(hwnd as HWND, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 }
}
