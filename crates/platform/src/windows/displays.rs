//! Displays, in points: a pixel divided by the display's own scale.

use super::main_loop::{Listener, MainThreadMarker, Told, listen};
use crate::Rect;
use crate::display_layout::{Pixels, Placed, lay_out, nearest};
use windows_sys::Win32::Foundation::{LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, MONITORINFOF_PRIMARY, SetCursorPos,
};
use windows_sys::core::BOOL;

fn edges(rect: RECT) -> [i32; 4] {
    [rect.left, rect.top, rect.right, rect.bottom]
}

/// Each display with its work area in pixels, the primary one first.
fn all() -> Vec<(Placed, [i32; 4])> {
    unsafe extern "system" fn each(
        monitor: HMONITOR,
        _context: HDC,
        _rect: *mut RECT,
        found: LPARAM,
    ) -> BOOL {
        // SAFETY: `found` is the list below, alive through the enumeration on this thread, and
        // the structure has its size.
        unsafe {
            let found = &mut *(found as *mut Vec<(bool, Pixels, [i32; 4])>);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return 1;
            }
            let (mut dpi, mut down) = (96, 96);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut down) != 0 {
                dpi = 96;
            }
            let pixels = Pixels {
                edges: edges(info.rcMonitor),
                scale: f64::from(dpi) / 96.0,
            };
            let primary = info.dwFlags & MONITORINFOF_PRIMARY != 0;
            found.push((primary, pixels, edges(info.rcWork)));
        }
        1
    }
    let mut found: Vec<(bool, Pixels, [i32; 4])> = Vec::new();
    // SAFETY: the callback only uses the list, which lives through the call.
    unsafe {
        let list = (&raw mut found) as LPARAM;
        EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(each), list);
    }
    found.sort_by_key(|(primary, ..)| !primary);
    let pixels: Vec<Pixels> = found.iter().map(|(_, pixels, _)| *pixels).collect();
    let works = found.into_iter().map(|(.., work)| work);
    lay_out(&pixels).into_iter().zip(works).collect()
}

/// A place in pixels: left, top, width and height; and how many pixels a point has there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Place {
    pub pixels: [i32; 4],
    pub scale: f64,
}

/// Where this is in pixels, with the scale of the display that holds its middle.
pub(super) fn place(frame: Rect) -> Place {
    let displays: Vec<Placed> = all().into_iter().map(|(display, _)| display).collect();
    let middle = [frame.x + frame.w / 2.0, frame.y + frame.h / 2.0];
    let Some(display) = nearest(&displays, middle) else {
        // No display at all, as with the lid closed.
        let [x, y, w, h] = [frame.x, frame.y, frame.w, frame.h].map(|n| n.round() as i32);
        return Place {
            pixels: [x, y, w, h],
            scale: 1.0,
        };
    };
    let scale = display.pixels.scale;
    let [x, y] = display.to_pixels([frame.x, frame.y]);
    let [w, h] = [frame.w, frame.h].map(|n| (n * scale).round() as i32);
    Place {
        pixels: [x, y, w, h],
        scale,
    }
}

fn display_at(displays: &[Placed], [x, y]: [i32; 2]) -> Option<&Placed> {
    let away = |display: &&Placed| {
        let [l, t, r, b] = display.pixels.edges;
        let dx = (l - x).max(x - (r - 1)).max(0);
        let dy = (t - y).max(y - (b - 1)).max(0);
        i64::from(dx).pow(2) + i64::from(dy).pow(2)
    };
    displays.iter().min_by_key(away)
}

/// A pixel of the screen in points.
pub(super) fn point(at: [i32; 2]) -> [f64; 2] {
    let displays: Vec<Placed> = all().into_iter().map(|(display, _)| display).collect();
    display_at(&displays, at).map_or(at.map(f64::from), |display| display.point(at))
}

/// A window's rectangle in points, by the display that holds its middle.
pub(super) fn points(rect: RECT) -> Rect {
    let displays: Vec<Placed> = all().into_iter().map(|(display, _)| display).collect();
    let middle = [(rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2];
    match display_at(&displays, middle) {
        Some(display) => display.points(edges(rect)),
        None => Rect::default(),
    }
}

/// Displays without the taskbar, primary first.
pub fn work_areas(mtm: MainThreadMarker) -> Vec<Rect> {
    screens(mtm).into_iter().map(|(_, work)| work).collect()
}

/// Each display and its work area, primary first.
pub fn screens(_mtm: MainThreadMarker) -> Vec<(Rect, Rect)> {
    super::prepare_process();
    (all().iter())
        .map(|(display, work)| (display.frame(), display.points(*work)))
        .collect()
}

pub(super) fn cursor_pixels() -> [i32; 2] {
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: a place for the result. It fails while another desktop is shown.
    unsafe { GetCursorPos(&mut at) };
    [at.x, at.y]
}

pub fn cursor_position(_mtm: MainThreadMarker) -> [f64; 2] {
    point(cursor_pixels())
}

/// Puts the cursor there, as if the mouse had moved it.
pub fn move_cursor([x, y]: [f64; 2]) {
    let [x, y, ..] = place(Rect {
        x,
        y,
        ..Rect::default()
    })
    .pixels;
    // SAFETY: a plain call. It fails while another desktop is shown.
    unsafe { SetCursorPos(x, y) };
}

/// Reports displays being added, removed or rearranged until dropped.
pub struct DisplayMonitor {
    _listener: Listener,
}

impl DisplayMonitor {
    pub fn new(mtm: MainThreadMarker, on_change: impl Fn() + 'static) -> Self {
        let hear = move |told: &Told| {
            if *told == Told::Displays {
                on_change();
            }
        };
        Self {
            _listener: listen(mtm, hear),
        }
    }
}
