//! Long text that can be selected and scrolls, and Markdown read by [`clawd_core::markdown`].

use super::kit::{Back, pixels};
use super::palette::Palette;
use super::window::wide;
use crate::Rect;
use clawd_core::markdown::{Block, Span, parse};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINTL};
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::UI::Controls::{
    EM_POSFROMCHAR, EM_REPLACESEL, EM_SETMARGINS, EM_SETREADONLY, EM_SETSEL, SetWindowTheme,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const SIZE: f64 = 12.0;
const LIST_INDENT: f64 = 16.0;
const NEST_INDENT: f64 = 14.0;
const QUOTE_INDENT: f64 = 10.0;

// From `richedit.h`, which the bindings leave out.
const EM_EXLIMITTEXT: u32 = WM_USER + 53;
const EM_SETBKGNDCOLOR: u32 = WM_USER + 67;
const EM_SETCHARFORMAT: u32 = WM_USER + 68;
const EM_SETPARAFORMAT: u32 = WM_USER + 71;
const SCF_SELECTION: usize = 1;
const CFM_BOLD: u32 = 1;
const CFM_ITALIC: u32 = 2;
const CFM_BACKCOLOR: u32 = 0x0400_0000;
const CFM_FACE: u32 = 0x2000_0000;
const CFM_COLOR: u32 = 0x4000_0000;
const CFM_SIZE: u32 = 0x8000_0000;
const PFM_STARTINDENT: u32 = 1;
const PFM_OFFSET: u32 = 4;
const PFM_TABSTOPS: u32 = 0x10;
const PFM_SPACEBEFORE: u32 = 0x40;
const PFM_SPACEAFTER: u32 = 0x80;

/// `CHARFORMAT2W`.
#[repr(C)]
#[derive(Default)]
struct Letters {
    size: u32,
    mask: u32,
    effects: u32,
    height: i32,
    offset: i32,
    colour: u32,
    charset: u8,
    pitch: u8,
    face: [u16; 32],
    weight: u16,
    spacing: i16,
    back: u32,
    language: u32,
    reserved: u32,
    style: i16,
    kerning: u16,
    underline: u8,
    animation: u8,
    author: u8,
    underline_colour: u8,
}

/// `PARAFORMAT2`.
#[repr(C)]
#[derive(Default)]
struct Lines {
    size: u32,
    mask: u32,
    numbering: u16,
    effects: u16,
    start: i32,
    right: i32,
    offset: i32,
    alignment: u16,
    tab_count: i16,
    tabs: [i32; 32],
    before: i32,
    after: i32,
    spacing: i32,
    style: i16,
    spacing_rule: u8,
    outline: u8,
    shading: [u16; 2],
    numbers: [u16; 3],
    border: [u16; 3],
}

/// One stretch of text that looks the same.
#[derive(Clone, Debug, PartialEq)]
struct Piece {
    text: String,
    size: f64,
    bold: bool,
    italic: bool,
    code: bool,
    quiet: bool,
}

/// A block of text, in points at the usual size.
#[derive(Clone, Debug, PartialEq)]
struct Paragraph {
    pieces: Vec<Piece>,
    /// Where its first line starts, and the others.
    first: f64,
    rest: f64,
    before: f64,
    after: f64,
}

fn paragraphs(text: &str) -> Vec<Paragraph> {
    let blocks = parse(text);
    let mut out = Vec::new();
    for (at, block) in blocks.iter().enumerate() {
        let mut paragraph = Paragraph {
            pieces: Vec::new(),
            first: 0.0,
            rest: 0.0,
            before: 0.0,
            after: 4.0,
        };
        let plain = |span: &Span| Piece {
            text: span.text.clone(),
            size: SIZE,
            bold: span.bold,
            italic: span.italic,
            code: span.code,
            quiet: false,
        };
        let word = |text: String| Piece {
            text,
            size: SIZE,
            bold: false,
            italic: false,
            code: false,
            quiet: false,
        };
        match block {
            Block::Heading { level, spans } => {
                let size = match level {
                    1 => 15.0,
                    2 => 13.5,
                    _ => 12.5,
                };
                paragraph.before = if at > 0 { 6.0 } else { 0.0 };
                paragraph.pieces = (spans.iter())
                    .map(|span| Piece {
                        size,
                        bold: true,
                        ..plain(span)
                    })
                    .collect();
            }
            Block::Paragraph(spans) => paragraph.pieces = spans.iter().map(plain).collect(),
            Block::Item {
                marker,
                depth,
                spans,
            } => {
                paragraph.first = *depth as f64 * NEST_INDENT;
                let wide = if marker.chars().count() > 2 { 8.0 } else { 0.0 };
                paragraph.rest = paragraph.first + LIST_INDENT + wide;
                paragraph.after = 2.0;
                paragraph.pieces = vec![word(format!("{marker}\t"))];
                paragraph.pieces.extend(spans.iter().map(plain));
            }
            Block::Quote(spans) => {
                (paragraph.first, paragraph.rest) = (QUOTE_INDENT, QUOTE_INDENT);
                paragraph.pieces = (spans.iter())
                    .map(|span| Piece {
                        italic: true,
                        quiet: true,
                        ..plain(span)
                    })
                    .collect();
            }
            Block::Code(code) => {
                // Under a list item, with the item's text.
                let indent = match at.checked_sub(1).map(|before| &blocks[before]) {
                    Some(Block::Item { depth, .. }) => *depth as f64 * NEST_INDENT + LIST_INDENT,
                    _ => QUOTE_INDENT,
                };
                (paragraph.first, paragraph.rest) = (indent, indent);
                paragraph.pieces = vec![Piece {
                    code: true,
                    ..word(code.clone())
                }];
            }
            Block::Rule => {
                paragraph.pieces = vec![Piece {
                    quiet: true,
                    ..word("─".repeat(24))
                }];
            }
        }
        out.push(paragraph);
    }
    out
}

/// Selectable text that scrolls once it is taller than its place.
pub(super) struct RichText {
    window: HWND,
    text: String,
    markdown: bool,
    back: Back,
    look: Cell<(f64, f64)>,
}

impl RichText {
    pub fn new(parent: HWND, text: &str, markdown: bool, back: Back) -> Self {
        // SAFETY: a library of the system, which stays loaded and has the class, and texts that
        // live through the call.
        let window = unsafe {
            let library = wide("Msftedit.dll");
            LoadLibraryExW(library.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            let style = (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32;
            CreateWindowExW(
                0,
                wide("RICHEDIT50W").as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_TABSTOP | style,
                0,
                0,
                10,
                10,
                parent,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        let this = Self {
            window,
            text: text.to_owned(),
            markdown,
            back,
            look: Cell::new((0.0, 0.0)),
        };
        this.send(EM_SETREADONLY, 1, 0);
        this.send(EM_EXLIMITTEXT, 0, 4 << 20);
        this.send(EM_SETMARGINS, (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize, 0);
        this
    }

    fn send(&self, message: u32, w: usize, l: isize) -> isize {
        // SAFETY: a message to our own window; pointers in it live through the call.
        unsafe { SendMessageW(self.window, message, w, l) }
    }

    pub fn show(&self, on: bool) {
        // SAFETY: our own window.
        unsafe { ShowWindow(self.window, if on { SW_SHOWNA } else { SW_HIDE }) };
    }

    /// The control counts in twentieths of a point of print, of which an inch of the screen it
    /// was made on has 1440.
    fn twips(&self, pixels: f64) -> i32 {
        use windows_sys::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, LOGPIXELSY, ReleaseDC};
        // SAFETY: our own window's context, given back.
        let dpi = unsafe {
            let context = GetDC(self.window);
            let dpi = GetDeviceCaps(context, LOGPIXELSY as i32);
            ReleaseDC(self.window, context);
            dpi.max(1)
        };
        (pixels * 1440.0 / f64::from(dpi)).round() as i32
    }

    /// In points of its parent, with words `size` times as large as usual.
    pub fn place(&self, area: Rect, scale: f64, size: f64) {
        let [left, top, right, bottom] = pixels(area, scale);
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            let (w, h) = (right - left, bottom - top);
            SetWindowPos(self.window, null_mut(), left, top, w, h, how);
        }
        if self.look.replace((scale, size)) != (scale, size) {
            self.write();
        }
    }

    /// Everything again, in the colours of now.
    pub fn write(&self) {
        let (scale, size) = self.look.get();
        let palette = Palette::now();
        let theme = wide(if palette.dark {
            "DarkMode_Explorer"
        } else {
            "Explorer"
        });
        // SAFETY: our own window, and a text that lives through the call.
        unsafe { SetWindowTheme(self.window, theme.as_ptr(), null()) };
        let back = self.back.colour(palette);
        self.send(WM_SETREDRAW, 0, 0);
        self.send(EM_SETBKGNDCOLOR, 0, back.reference() as isize);
        self.send(WM_SETTEXT, 0, wide("").as_ptr() as isize);
        let blocks = if self.markdown {
            paragraphs(&self.text)
        } else {
            vec![Paragraph {
                pieces: vec![Piece {
                    text: self.text.clone(),
                    size: SIZE,
                    bold: false,
                    italic: false,
                    code: false,
                    quiet: false,
                }],
                first: 0.0,
                rest: 0.0,
                before: 0.0,
                after: 0.0,
            }]
        };
        let twips = |points: f64| self.twips(points * scale * size);
        for (at, block) in blocks.iter().enumerate() {
            let mut format = Lines {
                size: size_of::<Lines>() as u32,
                mask: PFM_STARTINDENT
                    | PFM_OFFSET
                    | PFM_SPACEBEFORE
                    | PFM_SPACEAFTER
                    | PFM_TABSTOPS,
                start: twips(block.first),
                offset: twips(block.rest - block.first),
                tab_count: 1,
                before: twips(block.before),
                after: twips(block.after),
                ..Lines::default()
            };
            format.tabs[0] = twips(block.rest.max(1.0));
            for (n, piece) in block.pieces.iter().enumerate() {
                let small = if piece.code { 0.5 } else { 0.0 };
                let effect = |on: bool, bit| if on { bit } else { 0 };
                let mut look = Letters {
                    size: size_of::<Letters>() as u32,
                    mask: CFM_SIZE | CFM_COLOR | CFM_FACE | CFM_BOLD | CFM_ITALIC | CFM_BACKCOLOR,
                    effects: effect(piece.bold, CFM_BOLD) | effect(piece.italic, CFM_ITALIC),
                    height: twips(piece.size - small),
                    colour: if piece.quiet {
                        palette.muted.reference()
                    } else {
                        palette.text.reference()
                    },
                    back: if piece.code {
                        palette.button_down.reference()
                    } else {
                        back.reference()
                    },
                    ..Letters::default()
                };
                let face = if piece.code { "Consolas" } else { "Segoe UI" };
                for (to, from) in look.face.iter_mut().zip(wide(face)) {
                    *to = from;
                }
                let starts = at > 0 && n == 0;
                // Lines inside a block do not end it.
                let text = piece.text.replace("\r\n", "\n");
                let text = if self.markdown {
                    text.replace('\n', "\u{b}")
                } else {
                    text.replace('\n', "\r")
                };
                self.send(EM_SETSEL, usize::MAX, -1);
                if starts {
                    self.send(EM_REPLACESEL, 0, wide("\r").as_ptr() as isize);
                }
                if n == 0 {
                    self.send(EM_SETPARAFORMAT, 0, (&raw const format) as isize);
                }
                self.send(EM_SETCHARFORMAT, SCF_SELECTION, (&raw const look) as isize);
                self.send(EM_REPLACESEL, 0, wide(&text).as_ptr() as isize);
            }
        }
        self.send(EM_SETSEL, 0, 0);
        self.send(WM_SETREDRAW, 1, 0);
        super::kit::redraw_all(self.window);
    }

    /// The height of all of it, in pixels, at the width it has now.
    pub fn height(&self) -> f64 {
        let length = self.send(WM_GETTEXTLENGTH, 0, 0);
        let place = |letter: isize| {
            let mut at = POINTL { x: 0, y: 0 };
            self.send(EM_POSFROMCHAR, (&raw mut at) as usize, letter);
            at.y
        };
        let (first, last) = (place(0), place(length));
        let (scale, size) = self.look.get();
        f64::from(last - first) + (SIZE * 1.6 * scale * size).ceil()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_formats_are_as_large_as_the_control_expects() {
        assert_eq!((size_of::<Letters>(), size_of::<Lines>()), (116, 188));
    }

    #[test]
    fn blocks_become_paragraphs_with_their_looks() {
        let made = paragraphs("# Plan\n\nFirst **bold** and `code`.\n\n- one\n- two\n\n> said\n");
        assert_eq!(made.len(), 5, "{made:?}");
        assert!(made[0].pieces[0].bold && made[0].pieces[0].size == 15.0);
        assert!(
            made[1]
                .pieces
                .iter()
                .any(|piece| piece.code && piece.text == "code")
        );
        assert!(made[2].pieces[0].text.ends_with('\t'));
        assert_eq!((made[2].first, made[2].rest), (0.0, LIST_INDENT));
        assert!(made[4].pieces[0].italic && made[4].pieces[0].quiet);
    }
}
