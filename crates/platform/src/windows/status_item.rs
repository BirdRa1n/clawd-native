use super::canvas::Canvas;
use super::main_loop::{Listener, MainThreadMarker, Told, listen};
use super::menu::popup_menu;
use super::system::taskbar_is_dark;
use super::window::Window;
use crate::MenuItem;
use resvg::{tiny_skia, usvg};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, SM_CXSMICON, WM_APP, WM_CONTEXTMENU,
};

const CLICKED: u32 = WM_APP + 1;
/// What a key press on the icon sends.
const KEY_SELECT: u32 = NIN_SELECT | 1;

/// The window of the icon that is shown, or zero.
static SHOWN: AtomicIsize = AtomicIsize::new(0);
const ID: u32 = 1;

/// The icon in the notification area now, for a notice from any thread.
pub(super) fn shown_icon() -> Option<(HWND, u32)> {
    let window = SHOWN.load(Ordering::Relaxed);
    (window != 0).then_some((window as HWND, ID))
}

/// Writes as much of a text as fits, whole letters only, with its ending zero.
pub(super) fn room_for(to: &mut [u16], text: &str) {
    let mut room = to.len() - 1;
    let mut at = 0;
    for letter in text.chars() {
        let size = letter.len_utf16();
        if size > room {
            break;
        }
        letter.encode_utf16(&mut to[at..]);
        (at, room) = (at + size, room - size);
    }
    to[at] = 0;
}

struct Icon {
    window: Window,
    /// Only its shape is used.
    shape: usvg::Tree,
    handle: Cell<HICON>,
    tip: RefCell<String>,
    dark: Cell<bool>,
}

impl Icon {
    fn data(&self) -> NOTIFYICONDATAW {
        // SAFETY: zeros are a valid value for each field left out.
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.window.hwnd();
        data.uID = ID;
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = CLICKED;
        data.hIcon = self.handle.get();
        room_for(&mut data.szTip, &self.tip.borrow());
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        data
    }

    fn send(&self, what: u32) -> bool {
        // SAFETY: a structure with its size, about our own window.
        unsafe { Shell_NotifyIconW(what, &self.data()) != 0 }
    }

    fn add(&self) {
        SHOWN.store(self.window.hwnd() as isize, Ordering::Relaxed);
        // One left from before the taskbar started again would be in the way.
        self.send(NIM_DELETE);
        if self.send(NIM_ADD) {
            self.send(NIM_SETVERSION);
        }
    }

    fn draw(&self) {
        let dark = taskbar_is_dark();
        self.dark.set(dark);
        let old = self.handle.replace(icon_of(&self.shape, dark));
        if !old.is_null() {
            // SAFETY: made by `icon_of`, and the taskbar has its own copy.
            unsafe { DestroyIcon(old) };
        }
    }
}

/// The shape in white for a dark taskbar, or in black.
fn icon_of(shape: &usvg::Tree, dark: bool) -> HICON {
    // SAFETY: plain questions.
    let side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) }.max(16);
    let Some(mut pixmap) = tiny_skia::Pixmap::new(side as u32, side as u32) else {
        return std::ptr::null_mut();
    };
    let size = shape.size();
    let scale = side as f32 / size.width().max(size.height());
    let (x, y) = (
        (side as f32 - size.width() * scale) / 2.0,
        (side as f32 - size.height() * scale) / 2.0,
    );
    let place = tiny_skia::Transform::from_row(scale, 0.0, 0.0, scale, x, y);
    resvg::render(shape, place, &mut pixmap.as_mut());
    let Some(mut canvas) = Canvas::new([side, side]) else {
        return std::ptr::null_mut();
    };
    let ink = if dark { 255 } else { 0 };
    let drawn = pixmap.data().as_chunks::<4>().0;
    for (to, [.., alpha]) in canvas.pixels_mut().iter_mut().zip(drawn) {
        // Icons have colours that are not multiplied.
        *to = u32::from_le_bytes([ink, ink, ink, *alpha]);
    }
    // SAFETY: the canvas's bits are copied into a bitmap of the same size and kind; both
    // bitmaps are copied into the icon and freed.
    unsafe {
        let bits = canvas.bytes().as_ptr().cast();
        let colour = CreateBitmap(side, side, 1, 32, bits);
        let nothing = vec![0_u8; (side as usize).div_ceil(16) * 2 * side as usize];
        let mask = CreateBitmap(side, side, 1, 1, nothing.as_ptr().cast());
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: colour,
        });
        DeleteObject(colour);
        DeleteObject(mask);
        icon
    }
}

/// Icon in the notification area with a menu. It is removed when dropped.
pub struct StatusItem {
    icon: Rc<Icon>,
    _listener: Listener,
}

impl StatusItem {
    /// `icon` is an SVG; only its shape is used. `items` is asked each time the menu opens.
    /// Returns `None` if the icon cannot be read.
    pub fn new(
        mtm: MainThreadMarker,
        icon: &[u8],
        name: &str,
        items: impl Fn() -> Vec<MenuItem> + 'static,
        on_choose: impl Fn(usize) + 'static,
    ) -> Option<Self> {
        let shape =
            usvg::Tree::from_data(icon, &usvg::Options::default(), &usvg::Resolvers::default())
                .ok()?;
        let window = Window::hidden("ClawdNativeTray", move |_, message, _, l| {
            let what = l as u16 as u32;
            if message != CLICKED {
                return None;
            }
            if [WM_CONTEXTMENU, NIN_SELECT, KEY_SELECT].contains(&what)
                && let Some(chosen) = popup_menu(mtm, &items())
            {
                on_choose(chosen);
            }
            Some(0)
        });
        let icon = Rc::new(Icon {
            window,
            shape,
            handle: Cell::new(std::ptr::null_mut()),
            tip: RefCell::new(name.to_owned()),
            dark: Cell::new(false),
        });
        icon.draw();
        icon.add();
        let own: Weak<Icon> = Rc::downgrade(&icon);
        let listener = listen(mtm, move |told| {
            let Some(icon) = own.upgrade() else { return };
            match told {
                Told::Taskbar => {
                    icon.draw();
                    icon.add();
                }
                Told::Settings if taskbar_is_dark() != icon.dark.get() => {
                    icon.draw();
                    icon.send(NIM_MODIFY);
                }
                _ => {}
            }
        });
        Some(Self {
            icon,
            _listener: listener,
        })
    }

    /// What shows when the cursor rests on the icon.
    pub fn set_tool_tip(&self, _mtm: MainThreadMarker, text: &str) {
        if *self.icon.tip.borrow() != text {
            self.icon.tip.replace(text.to_owned());
            self.icon.send(NIM_MODIFY);
        }
    }
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        SHOWN.store(0, Ordering::Relaxed);
        self.icon.send(NIM_DELETE);
        let handle = self.icon.handle.replace(std::ptr::null_mut());
        if !handle.is_null() {
            // SAFETY: made by `icon_of` and destroyed once.
            unsafe { DestroyIcon(handle) };
        }
    }
}
