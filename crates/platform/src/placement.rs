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
