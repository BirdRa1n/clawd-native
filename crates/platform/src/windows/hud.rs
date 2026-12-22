//! The list of sessions beside the pet, and the mark for one that needs a look.

use super::canvas::{Canvas, Colour, circle, line};
use super::main_loop::MainThreadMarker;
use super::motion::Rising;
use super::palette::Palette;
use super::scale::{scaled, text_scale};
use super::system::system_is_dark;
use super::text::{self, BOLD, DT_CENTER, Font, MEDIUM, ONE_LINE, REGULAR, SEMIBOLD, sign};
use super::tooltip::Hints;
use super::window::{Panel, point_of};
use crate::{HudClick, Rect};
use clawd_core::hud::{Attention, Badge, Label, ROW_HEIGHT, Row, Tone};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
};

const RADIUS: f64 = 12.0;
const LEFT: f64 = 10.0;
/// Room for the pin.
const RIGHT: f64 = 28.0;
const GAP: f64 = 6.0;
const LABEL_GAP: f64 = 5.0;
const LABEL_PADDING: [f64; 2] = [5.0, 2.0];
const DOT: f64 = 8.0;
const ICON: f64 = 11.0;
const LEAST_TIME: f64 = 20.0;
const PIN: f64 = 16.0;
/// The most of a row the labels take, unless they need more to be whole.
const LABELS_SHARE: f64 = 0.58;

/// The letters and what is behind them.
fn tone_colours(tone: Tone, dark: bool) -> [Colour; 2] {
    let (behind, light, on_dark) = match tone {
        Tone::Thinking => ((99, 102, 241), (99, 102, 241), (129, 140, 248)),
        Tone::Working => ((22, 163, 74), (22, 163, 74), (74, 222, 128)),
        Tone::Juggling | Tone::Waiting | Tone::Warm => {
            ((245, 158, 11), (180, 83, 9), (251, 191, 36))
        }
        Tone::Worktree | Tone::Done => ((59, 130, 246), (37, 99, 235), (96, 165, 250)),
        Tone::Interrupted | Tone::Hot => ((239, 68, 68), (220, 38, 38), (248, 113, 113)),
        Tone::Sweeping | Tone::Idle | Tone::Neutral => {
            ((107, 114, 128), (82, 82, 91), (161, 161, 170))
        }
    };
    let (r, g, b) = if dark { on_dark } else { light };
    let (br, bg, bb) = behind;
    let alpha = if dark { 0.2 } else { 0.13 };
    [Colour(r, g, b, 1.0), Colour(br, bg, bb, alpha)]
}

/// What is on the HUD: nothing is drawn again while it stays the same.
#[derive(Clone, PartialEq)]
struct Content {
    rows: Vec<Row>,
    width: f64,
    pinned: bool,
    pin_tooltip: String,
    dark: bool,
    scale: f64,
}

struct Shared {
    on_click: Box<dyn Fn(HudClick)>,
    panel: OnceCell<Panel>,
    hints: OnceCell<Hints>,
    content: RefCell<Option<Content>>,
    /// The row under the pointer.
    over: Cell<Option<usize>>,
    down: Cell<bool>,
    rising: OnceCell<Rc<Rising>>,
    /// How much of it shows, and how far below its place it is.
    risen: Cell<(f64, f64)>,
}

/// Draws in points; the canvas is in pixels.
struct Pen<'a> {
    canvas: &'a mut Canvas,
    dense: f64,
    /// Where each hint goes.
    hints: Vec<([f64; 4], String)>,
}

