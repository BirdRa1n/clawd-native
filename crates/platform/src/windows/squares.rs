//! Squares that say how much by how strong they are, for the heatmaps and the tides.

use super::canvas::{Canvas, Colour};
use super::kit::{Back, Control, Kind, pixels};
use super::palette::Palette;
use super::text::{self, DT_CENTER, Font, ONE_LINE, REGULAR};
use super::tooltip::Hints;
use crate::{Rect, Squares};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows_sys::Win32::Foundation::HWND;

const SPACE: f64 = 2.0;
const BARS: f64 = 72.0;

struct Drawing {
    squares: Squares,
    /// The size of the words.
    size: f64,
    /// Where each square and each name is, in points of the control.
    places: RefCell<Vec<Rect>>,
    names: RefCell<Vec<Rect>>,
}

pub(super) struct SquaresView {
    pub control: Control,
    drawing: Rc<Drawing>,
    hints: Hints,
    fitted: Cell<f64>,
}

/// The height of a square, given its width.
fn height_of(squares: &Squares, width: f64, size: f64) -> f64 {
    if squares.bars {
        BARS
    } else if squares.columns.len() == 7 {
        26.0 * size
    } else {
        width.clamp(10.0, 18.0)
    }
}

impl SquaresView {
    pub fn new(parent: HWND, back: Back, squares: &Squares, name: &str, size: f64) -> Self {
        let drawing = Rc::new(Drawing {
            squares: squares.clone(),
            size,
            places: RefCell::default(),
            names: RefCell::default(),
        });
        let own = drawing.clone();
        let control = Control::new(parent, Kind::Drawing, back, "")
            .drawn_by(move |canvas, from, _, scale| own.draw(canvas, from, scale));
        // Screen readers read the squares with something in them.
        let busy = squares.cells.iter().filter(|cell| cell.level > 0.0);
        let busy: Vec<String> = busy.map(|cell| cell.hint.replace('\n', ", ")).collect();
        control.set_name(&format!("{name}. {}", busy.join(". ")));
        Self {
            hints: Hints::new(control.window()),
            control,
            drawing,
            fitted: Cell::new(-1.0),
        }
    }

    /// Takes the whole width; returns the height.
    pub fn fit(&self, width: f64, scale: f64) -> f64 {
        let drawing = &self.drawing;
        let squares = &drawing.squares;
        let font = Font::new(10.0 * drawing.size * scale, REGULAR);
        let wide = |name: &String| (text::width(name, font) + 2.0) / scale;
        let line = text::line_height(font) / scale;
        let count = squares.columns.len().max(1);
        let left = squares.rows.iter().map(wide).fold(0.0, f64::max);
        let left = if left > 0.0 { left + 6.0 } else { 0.0 };
        let each = (width - left) / count as f64;
        let tall = height_of(squares, each - SPACE, drawing.size) + SPACE;
        let head = 16.0 * drawing.size;
        // The names of the bars go under them.
        let top = if squares.bars { 0.0 } else { head };
        let mut names = Vec::new();
        for (at, name) in squares.columns.iter().enumerate() {
            let own = wide(name);
            let x = left + each * (at as f64 + 0.5) - own / 2.0;
            names.push(Rect {
                x: x.clamp(0.0, (width - own).max(0.0)),
                y: if squares.bars { tall } else { 0.0 },
                w: own,
                h: line,
            });
        }
        for (at, name) in squares.rows.iter().enumerate() {
            names.push(Rect {
                x: 0.0,
                y: top + tall * (at as f64 + 0.5) - line / 2.0 - SPACE / 2.0,
                w: wide(name),
                h: line,
            });
        }
        let places: Vec<Rect> = (0..squares.cells.len())
            .map(|at| Rect {
                x: left + each * (at % count) as f64,
                y: top + tall * (at / count) as f64,
                w: each - SPACE,
                h: tall - SPACE,
            })
            .collect();
        if self.fitted.replace(width * scale) != width * scale {
            self.hints.clear_places();
            for (place, cell) in places.iter().zip(&squares.cells) {
                self.hints.add_place(pixels(*place, scale), &cell.hint);
            }
        }
        drawing.names.replace(names);
        drawing.places.replace(places);
        let lines = squares.cells.len().div_ceil(count) as f64;
        (top + tall * lines + if squares.bars { head } else { 0.0 }).ceil()
    }
}

impl Drawing {
    fn draw(&self, canvas: &mut Canvas, from: [f64; 2], scale: f64) {
        let palette = Palette::now();
        let place = |area: &Rect| {
            [
                area.x * scale - from[0],
                area.y * scale - from[1],
                area.w * scale,
                area.h * scale,
            ]
        };
        let how = ONE_LINE | DT_CENTER;
        let small = Font::new(10.0 * self.size * scale, REGULAR);
        let names = self.squares.columns.iter().chain(&self.squares.rows);
        for (name, area) in names.zip(&*self.names.borrow()) {
            canvas.text(name, small, place(area), how, palette.muted);
        }
        let font = Font::new(11.0 * self.size * scale, REGULAR);
        let [_, bottom] = canvas.size().map(f64::from);
        let radius = 2.5 * scale;
        for (cell, area) in self.squares.cells.iter().zip(&*self.places.borrow()) {
            let [x, y, w, h] = place(area);
            if !cell.shown || y > bottom || y + h < 0.0 {
                continue;
            }
            let empty = palette.text.alpha(if cell.faint { 0.03 } else { 0.08 });
            canvas.fill_round([x, y, w, h], radius, empty);
            let strong = palette.accent.alpha(0.15 + 0.85 * cell.level);
            if cell.level > 0.0 && self.squares.bars {
                let height = (h * cell.level).max(3.0 * scale);
                canvas.fill_round([x, y + h - height, w, height], radius, palette.accent);
            } else if cell.level > 0.0 {
                canvas.fill_round([x, y, w, h], radius, strong);
            }
            if cell.now {
                canvas.stroke_round([x, y, w, h], radius, palette.accent, 1.5 * scale);
            }
            if !cell.text.is_empty() {
                let ink: Colour = if cell.level > 0.6 {
                    palette.on_accent
                } else if cell.faint {
                    palette.faint
                } else {
                    palette.text
                };
                canvas.text(&cell.text, font, [x, y, w, h], how, ink);
            }
        }
    }
}
