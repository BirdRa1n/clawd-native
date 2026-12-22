//! Text in the system's own font, measured and drawn by the system.

use super::canvas::{Area, Canvas, Colour};
use super::window::wide;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CreateCompatibleDC, CreateFontIndirectW, DEFAULT_CHARSET, DRAW_TEXT_FORMAT,
    DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, DrawTextW,
    GetTextExtentPoint32W, GetTextMetricsW, HDC, HFONT, LOGFONTW, SelectObject, SetBkMode,
    SetTextColor, TEXTMETRICW, TRANSPARENT,
};

pub(super) const REGULAR: i32 = 400;
pub(super) const MEDIUM: i32 = 500;
pub(super) const SEMIBOLD: i32 = 600;
pub(super) const BOLD: i32 = 700;
/// For titles: the system has it as a face of its own.
pub(super) const HEAVY: i32 = 900;

/// A font, by what it looks like; `size` is in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Font {
    pub size: f64,
    pub weight: i32,
    pub italic: bool,
    pub face: Face,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Face {
    Words,
    /// Every letter as wide, for code.
    Fixed,
    /// The system's own signs, each at a letter of its own.
    Signs,
}

/// Signs of the system's font.
pub(super) mod sign {
    pub const PIN: &str = "\u{E718}";
    pub const PINNED: &str = "\u{E840}";
    pub const BELL: &str = "\u{EA8F}";
    pub const PENCIL: &str = "\u{E70F}";
    pub const CROSS: &str = "\u{E711}";
    pub const DOWN: &str = "\u{E70D}";
}

impl Font {
    pub fn new(size: f64, weight: i32) -> Self {
        Self {
            size,
            weight,
            italic: false,
            face: Face::Words,
        }
    }

    pub fn signs(size: f64) -> Self {
        Self {
            face: Face::Signs,
            ..Self::new(size, REGULAR)
        }
    }
}

/// Fonts made so far. Few: the sizes of a screen or two at each display's scale.
type Made = HashMap<(i32, i32, bool, Face), HFONT>;

thread_local! {
    static FONTS: RefCell<Made> = RefCell::default();
    static SCRATCH: Cell<HDC> = const { Cell::new(null_mut()) };
    /// Where text is drawn before it is laid over a picture.
    static MASK: RefCell<Option<Canvas>> = const { RefCell::new(None) };
}

/// Lives as long as the program.
pub(super) fn handle(font: Font) -> HFONT {
    let size = font.size.round().max(1.0) as i32;
    let key = (size, font.weight, font.italic, font.face);
    FONTS.with(|fonts| {
        *fonts.borrow_mut().entry(key).or_insert_with(|| {
            // SAFETY: zeros are a valid value for each field left out.
            unsafe {
                let mut wanted: LOGFONTW = std::mem::zeroed();
                // Negative: the size of the letters, not of the line.
                wanted.lfHeight = -size;
                wanted.lfWeight = font.weight;
                wanted.lfItalic = u8::from(font.italic);
                wanted.lfCharSet = DEFAULT_CHARSET;
                wanted.lfQuality = CLEARTYPE_QUALITY;
                let name = match font.face {
                    Face::Words if font.weight == HEAVY => "Segoe UI Black",
                    Face::Words => "Segoe UI",
                    Face::Fixed => "Consolas",
                    Face::Signs => "Segoe MDL2 Assets",
                };
                for (to, from) in wanted.lfFaceName.iter_mut().zip(wide(name)) {
                    *to = from;
                }
                CreateFontIndirectW(&wanted)
            }
        })
    })
}

fn scratch() -> HDC {
    SCRATCH.with(|scratch| {
        if scratch.get().is_null() {
            // SAFETY: a context for measuring, which lives as long as the program.
            scratch.set(unsafe { CreateCompatibleDC(null_mut()) });
        }
        scratch.get()
    })
}

/// The height of a line.
pub(super) fn line_height(font: Font) -> f64 {
    // SAFETY: the context and the font live on, and the structure is a place for the result.
    unsafe {
        let context = scratch();
        SelectObject(context, handle(font));
        let mut metrics: TEXTMETRICW = std::mem::zeroed();
        GetTextMetricsW(context, &mut metrics);
        f64::from(metrics.tmHeight)
    }
}

/// The width of one line.
pub(super) fn width(words: &str, font: Font) -> f64 {
    let words = wide(words);
    // SAFETY: as in `line_height`; the length leaves out the zero at the end.
    unsafe {
        let context = scratch();
        SelectObject(context, handle(font));
        let mut size = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(context, words.as_ptr(), words.len() as i32 - 1, &mut size);
        f64::from(size.cx)
    }
}

