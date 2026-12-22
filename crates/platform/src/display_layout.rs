//! Displays of different scales side by side, in points.
//!
//! Windows places displays in physical pixels, each with its own scale. Points must have one
//! plane for all of them: the primary display starts at zero, and every other one touches the
//! neighbour it touches in pixels, as Electron does it.

use crate::Rect;

/// A display in physical pixels: left, top, right and bottom, and pixels per point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pixels {
    pub edges: [i32; 4],
    pub scale: f64,
}

/// A display with its place in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub pixels: Pixels,
    /// The top left corner, in points.
    pub origin: [f64; 2],
}

impl Placed {
    pub fn points(&self, edges: [i32; 4]) -> Rect {
        let [x, y] = self.point([edges[0], edges[1]]);
        Rect {
            x,
            y,
            w: f64::from(edges[2] - edges[0]) / self.pixels.scale,
            h: f64::from(edges[3] - edges[1]) / self.pixels.scale,
        }
    }

    pub fn frame(&self) -> Rect {
        self.points(self.pixels.edges)
    }

    pub fn point(&self, [x, y]: [i32; 2]) -> [f64; 2] {
        let [left, top, ..] = self.pixels.edges;
        [
            self.origin[0] + f64::from(x - left) / self.pixels.scale,
            self.origin[1] + f64::from(y - top) / self.pixels.scale,
        ]
    }

    pub fn to_pixels(self, [x, y]: [f64; 2]) -> [i32; 2] {
        let [left, top, ..] = self.pixels.edges;
        [
            left + ((x - self.origin[0]) * self.pixels.scale).round() as i32,
            top + ((y - self.origin[1]) * self.pixels.scale).round() as i32,
        ]
    }
}

/// The first display is the primary one.
pub(crate) fn lay_out(displays: &[Pixels]) -> Vec<Placed> {
    let mut placed: Vec<Option<Placed>> = vec![None; displays.len()];
    if let Some(first) = displays.first() {
        placed[0] = Some(Placed {
            pixels: *first,
            origin: [0.0, 0.0],
        });
    }
    loop {
        // Next to a neighbour, better one that leaves it clear of the others.
        let mut found: Option<(usize, [f64; 2])> = None;
        for at in (0..displays.len()).filter(|at| placed[*at].is_none()) {
            let known = placed.iter().flatten();
            for origin in known.filter_map(|known| beside(known, &displays[at])) {
                let next = Placed {
                    pixels: displays[at],
                    origin,
                };
                if placed.iter().flatten().all(|known| !overlap(known, &next)) {
                    found = Some((at, origin));
                    break;
                }
                found = found.or(Some((at, origin)));
            }
            if found.is_some() {
                break;
            }
        }
        let Some((at, origin)) = found else { break };
        placed[at] = Some(Placed {
            pixels: displays[at],
            origin,
        });
    }
    let scale = displays.first().map_or(1.0, |first| first.scale);
    let each = placed.into_iter().zip(displays);
    each.map(|(placed, pixels)| {
        placed.unwrap_or(Placed {
            pixels: *pixels,
            origin: [
                f64::from(pixels.edges[0]) / scale,
                f64::from(pixels.edges[1]) / scale,
            ],
        })
    })
    .collect()
}

fn overlap(a: &Placed, b: &Placed) -> bool {
    let (a, b) = (a.frame(), b.frame());
    let apart = |start: f64, size: f64, other: f64, room: f64| {
        start + size <= other + 0.5 || other + room <= start + 0.5
    };
    !apart(a.x, a.w, b.x, b.w) && !apart(a.y, a.h, b.y, b.h)
}

/// The top left corner of `next`, when it shares an edge with `known`.
fn beside(known: &Placed, next: &Pixels) -> Option<[f64; 2]> {
    let [kl, kt, kr, kb] = known.pixels.edges;
    let [l, t, r, b] = next.edges;
    let frame = known.frame();
    let (w, h) = (f64::from(r - l) / next.scale, f64::from(b - t) / next.scale);
    // What sticks out before the neighbour is this display's own; the rest is the neighbour's.
    let along = |offset: i32| {
        let scale = if offset < 0 {
            next.scale
        } else {
            known.pixels.scale
        };
        f64::from(offset) / scale
    };
    let rows = t < kb && b > kt;
    let columns = l < kr && r > kl;
    if rows && l == kr {
        Some([frame.x + frame.w, frame.y + along(t - kt)])
    } else if rows && r == kl {
        Some([frame.x - w, frame.y + along(t - kt)])
    } else if columns && t == kb {
        Some([frame.x + along(l - kl), frame.y + frame.h])
    } else if columns && b == kt {
        Some([frame.x + along(l - kl), frame.y - h])
    } else {
        None
    }
}

/// The display that holds this point, or the nearest one.
pub(crate) fn nearest(displays: &[Placed], [x, y]: [f64; 2]) -> Option<&Placed> {
    let away = |display: &Placed| {
        let frame = display.frame();
        let dx = (frame.x - x).max(x - (frame.x + frame.w)).max(0.0);
        let dy = (frame.y - y).max(y - (frame.y + frame.h)).max(0.0);
        dx.hypot(dy)
    };
    (displays.iter()).min_by(|a, b| away(a).total_cmp(&away(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(edges: [i32; 4], scale: f64) -> Pixels {
        Pixels { edges, scale }
    }

    #[test]
    fn neighbours_touch_whatever_their_scales() {
        let displays = lay_out(&[
            display([0, 0, 2880, 1800], 1.5),
            display([2880, 0, 4800, 1080], 1.0),
            display([-3840, -360, 0, 1800], 2.0),
            display([2880, 1080, 4800, 2160], 1.25),
        ]);
        let frames: Vec<Rect> = displays.iter().map(Placed::frame).collect();
        let rect = |x, y, w, h| Rect { x, y, w, h };
        assert_eq!(frames[0], rect(0.0, 0.0, 1920.0, 1200.0));
        assert_eq!(frames[1], rect(1920.0, 0.0, 1920.0, 1080.0));
        assert_eq!(frames[2], rect(-1920.0, -180.0, 1920.0, 1080.0));
        assert_eq!(frames[3], rect(1920.0, 1080.0, 1536.0, 864.0));
    }

    #[test]
    fn a_point_goes_there_and_back() {
        let displays = lay_out(&[
            display([0, 0, 2880, 1800], 1.5),
            display([2880, 0, 4800, 1080], 1.0),
        ]);
        for (at, pixel) in [(0, [1500, 900]), (1, [3000, 40])] {
            let point = displays[at].point(pixel);
            assert_eq!(nearest(&displays, point), Some(&displays[at]));
            assert_eq!(displays[at].to_pixels(point), pixel);
        }
    }

    #[test]
    fn one_that_touches_nothing_still_has_a_place() {
        let displays = lay_out(&[
            display([0, 0, 1000, 1000], 1.0),
            display([5000, 0, 6000, 1000], 2.0),
        ]);
        assert_eq!(displays[1].origin, [5000.0, 0.0]);
        assert!(lay_out(&[]).is_empty());
        assert_eq!(nearest(&[], [0.0, 0.0]), None);
    }
}