impl Pen<'_> {
    fn area(&self, area: [f64; 4]) -> [f64; 4] {
        area.map(|n| n * self.dense)
    }

    fn patch(&mut self, area: [f64; 4], radius: f64, colour: Colour) {
        let area = self.area(area);
        self.canvas.fill_round(area, radius * self.dense, colour);
    }

    fn font(&self, size: f64, weight: i32) -> Font {
        Font::new(scaled(size) * self.dense, weight)
    }

    fn width(&self, words: &str, font: Font) -> f64 {
        ((text::width(words, font) + 1.0) / self.dense).ceil()
    }

    fn text(&mut self, words: &str, font: Font, area: [f64; 4], how: u32, ink: Colour) {
        let area = self.area(area);
        self.canvas.text(words, font, area, ONE_LINE | how, ink);
    }

    fn icon(&mut self, sign: &str, colour: Colour, x: f64, y: f64) {
        let side = scaled(ICON);
        let font = Font::signs(side * self.dense);
        self.text(
            sign,
            font,
            [x - 2.0, y, side + 4.0, side],
            DT_CENTER,
            colour,
        );
    }

    fn hint(&mut self, area: [f64; 4], words: &str) {
        self.hints.push((area, words.to_owned()));
    }

    fn row(&mut self, row: &Row, top: f64, width: f64, palette: Palette) {
        let dark = palette.dark;
        let tall = scaled(ROW_HEIGHT);
        let mut left = scaled(LEFT);
        if let Some(badge) = row.dot {
            let side = scaled(DOT);
            let dot = [left, top + (tall - side) / 2.0, side, side];
            self.patch(dot, side / 2.0, palette.dot(badge));
            left += side + scaled(GAP);
        }
        if let Some(percent) = row.plan {
            // A thin line under the row, over a fainter one of its whole length.
            let whole = width - left - scaled(RIGHT);
            let y = top + tall - 2.0;
            let colour = palette.dot(Badge::Running);
            self.patch([left, y, whole, 2.0], 1.0, colour.alpha(0.2));
            let done = whole * f64::from(percent.min(100)) / 100.0;
            self.patch([left, y, done, 2.0], 1.0, colour);
        }

        // From the right: the time gives way first, the labels never.
        let labels: Vec<_> = [(&row.state, MEDIUM), (&row.context, SEMIBOLD)]
            .into_iter()
            .filter_map(|(label, weight)| Some((label.as_ref()?, weight)))
            .map(|(label, weight): (&Label, _)| {
                let font = self.font(10.0, weight);
                (label, font, self.width(&label.text, font))
            })
            .collect();
        let small = self.font(12.0, REGULAR);
        let time = (row.elapsed.as_deref()).map(|time| (time, self.width(time, small)));
        let mut fixed = if row.bell {
            scaled(ICON) + scaled(LABEL_GAP)
        } else {
            0.0
        };
        for (_, _, w) in &labels {
            fixed += w + 2.0 * scaled(LABEL_PADDING[0]) + scaled(LABEL_GAP);
        }
        let end = width - scaled(RIGHT);
        let whole = time.map_or(0.0, |(_, w)| w);
        let mut for_time = whole.min((width * LABELS_SHARE - fixed).max(0.0));
        // Too little of it to read.
        if for_time < whole && for_time < scaled(LEAST_TIME) {
            for_time = 0.0;
        }
        let mut x = if time.is_some() {
            end - fixed - for_time
        } else {
            end - (fixed - scaled(LABEL_GAP)).max(0.0)
        };
        let room = (x - scaled(GAP) - left).max(0.0);

        if row.bell {
            let y = top + (tall - scaled(ICON)) / 2.0;
            self.icon(sign::BELL, palette.dot(Badge::Done), x, y);
            x += scaled(ICON) + scaled(LABEL_GAP);
        }
        for (label, font, w) in labels {
            let [across, down] = LABEL_PADDING.map(scaled);
            let height = text::line_height(font) / self.dense + 2.0 * down - 2.0;
            let chip = [x, top + (tall - height) / 2.0, w + 2.0 * across, height];
            let [letters, behind] = tone_colours(label.tone, dark);
            self.patch(chip, 3.0, behind);
            self.text(&label.text, font, chip, DT_CENTER, letters);
            self.hint(chip, &label.tooltip);
            x += w + 2.0 * across + scaled(LABEL_GAP);
        }
        if let Some((time, _)) = time
            && for_time > 0.0
        {
            let muted = palette.muted;
            self.text(time, small, [x, top, for_time, tall], 0, muted);
        }

        let (weight, colour) = match row.session {
            Some(_) => (SEMIBOLD, palette.text),
            None => (MEDIUM, palette.muted),
        };
        let title = [left, top, room, tall];
        let font = self.font(12.0, weight);
        self.text(&row.title, font, title, 0, colour);
        self.hint(title, &row.tooltip);
    }
}

impl Shared {
    fn at(&self, [x, y]: [i32; 2]) -> Option<HudClick> {
        let panel = self.panel.get()?;
        let scale = panel.scale();
        let (x, y) = (f64::from(x) / scale, f64::from(y) / scale);
        let width = panel.frame().w;
        if x < 0.0 || x >= width || y < 0.0 {
            return None;
        }
        if x >= width - scaled(RIGHT) && y < scaled(ROW_HEIGHT) {
            return Some(HudClick::Pin);
        }
        let rows = self.content.borrow().as_ref().map_or(0, |it| it.rows.len());
        let row = (y / scaled(ROW_HEIGHT)) as usize;
        (row < rows).then_some(HudClick::Row(row))
    }