/// The height of words on as many lines as they need at this width, up to `lines`.
pub(super) fn height(words: &str, font: Font, width: f64, lines: Option<u32>) -> f64 {
    let text = wide(words);
    let mut area = RECT {
        left: 0,
        top: 0,
        right: (width.floor() as i32).max(1),
        bottom: 0,
    };
    // SAFETY: as in `line_height`; the text ends in a zero.
    unsafe {
        let context = scratch();
        SelectObject(context, handle(font));
        let how = DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
        DrawTextW(
            context,
            text.as_ptr(),
            text.len() as i32 - 1,
            &mut area,
            how,
        );
    }
    let one = line_height(font);
    let whole = f64::from(area.bottom).max(one);
    lines.map_or(whole, |lines| whole.min(one * f64::from(lines)))
}

pub(super) use windows_sys::Win32::Graphics::Gdi::{
    DT_CENTER, DT_EDITCONTROL, DT_RIGHT, DT_VCENTER,
};

/// One line that ends in `…` when it does not fit, in the middle of the height.
pub(super) const ONE_LINE: DRAW_TEXT_FORMAT =
    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX;
/// As many lines as fit; the last one ends in `…` when there is more.
pub(super) const WRAPPED: DRAW_TEXT_FORMAT =
    DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX;

fn rect([x, y, w, h]: Area) -> RECT {
    RECT {
        left: x.round() as i32,
        top: y.round() as i32,
        right: (x + w).round() as i32,
        bottom: (y + h).round() as i32,
    }
}

/// On an opaque background, with the system's own smoothing.
pub(super) fn draw(
    canvas: &mut Canvas,
    words: &str,
    font: Font,
    area: Area,
    how: u32,
    ink: Colour,
) {
    let text = wide(words);
    let mut area = rect(area);
    let context = canvas.context();
    // SAFETY: the context, the font and the text live through the calls.
    unsafe {
        SelectObject(context, handle(font));
        SetBkMode(context, TRANSPARENT as i32);
        SetTextColor(context, ink.reference());
        DrawTextW(
            context,
            text.as_ptr(),
            text.len() as i32 - 1,
            &mut area,
            how,
        );
    }
}

/// Over a picture with transparency: the system draws white on black, and how white each pixel
/// is says how much of the colour goes there.
pub(super) fn over(
    canvas: &mut Canvas,
    words: &str,
    font: Font,
    area: Area,
    how: u32,
    ink: Colour,
) {
    let place = rect(area);
    let [width, height] = canvas.size();
    let (left, top) = (place.left.max(0), place.top.max(0));
    let (right, bottom) = (place.right.min(width), place.bottom.min(height));
    if left >= right || top >= bottom {
        return;
    }
    let size = [place.right - place.left, place.bottom - place.top];
    MASK.with(|mask| {
        let mut mask = mask.borrow_mut();
        let fits =
            (mask.as_ref()).is_some_and(|it| it.size()[0] >= size[0] && it.size()[1] >= size[1]);
        if !fits {
            *mask = Canvas::new(size);
        }
        let Some(mask) = mask.as_mut() else { return };
        mask.clear();
        let inside = [0.0, 0.0, f64::from(size[0]), f64::from(size[1])];
        draw(mask, words, font, inside, how, Colour::WHITE);
        let across = mask.size()[0] as usize;
        let from = mask.bytes();
        let to = canvas.bytes_mut();
        let ink_bytes = [ink.2, ink.1, ink.0, 255];
        for y in top..bottom {
            for x in left..right {
                let at = ((y - place.top) as usize * across + (x - place.left) as usize) * 4;
                // Three colours side by side make one smooth edge.
                let cover =
                    (u32::from(from[at]) + 2 * u32::from(from[at + 1]) + u32::from(from[at + 2]))
                        / 4;
                if cover == 0 {
                    continue;
                }
                let share = f64::from(cover) / 255.0 * ink.3;
                let at = (y as usize * width as usize + x as usize) * 4;
                for (byte, colour) in to[at..at + 4].iter_mut().zip(ink_bytes) {
                    let mixed = f64::from(colour) * share + f64::from(*byte) * (1.0 - share);
                    *byte = mixed.round() as u8;
                }
            }
        }
    });
}

/// As much of the words as the room takes, ending in `…`.
pub(super) fn fitting(words: &str, font: Font, room: f64) -> String {
    if width(words, font) <= room {
        return words.into();
    }
    let mut kept: Vec<char> = words.chars().take(64).collect();
    loop {
        kept.pop();
        let short: String = kept.iter().chain(&['…']).collect();
        if kept.is_empty() || width(&short, font) <= room {
            return short;
        }
    }
}
