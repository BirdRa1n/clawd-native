//! Clicks, keys and pictures of our own windows.

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn scale(window: isize) -> f64 {
    // SAFETY: a question about our own window.
    f64::from(unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(window as HWND) }) / 96.0
}

/// A mouse message to whatever is at this point, in points of the window.
pub fn mouse(window: isize, message: u32, [x, y]: [f64; 2]) {
    let scale = scale(window);
    let at = POINT {
        x: (x * scale).round() as i32,
        y: (y * scale).round() as i32,
    };
    // SAFETY: messages to our own windows.
    unsafe {
        let mut to = window as HWND;
        let mut inside = at;
        loop {
            let child = ChildWindowFromPointEx(to, inside, CWP_SKIPINVISIBLE);
            if child.is_null() || child == to {
                break;
            }
            MapWindowPoints(to, child, &mut inside, 1);
            to = child;
        }
        let place = (inside.y << 16) | (inside.x & 0xffff);
        SendMessageW(to, message, 1, place as LPARAM);
    }
}

pub fn click(window: isize, at: [f64; 2]) {
    mouse(window, WM_LBUTTONDOWN, at);
    mouse(window, WM_LBUTTONUP, at);
}

pub fn drag(window: isize, from: [f64; 2], to: [f64; 2]) {
    mouse(window, WM_LBUTTONDOWN, from);
    mouse(window, WM_MOUSEMOVE, to);
    mouse(window, WM_LBUTTONUP, to);
}

pub fn key(window: isize, code: u16) {
    // SAFETY: a message to our own window.
    unsafe { SendMessageW(window as HWND, WM_KEYDOWN, usize::from(code), 0) };
}

/// A picture: its width, its height and each pixel.
pub type Picture = (i32, i32, Vec<[u8; 4]>);

/// What a window shows now.
pub fn pixels(window: isize) -> Picture {
    let hwnd = window as HWND;
    // SAFETY: our own window; what is made here is given back here.
    let (width, height, bytes) = unsafe {
        let mut area = RECT::default();
        GetWindowRect(hwnd, &mut area);
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let screen = GetDC(std::ptr::null_mut());
        let memory = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..std::mem::zeroed()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            memory,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        let before = SelectObject(memory, bitmap);
        // 2: with what the compositor has.
        assert_ne!(PrintWindow(hwnd, memory, 2), 0);
        GdiFlush();
        let length = (width * height * 4) as usize;
        let bytes = std::slice::from_raw_parts(bits.cast::<u8>(), length).to_vec();
        SelectObject(memory, before);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(std::ptr::null_mut(), screen);
        (width, height, bytes)
    };
    let pixels = (bytes.as_chunks::<4>().0.iter())
        .map(|[b, g, r, a]| [*r, *g, *b, *a])
        .collect();
    (width, height, pixels)
}

/// Fails when a window shows nothing. What it shows is kept as a file in the folder that `CLAWD_PHOTOS` names, if any.
pub fn photo(window: isize, name: &str) {
    keep(&pixels(window), name);
}

/// The same for a picture taken before.
pub fn keep((width, height, pixels): &Picture, name: &str) {
    assert!(
        pixels.iter().any(|one| *one != pixels[0]),
        "{name} is empty"
    );
    if let Some(folder) = std::env::var_os("CLAWD_PHOTOS") {
        let file = std::path::Path::new(&folder).join(format!("{name}.png"));
        let file = std::fs::File::create(file).unwrap();
        let mut png = png::Encoder::new(file, *width as u32, *height as u32);
        png.set_color(png::ColorType::Rgb);
        png.set_depth(png::BitDepth::Eight);
        let solid: Vec<u8> = pixels
            .iter()
            .flat_map(|[r, g, b, _]| [*r, *g, *b])
            .collect();
        png.write_header()
            .unwrap()
            .write_image_data(&solid)
            .unwrap();
    }
}

/// What the system would call this place of a window, given in points from its corner.
pub fn place_at(window: isize, [x, y]: [f64; 2]) -> isize {
    let scale = scale(window);
    // SAFETY: questions about our own window.
    unsafe {
        let mut area = RECT::default();
        GetWindowRect(window as HWND, &mut area);
        let x = area.left + (x * scale) as i32;
        let y = area.top + (y * scale) as i32;
        let at = (y << 16) | (x & 0xffff);
        SendMessageW(window as HWND, WM_NCHITTEST, 0, at as LPARAM)
    }
}

pub fn in_front() -> isize {
    // SAFETY: a plain question.
    unsafe { GetForegroundWindow() as isize }
}

/// On screen for a moment, without taking the keyboard.
pub fn show(mtm: platform::windows::MainThreadMarker, window: isize) {
    // SAFETY: our own window.
    unsafe { ShowWindow(window as HWND, SW_SHOWNA) };
    platform::windows::run_for(mtm, std::time::Duration::from_millis(150));
}