    fn set_over(&self, row: Option<usize>) {
        if self.over.replace(row) != row {
            self.draw(false);
        }
    }

    /// `hints` also puts the hints where they belong now.
    fn draw(&self, hints: bool) {
        let (Some(panel), Some(content)) = (self.panel.get(), &*self.content.borrow()) else {
            return;
        };
        let Some(mut canvas) = Canvas::new(panel.pixels()) else {
            return;
        };
        let palette = Palette::now();
        let (width, height) = (content.width, panel.frame().h);
        let mut pen = Pen {
            canvas: &mut canvas,
            dense: panel.scale(),
            hints: Vec::new(),
        };
        let whole = [0.0, 0.0, width, height];
        let behind = palette.card.alpha(0.97);
        pen.patch(whole, scaled(RADIUS), behind);
        if let Some(row) = self.over.get() {
            let top = 1.0 + row as f64 * scaled(ROW_HEIGHT);
            let area = [1.0, top, width - 2.0, scaled(ROW_HEIGHT)];
            let shade = palette.text.alpha(0.08);
            pen.patch(area, scaled(RADIUS) - 1.0, shade);
        }
        for (index, row) in content.rows.iter().enumerate() {
            pen.row(row, 1.0 + index as f64 * scaled(ROW_HEIGHT), width, palette);
        }
        let colour = if content.pinned {
            palette.accent
        } else {
            palette.muted
        };
        let sign = if content.pinned {
            sign::PINNED
        } else {
            sign::PIN
        };
        let inset = (scaled(PIN) - scaled(ICON)) / 2.0;
        let x = width - 5.0 - scaled(PIN);
        let y = 1.0 + (scaled(ROW_HEIGHT) - scaled(PIN)) / 2.0;
        pen.icon(sign, colour, x + inset, y + inset);
        pen.hint([x, y, scaled(PIN), scaled(PIN)], &content.pin_tooltip);
        let edge = palette.muted.alpha(0.35);
        let dense = pen.dense;
        let places = std::mem::take(&mut pen.hints);
        let area = whole.map(|n| n * dense);
        canvas.stroke_round(area, scaled(RADIUS) * dense, edge, dense.max(1.0));
        let (shows, down) = self.risen.get();
        panel.present_as(&canvas, shows, down);
        if let Some(own) = self.hints.get().filter(|_| hints) {
            own.clear_places();
            for ([x, y, w, h], words) in places {
                let corners = [x, y, x + w, y + h].map(|n| (n * dense).round() as i32);
                own.add_place(corners, &words);
            }
        }
    }
}

/// Says when the pointer leaves the window.
fn track(window: windows_sys::Win32::Foundation::HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: a structure with its size, about our own window.
    unsafe { TrackMouseEvent(&mut track) };
}

pub struct Hud {
    shared: Rc<Shared>,
}

impl Hud {
    /// Made hidden and empty.
    pub fn new(mtm: MainThreadMarker, on_click: impl Fn(HudClick) + 'static) -> Self {
        let shared = Rc::new(Shared {
            on_click: Box::new(on_click),
            panel: OnceCell::new(),
            hints: OnceCell::new(),
            content: RefCell::default(),
            over: Cell::new(None),
            down: Cell::new(false),
            rising: OnceCell::new(),
            risen: Cell::new((1.0, 0.0)),
        });
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let _ = shared.rising.set(Rising::new(move |shows, down| {
            if let Some(shared) = own.upgrade() {
                shared.risen.set((shows, down));
                shared.draw(false);
            }
        }));
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let panel = Panel::new(mtm, Rect::default(), false, move |window, message, _, l| {
            let shared = own.upgrade()?;
            match message {
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    shared.down.set(true);
                    // SAFETY: our own window.
                    unsafe { SetCapture(window) };
                }
                WM_LBUTTONUP => {
                    // SAFETY: a plain call.
                    unsafe { ReleaseCapture() };
                    if shared.down.replace(false)
                        && let Some(click) = shared.at(point_of(l))
                    {
                        (shared.on_click)(click);
                    }
                }
                WM_MOUSEMOVE => {
                    track(window);
                    shared.set_over(match shared.at(point_of(l)) {
                        Some(HudClick::Row(row)) => Some(row),
                        _ => None,
                    });
                }
                WM_MOUSELEAVE => shared.set_over(None),
                _ => return None,
            }
            Some(0)
        });
        let _ = shared.hints.set(Hints::new(panel.hwnd()));
        let _ = shared.panel.set(panel);
        Self { shared }
    }

    fn panel(&self) -> &Panel {
        self.shared.panel.get().expect("set when made")
    }

    /// These rows, at this place in top-left coordinates, without taking the keyboard.
    pub fn show(&self, rows: &[Row], frame: Rect, pinned: bool, pin_tooltip: &str) {
        let content = Content {
            rows: rows.to_vec(),
            width: frame.w,
            pinned,
            pin_tooltip: pin_tooltip.into(),
            dark: system_is_dark(),
            scale: text_scale(),
        };
        let changed = self.shared.content.borrow().as_ref() != Some(&content);
        if changed {
            self.shared.content.replace(Some(content));
        }
        if self.panel().set_frame(frame) || changed {
            self.shared.draw(true);
        }
        if !self.panel().is_visible() {
            self.rising().start();
        }
        self.panel().show();
    }

    fn rising(&self) -> &Rising {
        self.shared.rising.get().expect("set when made")
    }

    /// To another place, as it is.
    pub fn move_to(&self, frame: Rect) {
        if self.panel().set_frame(frame) {
            self.shared.draw(true);
        }
    }

    pub fn hide(&self) {
        self.shared.set_over(None);
        self.rising().end();
        self.panel().hide();
    }

    pub fn set_on_top(&self, on_top: bool) {
        self.panel().set_on_top(on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.panel().is_visible()
    }

    pub fn is_key(&self) -> bool {
        // SAFETY: a plain question.
        unsafe { GetForegroundWindow() == self.panel().hwnd() }
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.panel().hwnd() as isize
    }
}

