//! Where the pet and its clickable area go on screen, and remembering it.

use crate::Rect;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, io};

/// Gap from the screen edges before the pet is ever moved.
const MARGIN: f64 = 20.0;

/// Top left corner of the pet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub x: f64,
    pub y: f64,
}

/// Screen area of `body`, given in viewBox units.
pub fn hit_rect(pet: Rect, view_box: [f64; 4], body: [f64; 4]) -> Rect {
    let (across, down) = (pet.w / view_box[2], pet.h / view_box[3]);
    Rect {
        x: pet.x + (body[0] - view_box[0]) * across,
        y: pet.y + (body[1] - view_box[1]) * down,
        w: body[2] * across,
        h: body[3] * down,
    }
}

/// Keeps the pet fully inside the display closest to its centre. The primary display comes first
/// in `work_areas` and holds a pet that was never moved.
pub fn place(saved: Option<Saved>, size: [f64; 2], work_areas: &[Rect]) -> Rect {
    let [w, h] = size;
    let Some(primary) = work_areas.first() else {
        let Saved { x, y } = saved.unwrap_or(Saved { x: 0.0, y: 0.0 });
        return Rect { x, y, w, h };
    };
    let Saved { x, y } = saved.unwrap_or(Saved {
        x: primary.x + primary.w - w - MARGIN,
        y: primary.y + primary.h - h - MARGIN,
    });
    let center = [x + w / 2.0, y + h / 2.0];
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
        x: x.min(area.x + area.w - w).max(area.x),
        y: y.min(area.y + area.h - h).max(area.y),
        w,
        h,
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
