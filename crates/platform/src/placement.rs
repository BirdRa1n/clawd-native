//! Where the pet and its clickable area go on screen, and remembering it.

use crate::Rect;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, io};

/// Gap from the screen edges before the pet is ever moved.
const MARGIN: f64 = 20.0;

/// Side of the window when it was not saved yet.
const FIRST_SIDE: f64 = 128.0;

/// Top left corner of the pet's window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub x: f64,
    pub y: f64,
    /// Of the window, which is a square.
    #[serde(default = "first_side")]
    pub side: f64,
}

fn first_side() -> f64 {
    FIRST_SIDE
}

/// Keeps the body of the pet fully inside the display closest to it. The window around it, which
/// nobody sees, may leave the display. `body` is relative to the window. The primary display comes
/// first in `work_areas` and holds a pet that was never moved.
pub fn place(saved: Option<Saved>, size: [f64; 2], body: Rect, work_areas: &[Rect]) -> Rect {
    let [w, h] = size;
    // With another size of window, the middle of its lower edge stays where it was.
    let corner = saved.map(|Saved { x, y, side }| (x + (side - w) / 2.0, y + side - h));
    let Some(primary) = work_areas.first() else {
        let (x, y) = corner.unwrap_or_default();
        return Rect { x, y, w, h };
    };
    let (x, y) = match corner {
        Some((x, y)) => (x + body.x, y + body.y),
        None => (
            primary.x + primary.w - body.w - MARGIN,
            primary.y + primary.h - body.h - MARGIN,
        ),
    };
    let center = [x + body.w / 2.0, y + body.h / 2.0];
    let distance = |area: &Rect| {
        let outside = |at: f64, start: f64, size: f64| at - at.clamp(start, start + size);
        outside(center[0], area.x, area.w).hypot(outside(center[1], area.y, area.h))
    };
    let area = work_areas
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        .unwrap_or(primary);
    Rect {
        // `max` last: a pet larger than the display keeps its top left corner visible.
        x: x.min(area.x + area.w - body.w).max(area.x) - body.x,
        y: y.min(area.y + area.h - body.h).max(area.y) - body.y,
        w,
        h,
    }
}

/// The part of a window of this side that must stay on the display when the pet may go past its
/// edges: 60% of the window hides above the top, and 25% below the bottom, as in the original's
/// `src/visible-margins.js`. The sides are as always.
pub fn pinned_body(body: Rect, side: f64) -> Rect {
    let round = |n: f64| (n + 0.5).floor();
    let y = round(side * 0.6);
    Rect {
        y,
        h: side - round(side * 0.25) - y,
        ..body
    }
}

/// The window's top left corners where the body rests against the left, right, top and bottom of
/// the display closest to it: `[min_x, max_x, min_y, max_y]`. `at` is the window's corner and
/// `body` is relative to the window.
pub fn rest_range(at: [f64; 2], body: Rect, work_areas: &[Rect]) -> Option<[f64; 4]> {
    let center = [at[0] + body.x + body.w / 2.0, at[1] + body.y + body.h / 2.0];
    let distance = |area: &&Rect| {
        let outside = |at: f64, start: f64, size: f64| at - at.clamp(start, start + size);
        outside(center[0], area.x, area.w).hypot(outside(center[1], area.y, area.h))
    };
    let area = work_areas
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))?;
    // As in `place`: a body larger than the display keeps its top left corner on it.
    Some([
        area.x - body.x,
        (area.x + area.w - body.w).max(area.x) - body.x,
        area.y - body.y,
        (area.y + area.h - body.h).max(area.y) - body.y,
    ])
}

/// The shares of the display the menu offers, in percent of its long side.
pub const SIZE_STEPS: [f64; 5] = [6.0, 9.0, 12.0, 15.0, 18.0];
/// About as large as the 240-point window before sizes existed: twice the original's 9%.
pub const DEFAULT_SHARE: f64 = 18.0;
/// The original's largest share.
const MAX_SHARE: f64 = 30.0;
const PORTRAIT_BOOST: f64 = 1.6;
const PORTRAIT_MAX_WIDTH: f64 = 0.6;

