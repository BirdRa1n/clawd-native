//! What the owner chose for the whole system, the clipboard and the mouse.

use super::main_loop::{Listener, MainThreadMarker, Timer, Told, hub_window, listen};
use super::window::{Window, wide};
use super::{cursor_position, displays, registry};
use crate::Rect;
use std::cell::{Cell, OnceCell};
use std::ptr::null_mut;
use std::rc::{Rc, Weak};
use std::time::Duration;
use windows_sys::Win32::Foundation::{GlobalFree, HWND, POINT, RECT};
use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows_sys::Win32::Graphics::Gdi::{
    GetDC, GetDeviceCaps, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    MonitorFromWindow, ReleaseDC, VREFRESH,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::Input::{
    RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices,
};
use windows_sys::Win32::UI::Shell::{
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible, IsZoomed, WM_INPUT, WS_CAPTION,
};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether apps show dark windows now.
pub fn system_is_dark() -> bool {
    // To look at both without changing the owner's system.
    #[cfg(debug_assertions)]
    if let Some(look) = std::env::var_os("CLAWD_LOOK") {
        return look == "dark";
    }
    registry::read_number(PERSONALIZE, "AppsUseLightTheme") == Some(0)
}

/// Whether the taskbar is dark, which has a setting of its own.
pub(super) fn taskbar_is_dark() -> bool {
    registry::read_number(PERSONALIZE, "SystemUsesLightTheme").unwrap_or(0) == 0
}

/// Calls back on the main thread when the system switches between light and dark.
pub struct AppearanceMonitor {
    _listener: Listener,
}

impl AppearanceMonitor {
    pub fn new(on_change: impl Fn() + 'static) -> Self {
        let mtm = MainThreadMarker::new().expect("made on the main thread");
        let was = Cell::new(system_is_dark());
        Self {
            _listener: listen(mtm, move |told| {
                if *told == Told::Settings && was.replace(system_is_dark()) != was.get() {
                    on_change();
                }
            }),
        }
    }
}

/// The first language the user prefers is Portuguese.
pub fn prefers_portuguese() -> bool {
    let (mut count, mut size) = (0, 0);
    // SAFETY: first asks for the size, then for as much as the buffer has.
    let languages = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, null_mut(), &mut size);
        let mut languages = vec![0_u16; size as usize];
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            languages.as_mut_ptr(),
            &mut size,
        );
        languages
    };
    String::from_utf16_lossy(&languages).starts_with("pt")
}

/// Whether the text is on the clipboard now.
pub fn copy_text(text: &str) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let text = wide(text);
    // SAFETY: the memory has the size of the text, and is the clipboard's once it took it.
    unsafe {
        // Another program may hold it for a moment.
        let open = (0..5).any(|_| {
            OpenClipboard(hub_window(mtm)) != 0 || {
                std::thread::sleep(Duration::from_millis(10));
                false
            }
        });
        if !open {
            return false;
        }
        EmptyClipboard();
        let memory = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text.as_slice()));
        let place = GlobalLock(memory).cast::<u16>();
        let mut done = false;
        if !place.is_null() {
            place.copy_from_nonoverlapping(text.as_ptr(), text.len());
            GlobalUnlock(memory);
            done = !SetClipboardData(u32::from(CF_UNICODETEXT), memory).is_null();
        }
        if !done && !memory.is_null() {
            GlobalFree(memory);
        }
        CloseClipboard();
        done
    }
}

/// Text fields copy and paste by themselves on Windows.
pub fn edit_menu(_mtm: MainThreadMarker, _portuguese: bool) {}

fn is_down(key: u16) -> bool {
    // SAFETY: a plain question.
    unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
}

/// Whether Ctrl, which stands for Command on Windows, is down now.
pub fn command_is_held() -> bool {
    is_down(VK_CONTROL)
}

/// Whether a button of the mouse is down now.
pub fn mouse_is_pressed() -> bool {
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
        .into_iter()
        .any(is_down)
}

/// While the mouse moves it is looked at this often.
const LOOK_EVERY: Duration = Duration::from_millis(30);

struct Watch {
    window: OnceCell<Window>,
    timer: OnceCell<Timer>,
    last: Cell<[f64; 2]>,
    on_move: Box<dyn Fn([f64; 2], bool)>,
}

impl Watch {
    /// Asks the system to say when the mouse moves, in any program, or to stop.
    fn ask(&self, on: bool) {
        let Some(window) = self.window.get() else {
            return;
        };
        let device = RAWINPUTDEVICE {
            // A mouse.
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
            hwndTarget: if on { window.hwnd() } else { null_mut() },
        };
        // SAFETY: one device, with its size.
        unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) };
    }

    fn look(&self, mtm: MainThreadMarker) {
        let cursor = cursor_position(mtm);
        if self.last.replace(cursor) == cursor {
            // It stands still: sleep until the system says otherwise.
            return self.ask(true);
        }
        if let Some(timer) = self.timer.get() {
            timer.set(Some(LOOK_EVERY));
        }
        (self.on_move)(cursor, mouse_is_pressed());
    }
}

