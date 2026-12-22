//! The pictures a drawing is made of, and how they are laid over a canvas.

use crate::{ColorMatrix, garden};
use resvg::{tiny_skia, usvg};
use std::io;
use std::path::Path;

/// Lines of a drawing: where x and y go, as `[a, b, c, d, e, f]` with `x' = a·x + c·y + e` and
/// `y' = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Affine(pub [f64; 6]);

impl Affine {
    pub const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn translate(x: f64, y: f64) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn scale(x: f64, y: f64) -> Self {
        Self([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    /// Clockwise, where y grows downwards.
    pub fn rotate(degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Self([cos, sin, -sin, cos, 0.0, 0.0])
    }

    /// This, and then `next`.
    pub fn then(self, next: Self) -> Self {
        let ([a, b, c, d, e, f], [na, nb, nc, nd, ne, nf]) = (self.0, next.0);
        Self([
            a * na + b * nc,
            a * nb + b * nd,
            c * na + d * nc,
            c * nb + d * nd,
            e * na + f * nc + ne,
            e * nb + f * nd + nf,
        ])
    }

    /// This, with `pivot` as its fixed point.
    pub fn about(self, [x, y]: [f64; 2]) -> Self {
        Self::translate(-x, -y)
            .then(self)
            .then(Self::translate(x, y))
    }

    pub fn point(self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [a, b, c, d, e, f] = self.0;
        [a * x + c * y + e, b * x + d * y + f]
    }

    fn inverse(self) -> Option<Self> {
        let [a, b, c, d, e, f] = self.0;
        let area = a * d - b * c;
        if !area.is_finite() || area.abs() < 1e-9 {
            return None;
        }
        Some(Self([
            d / area,
            -b / area,
            -c / area,
            a / area,
            (c * f - d * e) / area,
            (b * e - a * f) / area,
        ]))
    }
}

/// Pixels with colours multiplied by alpha, blue lowest, as the canvas has them.
pub(super) struct Picture {
    size: [usize; 2],
    pixels: Vec<u32>,
}

impl Picture {
    /// Reads a PNG, coloured by `tint`, no larger than it is needed: `most` is its width and
    /// height in pixels at the largest it is shown.
    pub fn read(path: &Path, tint: &[ColorMatrix], most: [f64; 2]) -> io::Result<Self> {
        let bad = |error: png::DecodingError| io::Error::new(io::ErrorKind::InvalidData, error);
        let mut decoder = png::Decoder::new(io::Cursor::new(std::fs::read(path)?));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(bad)?;
        let room = (reader.output_buffer_size())
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
        let mut bytes = vec![0; room];
        let frame = reader.next_frame(&mut bytes).map_err(bad)?;
        bytes.truncate(frame.buffer_size());
        let size = [frame.width as usize, frame.height as usize];
        let mut rgba = match frame.color_type {
            png::ColorType::Rgba => bytes,
            png::ColorType::Rgb => (bytes.as_chunks::<3>().0.iter())
                .flat_map(|[r, g, b]| [*r, *g, *b, 255])
                .collect(),
            png::ColorType::GrayscaleAlpha => (bytes.as_chunks::<2>().0.iter())
                .flat_map(|[grey, alpha]| [*grey, *grey, *grey, *alpha])
                .collect(),
            _ => bytes
                .iter()
                .flat_map(|grey| [*grey, *grey, *grey, 255])
                .collect(),
        };
        crate::tint_rgba(&mut rgba, false, tint);
        let pixels = (rgba.as_chunks::<4>().0.iter())
            .map(|[r, g, b, alpha]| {
                let times = |c: u8| ((u32::from(c) * u32::from(*alpha) + 127) / 255) as u8;
                u32::from_le_bytes([times(*b), times(*g), times(*r), *alpha])
            })
            .collect();
        let whole = Self { size, pixels };
        let wanted = [0, 1].map(|axis| (most[axis].ceil().max(1.0) as usize).min(size[axis]));
        Ok(if wanted == size {
            whole
        } else {
            whole.shrunk(wanted)
        })
    }

    /// Draws a part of the landscape with this many pixels per point.
    pub fn of(drawing: &garden::Picture, scale: f64) -> Option<Self> {
        Self::from_svg(&drawing.svg, drawing.size, scale)
    }

    pub fn from_svg(svg: &str, points: [f64; 2], scale: f64) -> Option<Self> {
        let options = usvg::Options::default();
        let tree = usvg::Tree::from_data(svg.as_bytes(), &options, &usvg::Resolvers::default());
        let tree = tree.ok()?;
        let [w, h] = points.map(|side| (side * scale).ceil().max(1.0) as u32);
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        let own = tree.size();
        let place = tiny_skia::Transform::from_scale(
            (points[0] * scale) as f32 / own.width(),
            (points[1] * scale) as f32 / own.height(),
        );
        resvg::render(&tree, place, &mut pixmap.as_mut());
        let pixels = (pixmap.pixels().iter())
            .map(|it| u32::from_le_bytes([it.blue(), it.green(), it.red(), it.alpha()]))
            .collect();
        Some(Self {
            size: [w as usize, h as usize],
            pixels,
        })
    }

    /// Each pixel is the average of those it takes the place of.
    fn shrunk(&self, size: [usize; 2]) -> Self {
        let across = shares(self.size[0], size[0]);
        let down = shares(self.size[1], size[1]);
        // First each row, then each column.
        let mut rows = vec![[0.0_f32; 4]; size[0] * self.size[1]];
        for (row, line) in self.pixels.chunks_exact(self.size[0]).enumerate() {
            for (column, parts) in across.iter().enumerate() {
                let sum = &mut rows[row * size[0] + column];
                for (at, share) in parts {
                    for (total, byte) in sum.iter_mut().zip(line[*at].to_le_bytes()) {
                        *total += f32::from(byte) * share;
                    }
                }
            }
        }
        let mut pixels = Vec::with_capacity(size[0] * size[1]);
        for parts in &down {
            for column in 0..size[0] {
                let mut sum = [0.0_f32; 4];
                for (at, share) in parts {
                    let from = rows[at * size[0] + column];
                    for (total, part) in sum.iter_mut().zip(from) {
                        *total += part * share;
                    }
                }
                pixels.push(u32::from_le_bytes(sum.map(|n| n.round().min(255.0) as u8)));
            }
        }
        Self { size, pixels }
    }

    pub fn size(&self) -> [f64; 2] {
        self.size.map(|n| n as f64)
    }

    /// Its first pixel, as red, green, blue and alpha, for tests.
    pub fn first(&self) -> [u8; 4] {
        let [b, g, r, alpha] = self.pixels.first().map_or([0; 4], |it| it.to_le_bytes());
        [r, g, b, alpha]
    }

    /// Transparent outside, so that the edges are smooth when it is turned.
    fn at(&self, x: i32, y: i32) -> u32 {
        let [w, h] = self.size;
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
            return 0;
        }
        self.pixels[y as usize * w + x as usize]
    }
}

/// For each of `to` pixels, which of the `from` ones it covers, and how much of each.
fn shares(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    let step = from as f64 / to as f64;
    let each = |at: usize| {
        let (start, end) = (at as f64 * step, (at + 1) as f64 * step);
        let last = (end.ceil() as usize).min(from);
        (start as usize..last)
            .map(|one| {
                let inside = (one as f64 + 1.0).min(end) - (one as f64).max(start);
                (one, (inside / step) as f32)
            })
            .collect()
    };
    (0..to).map(each).collect()
}

/// Both pairs of a pixel's bytes at once.
const PAIRS: u32 = 0x00FF_00FF;

/// `a` with `share` of `b`, of 256.
fn mix(a: u32, b: u32, share: u32) -> u32 {
    let keep = 256 - share;
    let low = ((a & PAIRS) * keep + (b & PAIRS) * share) >> 8 & PAIRS;
    let high = ((a >> 8 & PAIRS) * keep + (b >> 8 & PAIRS) * share) & !PAIRS;
    low | high
}

/// Every byte of `a` times `share`, of 256.
fn times(a: u32, share: u32) -> u32 {
    let low = (((a & PAIRS) * share) >> 8) & PAIRS;
    let high = (((a >> 8) & PAIRS) * share) & !PAIRS;
    low | high
}

fn lay(below: &mut u32, over: u32) {
    let alpha = over >> 24;
    if alpha == 255 {
        *below = over;
    } else if over != 0 {
        // 256 for nothing over it, so that it stays whole.
        let left = 256 - alpha - (alpha >> 7);
        *below = over + times(*below, left);
    }
}

/// Where to draw: pixels, how many in a row, and the part that may change, as left, top, right
/// and bottom.
pub(super) struct Target<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub clip: [i32; 4],
}

/// Lays the picture over the target on whole pixels, much faster than [`draw`].
pub(super) fn stamp(target: &mut Target, picture: &Picture, [x, y]: [i32; 2]) {
    let [left, top, right, bottom] = target.clip;
    let [wide, tall] = picture.size.map(|side| side as i32);
    let (first, last) = (x.max(left), (x + wide).min(right));
    if first >= last {
        return;
    }
    for row in y.max(top)..(y + tall).min(bottom) {
        let from = (row - y) as usize * wide as usize;
        let own = &picture.pixels[from + (first - x) as usize..from + (last - x) as usize];
        let start = row as usize * target.width;
        let below = &mut target.pixels[start + first as usize..start + last as usize];
        for (below, colour) in below.iter_mut().zip(own) {
            if *colour != 0 {
                lay(below, *colour);
            }
        }
    }
}

/// Lays the picture over the target. `place` takes the picture's pixels to the target's.
pub(super) fn draw(target: &mut Target, picture: &Picture, place: Affine, opacity: f64) {
    let share = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    let Some(back) = place.inverse() else { return };
    if share == 0 {
        return;
    }
    let [w, h] = picture.size();
    let corners = [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]].map(|corner| place.point(corner));
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for corner in corners {
        for axis in 0..2 {
            low[axis] = low[axis].min(corner[axis]);
            high[axis] = high[axis].max(corner[axis]);
        }
    }
    let [left, top, right, bottom] = target.clip;
    // Half a pixel around it, for the smooth edge.
    let first = [
        (low[0] - 1.0).floor().max(f64::from(left)) as i32,
        (low[1] - 1.0).floor().max(f64::from(top)) as i32,
    ];
    let last = [
        (high[0] + 1.0).ceil().min(f64::from(right)) as i32,
        (high[1] + 1.0).ceil().min(f64::from(bottom)) as i32,
    ];
    const ONE: f64 = 65536.0;
    let [a, b, c, d, e, f] = back.0;
    let (step_x, step_y) = ((a * ONE).round() as i64, (b * ONE).round() as i64);
    let [wide, tall] = picture.size;
    for y in first[1]..last[1] {
        // From the middle of a pixel to the middle of a pixel.
        let (px, py) = (f64::from(first[0]) + 0.5, f64::from(y) + 0.5);
        let start = [a * px + c * py + e - 0.5, b * px + d * py + f - 0.5];
        let mut from = first[0];
        let mut until = last[0];
        // Only the part of the row that meets the picture.
        for (at, step, size) in [(start[0], a, w), (start[1], b, h)] {
            if step.abs() < 1e-9 {
                if at <= -1.0 || at >= size {
                    until = from;
                }
                continue;
            }
            let ends = [(-1.0 - at) / step, (size - at) / step];
            let near = ends[0].min(ends[1]).floor().clamp(-1e6, 1e6) as i32;
            let far = ends[0].max(ends[1]).ceil().clamp(-1e6, 1e6) as i32;
            from = from.max(first[0] + near);
            until = until.min(first[0] + far + 1);
        }
        if from >= until {
            continue;
        }
        let skipped = i64::from(from - first[0]);
        let mut u = (start[0] * ONE).round() as i64 + skipped * step_x;
        let mut v = (start[1] * ONE).round() as i64 + skipped * step_y;
        let row = y as usize * target.width;
        for below in &mut target.pixels[row + from as usize..row + until as usize] {
            let (x, y) = ((u >> 16) as i32, (v >> 16) as i32);
            let (right, down) = ((u >> 8) as u32 & 255, (v >> 8) as u32 & 255);
            u += step_x;
            v += step_y;
            let inside = x >= 0 && y >= 0 && (x as usize) + 1 < wide && (y as usize) + 1 < tall;
            let four = if inside {
                let at = y as usize * wide + x as usize;
                let (up, under) = (&picture.pixels[at..at + 2], &picture.pixels[at + wide..]);
                [up[0], up[1], under[0], under[1]]
            } else {
                [
                    picture.at(x, y),
                    picture.at(x + 1, y),
                    picture.at(x, y + 1),
                    picture.at(x + 1, y + 1),
                ]
            };
            if four == [0; 4] {
                continue;
            }
            let colour = if four[0] == four[1] && four[0] == four[2] && four[0] == four[3] {
                four[0]
            } else {
                mix(
                    mix(four[0], four[1], right),
                    mix(four[2], four[3], right),
                    down,
                )
            };
            lay(
                below,
                if share == 256 {
                    colour
                } else {
                    times(colour, share)
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(size: [usize; 2], pixel: u32) -> Picture {
        Picture {
            size,
            pixels: vec![pixel; size[0] * size[1]],
        }
    }

    fn drawn(picture: &Picture, place: Affine, opacity: f64) -> Vec<u32> {
        let mut pixels = vec![0; 100];
        let mut target = Target {
            pixels: &mut pixels,
            width: 10,
            clip: [0, 0, 10, 10],
        };
        draw(&mut target, picture, place, opacity);
        pixels
    }

    const RED: u32 = 0xFFFF_0000;

    #[test]
    fn a_picture_lands_on_its_own_pixels() {
        let out = drawn(&plain([4, 2], RED), Affine::translate(3.0, 5.0), 1.0);
        for (at, pixel) in out.iter().enumerate() {
            let (x, y) = (at % 10, at / 10);
            let inside = (3..7).contains(&x) && (5..7).contains(&y);
            assert_eq!(*pixel, if inside { RED } else { 0 }, "{x}, {y}");
        }
    }

    #[test]
    fn half_a_pixel_and_half_the_opacity_are_half_a_colour() {
        let out = drawn(&plain([4, 2], RED), Affine::translate(2.5, 5.0), 1.0);
        assert_eq!(out[52] >> 24, 127);
        assert_eq!(out[53], RED);
        assert_eq!(out[56] >> 24, 127);
        let out = drawn(&plain([4, 2], RED), Affine::translate(3.0, 5.0), 0.5);
        assert_eq!(out[53], 0x7F7F_0000);
    }

    #[test]
    fn turned_and_mirrored_it_stays_inside_its_corners() {
        // A quarter turn about the middle takes a wide one to a tall one.
        let place = Affine::translate(3.0, 4.0).then(Affine::rotate(90.0).about([5.0, 5.0]));
        let out = drawn(&plain([4, 2], RED), place, 1.0);
        let inside: Vec<usize> = (0..100).filter(|at| out[*at] >> 24 > 128).collect();
        assert_eq!(inside, [34, 35, 44, 45, 54, 55, 64, 65]);
        let place = Affine::translate(1.0, 0.0).then(Affine::scale(-1.0, 1.0).about([5.0, 0.0]));
        let out = drawn(&plain([2, 1], RED), place, 1.0);
        assert_eq!((out[6], out[7], out[8], out[9]), (0, RED, RED, 0));
    }

    #[test]
    fn nothing_is_drawn_outside_the_clip_or_flat() {
        let picture = plain([30, 30], RED);
        let mut pixels = vec![0; 100];
        let mut target = Target {
            pixels: &mut pixels,
            width: 10,
            clip: [2, 3, 5, 6],
        };
        draw(&mut target, &picture, Affine::translate(-9.0, -9.0), 1.0);
        assert_eq!(pixels.iter().filter(|pixel| **pixel == RED).count(), 9);
        assert!(
            drawn(&picture, Affine::scale(0.0, 1.0), 1.0)
                .iter()
                .all(|it| *it == 0)
        );
    }

    #[test]
    fn a_stamp_is_the_same_as_a_drawing_on_whole_pixels() {
        for at in [[3, 5], [-2, -1], [8, 9], [20, 0]] {
            let picture = plain([4, 2], 0x8080_0000);
            let place = Affine::translate(f64::from(at[0]), f64::from(at[1]));
            let mut pixels = vec![0; 100];
            let mut target = Target {
                pixels: &mut pixels,
                width: 10,
                clip: [0, 0, 10, 10],
            };
            stamp(&mut target, &picture, at);
            assert_eq!(pixels, drawn(&picture, place, 1.0), "{at:?}");
        }
    }

    #[test]
    fn a_drawing_of_ours_has_the_size_and_colour_asked_for() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"><path d="M0 0h4v2h-4z" fill="#ff8000"/></svg>"##;
        let picture = Picture::from_svg(svg, [4.0, 2.0], 1.5).unwrap();
        assert_eq!(picture.size, [6, 3]);
        assert!(picture.pixels.iter().all(|it| *it == 0xFFFF_8000));
        assert!(Picture::from_svg("<nothing", [1.0; 2], 1.0).is_none());
    }

    #[test]
    fn a_shrunk_picture_keeps_its_colours() {
        let mut picture = plain([4, 4], RED);
        assert!(picture.shrunk([3, 2]).pixels.iter().all(|it| *it == RED));
        picture.pixels[..8].fill(0);
        let half = picture.shrunk([1, 1]);
        assert_eq!(half.pixels[0] >> 24, 128);
    }
}
