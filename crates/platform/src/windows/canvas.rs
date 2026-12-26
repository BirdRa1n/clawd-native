//! A bitmap the system can show and `tiny-skia` can draw on, and the shapes the screens use.

use super::text::{self, Font};
use std::ptr::null_mut;
use tiny_skia::{
    FillRule, LineCap, Paint, Path, PathBuilder, PixmapMut, Stroke, StrokeDash, Transform,
};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EndPaint, GdiFlush, HBITMAP, HDC, HGDIOBJ, PAINTSTRUCT,
    SRCCOPY, SelectObject,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;

/// Red, green, blue and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Colour(pub u8, pub u8, pub u8, pub f64);

impl Colour {
    pub const WHITE: Self = Self(255, 255, 255, 1.0);
    pub const BLACK: Self = Self(0, 0, 0, 1.0);

    pub fn alpha(self, alpha: f64) -> Self {
        Self(self.0, self.1, self.2, alpha)
    }

    /// What it looks like over an opaque colour.
    pub fn over(self, below: Self) -> Self {
        let mix = |top: u8, under: u8| {
            (f64::from(top) * self.3 + f64::from(under) * (1.0 - self.3)).round() as u8
        };
        Self(
            mix(self.0, below.0),
            mix(self.1, below.1),
            mix(self.2, below.2),
            1.0,
        )
    }

    /// As the system's own drawing takes it, without opacity.
    pub fn reference(self) -> u32 {
        u32::from(self.0) | u32::from(self.1) << 8 | u32::from(self.2) << 16
    }
}

/// Left, top, width and height, in pixels.
pub(super) type Area = [f64; 4];

/// Colours are multiplied by alpha, blue first.
pub(super) struct Canvas {
    context: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u8,
    size: [i32; 2],
}

impl Canvas {
    /// Transparent. `None` when the system has no memory for it.
    pub fn new([w, h]: [i32; 2]) -> Option<Self> {
        let size = [w.max(1), h.max(1)];
        // SAFETY: the structure has its size, and each handle is checked before it is used.
        unsafe {
            let context = CreateCompatibleDC(null_mut());
            if context.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size[0],
                // Negative: the first row is the top one.
                biHeight: -size[1],
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(context, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(context);
                return None;
            }
            let before = SelectObject(context, bitmap);
            Some(Self {
                context,
                bitmap,
                before,
                bits: bits.cast(),
                size,
            })
        }
    }

    pub fn context(&self) -> HDC {
        self.context
    }

    pub fn size(&self) -> [i32; 2] {
        self.size
    }

    fn length(&self) -> usize {
        self.size[0] as usize * self.size[1] as usize * 4
    }

    pub fn bytes(&self) -> &[u8] {
        // SAFETY: the bitmap has this many bytes and lives as long as `self`; the system finished
        // drawing on it.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.bits, self.length())
        }
    }

    pub fn bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: as in `bytes`, and nothing else holds them.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.length())
        }
    }

    /// Blue, green, red and alpha in one number each, blue lowest.
    pub fn pixels_mut(&mut self) -> &mut [u32] {
        let length = self.length() / 4;
        // SAFETY: as in `bytes_mut`; rows of 32-bit bitmaps start at multiples of four.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits.cast(), length)
        }
    }

    pub fn clear(&mut self) {
        self.bytes_mut().fill(0);
    }

    pub fn fill_all(&mut self, colour: Colour) {
        let Colour(r, g, b, _) = colour;
        let one = u32::from_le_bytes([b, g, r, 255]);
        self.pixels_mut().fill(one);
    }

    /// What `draw` draws from this row to that one, and nothing of the rest.
    pub fn within(&mut self, [top, bottom]: [f64; 2], draw: impl FnOnce(&mut Self)) {
        let [wide, tall] = self.size.map(|n| n as usize);
        let [top, bottom] = [top, bottom].map(|row| row.round().clamp(0.0, tall as f64) as usize);
        let before = self.pixels_mut().to_vec();
        draw(self);
        let after = self.pixels_mut();
        let (above, below) = (top * wide, bottom.max(top) * wide);
        after[..above].copy_from_slice(&before[..above]);
        after[below..].copy_from_slice(&before[below..]);
    }

    pub fn fill(&mut self, path: &Path, colour: Colour) {
        let [w, h] = self.size.map(|n| n as u32);
        let paint = paint(colour);
        if let Some(mut pixmap) = PixmapMut::from_bytes(self.bytes_mut(), w, h) {
            pixmap.fill_path(path, &paint, FillRule::EvenOdd, Transform::identity(), None);
        }
    }

    pub fn stroke(&mut self, path: &Path, colour: Colour, stroke: &Stroke) {
        let [w, h] = self.size.map(|n| n as u32);
        let paint = paint(colour);
        if let Some(mut pixmap) = PixmapMut::from_bytes(self.bytes_mut(), w, h) {
            pixmap.stroke_path(path, &paint, stroke, Transform::identity(), None);
        }
    }

    pub fn fill_round(&mut self, area: Area, radius: f64, colour: Colour) {
        if let Some(path) = round(area, radius) {
            self.fill(&path, colour);
        }
    }

    /// A line of this width along the inside of the edge.
    pub fn stroke_round(&mut self, [x, y, w, h]: Area, radius: f64, colour: Colour, width: f64) {
        let half = width / 2.0;
        let inner = [x + half, y + half, w - width, h - width];
        if let Some(path) = round(inner, (radius - half).max(0.0)) {
            self.stroke(&path, colour, &line(width));
        }
    }

    /// Text over whatever is there, with smooth edges and its own opacity.
    pub fn text(&mut self, words: &str, font: Font, area: Area, how: u32, colour: Colour) {
        text::over(self, words, font, area, how, colour);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: made in `new`, and given back once, the bitmap out of its context first.
        unsafe {
            SelectObject(self.context, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.context);
        }
    }
}