/// Reports cursor moves anywhere on screen until dropped. No moves, no work.
///
/// A mouse can move a thousand times a second. The first move wakes the program; then a timer
/// looks at the cursor until it stands still.
pub struct CursorMonitor(Rc<Watch>);

impl CursorMonitor {
    /// `on_move` receives top-left screen coordinates on the main thread, and whether a button
    /// was down.
    pub fn new(mtm: MainThreadMarker, on_move: impl Fn([f64; 2], bool) + 'static) -> Self {
        let watch = Rc::new(Watch {
            window: OnceCell::new(),
            timer: OnceCell::new(),
            last: Cell::new(cursor_position(mtm)),
            on_move: Box::new(on_move),
        });
        let own: Weak<Watch> = Rc::downgrade(&watch);
        let window = Window::hidden("ClawdNativeMouse", move |_, message, _, _| {
            if message == WM_INPUT
                && let Some(watch) = own.upgrade()
            {
                watch.ask(false);
                watch.look(mtm);
            }
            None
        });
        let own: Weak<Watch> = Rc::downgrade(&watch);
        let timer = Timer::new(mtm, move || {
            if let Some(watch) = own.upgrade() {
                watch.look(mtm);
            }
        });
        let _ = watch.window.set(window);
        let _ = watch.timer.set(timer);
        watch.ask(true);
        Self(watch)
    }
}

impl Drop for CursorMonitor {
    fn drop(&mut self) {
        self.0.ask(false);
    }
}

pub(super) fn class_of(window: HWND) -> String {
    let mut name = [0_u16; 128];
    // SAFETY: the buffer has the size given.
    let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..length.max(0) as usize])
}

/// A fullscreen app, game or presentation is in front, on the display with this place.
pub fn fullscreen_on(place: Rect) -> bool {
    let mut state = 0;
    // SAFETY: a place for the result.
    let known = unsafe { SHQueryUserNotificationState(&mut state) } == 0;
    let says_so =
        known && (state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE);
    let [x, y, w, h] = displays::place(place).pixels;
    let middle = POINT {
        x: x + w / 2,
        y: y + h / 2,
    };
    // SAFETY: questions about a window, which only fail when it is gone, and structures with
    // their size.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() || IsWindowVisible(window) == 0 {
            return says_so;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if monitor != MonitorFromPoint(middle, MONITOR_DEFAULTTONEAREST) {
            return false;
        }
        if says_so {
            return true;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(window, &mut owner);
        if owner == GetCurrentProcessId() {
            return false;
        }
        // The desktop itself fills the screen, too.
        if [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "XamlExplorerHostIslandWindow",
        ]
        .contains(&class_of(window).as_str())
        {
            return false;
        }
        // Maximised, with the taskbar hidden.
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        if IsZoomed(window) != 0 && style & WS_CAPTION == WS_CAPTION {
            return false;
        }
        let mut frame = RECT::default();
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetWindowRect(window, &mut frame) == 0 || GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let whole = info.rcMonitor;
        frame.left <= whole.left
            && frame.top <= whole.top
            && frame.right >= whole.right
            && frame.bottom >= whole.bottom
    }
}

/// Reports another window coming to the front, or an app entering or leaving fullscreen, until
/// dropped.
pub struct SpaceMonitor {
    _listener: Listener,
}

impl SpaceMonitor {
    pub fn new(mtm: MainThreadMarker, on_change: impl Fn() + 'static) -> Self {
        let hear = move |told: &Told| {
            if *told == Told::Front {
                on_change();
            }
        };
        Self {
            _listener: listen(mtm, hear),
        }
    }
}

/// In bytes; 0 when it cannot be read.
pub(crate) fn total_memory() -> u64 {
    // SAFETY: a plain structure of numbers, whose first one says its size.
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a place for the result, of the size it says.
    let read = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    if read { status.ullTotalPhys } else { 0 }
}

/// How often the main display is drawn, in hertz.
pub fn refresh_rate(_mtm: MainThreadMarker) -> u32 {
    // SAFETY: the display's own context, given back after one number is read from it.
    let rate = unsafe {
        let context = GetDC(null_mut());
        let rate = GetDeviceCaps(context, VREFRESH as i32);
        ReleaseDC(null_mut(), context);
        rate
    };
    // 0 and 1 stand for the hardware's own.
    u32::try_from(rate)
        .ok()
        .filter(|rate| *rate > 1)
        .unwrap_or(60)
}