/// Side of the pet's window for `share` percent of the work area's long side. Portrait displays
/// get 1.6 times more, up to 60% of their width. Follows `getProportionalPixelSize` of the
/// original, which takes 10% for a share that is not a number.
pub fn pet_side(share: f64, work: Rect) -> f64 {
    let share = if share.is_finite() { share } else { 10.0 };
    let round = |n: f64| (n + 0.5).floor();
    let side = round(work.w.max(work.h) * share / 100.0);
    if work.h > work.w && work.w > 0.0 {
        round(side * PORTRAIT_BOOST).min(round(work.w * PORTRAIT_MAX_WIDTH))
    } else {
        side
    }
}

/// Top left corner of a window of this side in the middle of the work area, in whole points
/// rounded as the original rounds them.
pub fn centered(work: Rect, side: f64) -> [f64; 2] {
    let round = |n: f64| (n + 0.5).floor();
    [
        round(work.x + (work.w - side) / 2.0),
        round(work.y + (work.h - side) / 2.0),
    ]
}

/// Which of the areas holds the middle of the frame, or is closest to it.
pub fn nearest_display(frame: Rect, areas: &[Rect]) -> Option<usize> {
    let [x, y] = [frame.x + frame.w / 2.0, frame.y + frame.h / 2.0];
    let outside = |at: f64, start: f64, size: f64| at - at.clamp(start, start + size);
    let distance = |a: &Rect| outside(x, a.x, a.w).hypot(outside(y, a.y, a.h));
    (0..areas.len()).min_by(|&a, &b| distance(&areas[a]).total_cmp(&distance(&areas[b])))
}

/// The size chosen, as a share of the display, and the points it keeps across displays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizing {
    share: f64,
    keep: bool,
    kept: Option<f64>,
}

impl Sizing {
    /// A share that is not between 0 and 30 means the default.
    pub fn new(share: f64, keep: bool) -> Self {
        let share = if share.is_finite() && share > 0.0 {
            share.min(MAX_SHARE)
        } else {
            DEFAULT_SHARE
        };
        Self {
            share,
            keep,
            kept: None,
        }
    }

    /// At start: a kept size larger than the display the pet starts on is dropped.
    pub fn restore(share: f64, keep: bool, kept: Option<f64>, work: Rect) -> Self {
        let mut sizing = Self::new(share, keep);
        let fits =
            |side: &f64| side.is_finite() && *side > 0.0 && *side <= work.w && *side <= work.h;
        sizing.kept = kept.filter(|_| keep).filter(fits);
        if keep && sizing.kept.is_none() {
            sizing.kept = Some(pet_side(sizing.share, work));
        }
        sizing
    }

    pub fn share(&self) -> f64 {
        self.share
    }

    pub fn keeps(&self) -> bool {
        self.keep
    }

    /// The points kept across displays, while that is on.
    pub fn kept(&self) -> Option<f64> {
        self.kept
    }

    /// Side of the window on the display with this work area.
    pub fn side(&self, work: Rect) -> f64 {
        self.kept.unwrap_or_else(|| pet_side(self.share, work))
    }

    /// `work` is the display the pet is on: a kept size is taken from it.
    pub fn set_share(&mut self, share: f64, work: Rect) {
        *self = Self::new(share, self.keep);
        self.seed(work);
    }

    pub fn set_keep(&mut self, keep: bool, work: Rect) {
        self.keep = keep;
        self.kept = None;
        self.seed(work);
    }

    fn seed(&mut self, work: Rect) {
        if self.keep {
            self.kept = Some(pet_side(self.share, work));
        }
    }
}

/// `None` when the file is missing or unreadable: the pet then uses its default corner.
pub fn load_saved(path: &Path) -> Option<Saved> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Replaces the file in one step, so a crash never leaves half of it.
pub fn store_saved(path: &Path, saved: &Saved) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec(saved)?)?;
    fs::rename(&temporary, path)
}