/// `!` for a session that waits for the owner, `✓` for one that ended unseen.
pub struct AttentionBadge {
    panel: Panel,
    hints: Hints,
    shown: RefCell<Option<(Attention, bool, String)>>,
}

/// A panel whose whole area is one button.
pub(super) fn button_panel(mtm: MainThreadMarker, on_click: impl Fn() + 'static) -> Panel {
    let down = Cell::new(false);
    Panel::new(mtm, Rect::default(), false, move |window, message, _, _| {
        match message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                down.set(true);
                // SAFETY: our own window.
                unsafe { SetCapture(window) };
            }
            WM_LBUTTONUP => {
                // SAFETY: a plain call.
                unsafe { ReleaseCapture() };
                if down.replace(false) {
                    on_click();
                }
            }
            _ => return None,
        }
        Some(0)
    })
}

impl AttentionBadge {
    /// Made hidden.
    pub fn new(mtm: MainThreadMarker, on_click: impl Fn() + 'static) -> Self {
        let panel = button_panel(mtm, on_click);
        Self {
            hints: Hints::new(panel.hwnd()),
            panel,
            shown: RefCell::default(),
        }
    }

    pub fn show(&self, kind: Attention, frame: Rect, tooltip: &str) {
        let palette = Palette::now();
        let new = Some((kind, palette.dark, tooltip.to_owned()));
        let changed = self.shown.replace(new.clone()) != new;
        if self.panel.set_frame(frame) || changed {
            self.draw(kind, palette);
            self.hints.clear_places();
            let [w, h] = self.panel.pixels();
            self.hints.add_place([0, 0, w, h], tooltip);
        }
        self.panel.show();
    }

    fn draw(&self, kind: Attention, palette: Palette) {
        let Some(mut canvas) = Canvas::new(self.panel.pixels()) else {
            return;
        };
        let scale = self.panel.scale();
        let [w, h] = canvas.size().map(f64::from);
        let middle = [w / 2.0, h / 2.0];
        let (light, dark) = match kind {
            Attention::Waiting => (Colour(180, 83, 9, 1.0), Colour(251, 191, 36, 1.0)),
            Attention::Done => (Colour(29, 78, 216, 1.0), Colour(147, 197, 253, 1.0)),
        };
        if let Some(path) = circle(middle, w.min(h) / 2.0 - 0.5 * scale) {
            canvas.fill(&path, palette.pick(light, dark));
            canvas.stroke(&path, Colour(0, 0, 0, 0.35), &line(scale));
        }
        let mark = match kind {
            Attention::Waiting => "!",
            Attention::Done => "✓",
        };
        let letters = palette.pick(Colour::WHITE, Colour(24, 24, 27, 1.0));
        let font = Font::new(13.0 * scale, BOLD);
        let how = ONE_LINE | DT_CENTER;
        canvas.text(mark, font, [0.0, 0.0, w, h], how, letters);
        self.panel.present(&canvas);
    }

    pub fn hide(&self) {
        self.panel.hide();
    }

    pub fn set_on_top(&self, on_top: bool) {
        self.panel.set_on_top(on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.panel.is_visible()
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.panel.hwnd() as isize
    }
}