fn paint(Colour(r, g, b, alpha): Colour) -> Paint<'static> {
    let mut paint = Paint::default();
    // Blue and red change places, as in the bitmap.
    let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    paint.set_color_rgba8(b, g, r, alpha);
    paint.anti_alias = true;
    paint
}

pub(super) fn line(width: f64) -> Stroke {
    Stroke {
        width: width as f32,
        ..Stroke::default()
    }
}

pub(super) fn round_line(width: f64) -> Stroke {
    Stroke {
        line_cap: LineCap::Round,
        ..line(width)
    }
}

pub(super) fn dashed(width: f64, on: f64, off: f64) -> Stroke {
    Stroke {
        dash: StrokeDash::new(vec![on as f32, off as f32], 0.0),
        ..line(width)
    }
}

/// How far the handles of a curve go to look like a quarter of a circle.
const QUARTER: f64 = 0.552_284_75;

pub(super) fn round([x, y, w, h]: Area, radius: f64) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = radius.clamp(0.0, w.min(h) / 2.0);
    let k = r * (1.0 - QUARTER);
    let mut path = Drawn::default();
    path.go(x + r, y);
    path.to(x + w - r, y);
    path.curve([x + w - k, y], [x + w, y + k], [x + w, y + r]);
    path.to(x + w, y + h - r);
    path.curve([x + w, y + h - k], [x + w - k, y + h], [x + w - r, y + h]);
    path.to(x + r, y + h);
    path.curve([x + k, y + h], [x, y + h - k], [x, y + h - r]);
    path.to(x, y + r);
    path.curve([x, y + k], [x + k, y], [x + r, y]);
    path.close();
    path.finish()
}

pub(super) fn circle([x, y]: [f64; 2], radius: f64) -> Option<Path> {
    round([x - radius, y - radius, radius * 2.0, radius * 2.0], radius)
}

/// Part of a circle, clockwise from the top; `share` goes from 0 to 1.
pub(super) fn arc([x, y]: [f64; 2], radius: f64, share: f64) -> Option<Path> {
    let whole = std::f64::consts::TAU * share.clamp(0.0, 1.0);
    let pieces = (share * 4.0).ceil().max(1.0) as u32;
    let each = whole / f64::from(pieces);
    let reach = 4.0 / 3.0 * (each / 4.0).tan() * radius;
    let mut path = Drawn::default();
    path.go(x, y - radius);
    for piece in 0..pieces {
        let from = f64::from(piece) * each;
        let to = from + each;
        let on = |angle: f64| [x + radius * angle.sin(), y - radius * angle.cos()];
        let ahead = |angle: f64| [reach * angle.cos(), reach * angle.sin()];
        let ([ax, ay], [bx, by]) = (on(from), on(to));
        let ([sx, sy], [ex, ey]) = (ahead(from), ahead(to));
        path.curve([ax + sx, ay + sy], [bx - ex, by - ey], [bx, by]);
    }
    if share >= 1.0 {
        path.close();
    }
    path.finish()
}

/// A path given in the numbers the rest of the program uses.
#[derive(Default)]
pub(super) struct Drawn(PathBuilder);

impl Drawn {
    pub fn go(&mut self, x: f64, y: f64) {
        self.0.move_to(x as f32, y as f32);
    }

    pub fn to(&mut self, x: f64, y: f64) {
        self.0.line_to(x as f32, y as f32);
    }

    pub fn curve(&mut self, a: [f64; 2], b: [f64; 2], end: [f64; 2]) {
        let [a, b, end] = [a, b, end].map(|point| point.map(|n| n as f32));
        self.0.cubic_to(a[0], a[1], b[0], b[1], end[0], end[1]);
    }

    pub fn close(&mut self) {
        self.0.close();
    }

    pub fn finish(self) -> Option<Path> {
        self.0.finish()
    }
}

/// Paints the part of a window that needs it, at once, on `WM_PAINT`. `draw` gets where that part
/// starts in the window, and the window's size.
pub(super) fn paint_window(hwnd: HWND, draw: impl FnOnce(&mut Canvas, [f64; 2], [f64; 2])) {
    // SAFETY: our own window; the paint begun is ended, and both contexts are alive.
    unsafe {
        let mut paint: PAINTSTRUCT = std::mem::zeroed();
        let to = BeginPaint(hwnd, &mut paint);
        let part = paint.rcPaint;
        let size = [part.right - part.left, part.bottom - part.top];
        if size[0] > 0
            && size[1] > 0
            && let Some(mut canvas) = Canvas::new(size)
        {
            let mut whole = RECT::default();
            GetClientRect(hwnd, &mut whole);
            draw(
                &mut canvas,
                [part.left, part.top].map(f64::from),
                [whole.right, whole.bottom].map(f64::from),
            );
            GdiFlush();
            let from = canvas.context();
            BitBlt(
                to, part.left, part.top, size[0], size[1], from, 0, 0, SRCCOPY,
            );
        }
        EndPaint(hwnd, &paint);
    }
}
