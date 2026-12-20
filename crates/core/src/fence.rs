// Adapted from src/roam-fence.js, src/roam-fence-picker.js and
// src/roam-fence-picker-geometry.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! The roam area: where free roam may go, as fractions of the work area, and the rectangle the
//! owner draws to choose it. Reading the file is up to the caller.

use serde_json::Value;

/// Fractions of the work area, from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    /// As saved: six decimals.
    pub fn rounded(self) -> Self {
        let six = |n: f64| format!("{n:.6}").parse().unwrap_or(n);
        Self {
            left: six(self.left),
            top: six(self.top),
            right: six(self.right),
            bottom: six(self.bottom),
        }
    }

    /// `[left, top, right, bottom]` in points.
    fn on(self, [x, y, w, h]: [f64; 4]) -> [f64; 4] {
        [
            x + js_round(w * self.left),
            y + js_round(h * self.top),
            x + js_round(w * self.right),
            y + js_round(h * self.bottom),
        ]
    }
}

/// What is known of the area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FenceStatus {
    /// Nothing read yet.
    Unknown,
    Off,
    On(Area),
}

impl FenceStatus {
    /// `None` while unknown: free roam waits instead of using the whole screen.
    pub fn walk_area(self) -> Option<Option<Area>> {
        match self {
            Self::Unknown => None,
            Self::Off => Some(None),
            Self::On(area) => Some(Some(area)),
        }
    }
}

/// One read of the file.
#[derive(Clone, Copy, Debug)]
pub enum FenceRead<'a> {
    Text(&'a str),
    Missing,
    /// Not a regular file, or too large.
    Refused,
    /// Any other error.
    Failed,
}

/// The file at most, in bytes.
pub const MAX_AREA_FILE: u64 = 64 * 1024;

/// What the file says, `None` if it is not valid. Strict: a real boolean `enabled`, finite
/// fractions with left < right and top < bottom; a leading BOM is allowed.
pub fn parse_area(text: &str) -> Option<FenceStatus> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let value: Value = serde_json::from_str(text).ok()?;
    let object = value.as_object()?;
    let enabled = object.get("enabled")?.as_bool()?;
    let edge = |name: &str, default: f64| match object.get(name) {
        None => Some(default),
        Some(value) => value.as_f64().filter(|n| n.is_finite()),
    };
    let area = Area {
        left: edge("left", 0.0)?,
        top: edge("top", 0.0)?,
        right: edge("right", 1.0)?,
        bottom: edge("bottom", 1.0)?,
    };
    let good = |low: f64, high: f64| low >= 0.0 && high <= 1.0 && low < high;
    if !good(area.left, area.right) || !good(area.top, area.bottom) {
        return None;
    }
    Some(if enabled {
        FenceStatus::On(area)
    } else {
        FenceStatus::Off
    })
}

/// The area as the reads so far tell it. Never fails open: a bad read keeps the last good one.
#[derive(Debug)]
pub struct Fence {
    status: FenceStatus,
    missing_once: bool,
}

impl Default for Fence {
    fn default() -> Self {
        Self::new()
    }
}

impl Fence {
    pub fn new() -> Self {
        Self {
            status: FenceStatus::Unknown,
            missing_once: false,
        }
    }

    pub fn status(&self) -> FenceStatus {
        self.status
    }

    pub fn read(&mut self, read: FenceRead) {
        let missing = matches!(read, FenceRead::Missing);
        let active = matches!(self.status, FenceStatus::On(_));
        match read {
            // A save that replaces the file can hide it once.
            FenceRead::Missing if active && !self.missing_once => {}
            FenceRead::Missing => self.status = FenceStatus::Off,
            FenceRead::Text(text) => {
                if let Some(status) = parse_area(text) {
                    self.status = status;
                }
            }
            FenceRead::Refused | FenceRead::Failed => {}
        }
        self.missing_once = missing && active && !self.missing_once;
    }
}

/// Whether the window, at `to` and of this size, is inside the area of `work`.
pub fn fits_area(to: [f64; 2], [w, h]: [f64; 2], work: [f64; 4], area: Area) -> bool {
    let [left, top, right, bottom] = area.on(work);
    to[0] >= left && to[0] + w <= right && to[1] >= top && to[1] + h <= bottom
}

/// The limits of the walk for a window `[x, y, w, h]`, inside `work` and the area.
pub(crate) struct Limits {
    pub x: [f64; 2],
    pub y: [f64; 2],
    /// The area moved the limits of an axis.
    pub altered: [bool; 2],
    /// Each axis of the window is inside the area.
    pub inside: [bool; 2],
}

pub(crate) fn limits(window: [f64; 4], work: [f64; 4], band: f64, area: Option<Area>) -> Limits {
    let [x, y, w, h] = window;
    let [wx, wy, ww, wh] = work;
    let (margin_x, margin_y) = (js_round(ww * band), js_round(wh * band));
    let bx = [wx + margin_x, wx + ww - w - margin_x];
    let by = [wy + margin_y, wy + wh - h - margin_y];
    let Some(area) = area else {
        return Limits {
            x: bx,
            y: by,
            altered: [false; 2],
            inside: [true; 2],
        };
    };
    let [left, top, right, bottom] = area.on(work);
    let inside = [x >= left && x + w <= right, y >= top && y + h <= bottom];
    let start_inside = inside[0] && inside[1];
    let narrows = [
        left > wx || right < wx + js_round(ww),
        top > wy || bottom < wy + js_round(wh),
    ];
    let axis = |band: [f64; 2], fence: [f64; 2], narrows: bool| {
        let both = [band[0].max(fence[0]), band[1].min(fence[1])];
        if both[1] < both[0] && (narrows || !start_inside) {
            fence
        } else {
            both
        }
    };
    let lx = axis(bx, [left, right - w], narrows[0]);
    let ly = axis(by, [top, bottom - h], narrows[1]);
    Limits {
        x: lx,
        y: ly,
        altered: [lx != bx, ly != by],
        inside,
    }
}

/// What dragging at a point of the picker does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// A new rectangle.
    Draw,
    Move,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

const GRIPS: [(Grip, &str); 10] = [
    (Grip::Draw, "draw"),
    (Grip::Move, "move"),
    (Grip::North, "n"),
    (Grip::South, "s"),
    (Grip::East, "e"),
    (Grip::West, "w"),
    (Grip::NorthEast, "ne"),
    (Grip::NorthWest, "nw"),
    (Grip::SouthEast, "se"),
    (Grip::SouthWest, "sw"),
];

impl Grip {
    /// As the original names it.
    pub fn name(self) -> &'static str {
        GRIPS
            .iter()
            .find(|(grip, _)| *grip == self)
            .map_or("draw", |(_, name)| name)
    }

    pub fn from_name(name: &str) -> Option<Self> {
        GRIPS
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(grip, _)| *grip)
    }

    fn has(self, side: char) -> bool {
        self.name().contains(side) && !matches!(self, Self::Draw | Self::Move)
    }
}

/// How close to an edge, in points, grabs it.
pub const EDGE: f64 = 12.0;

fn usable(rect: Option<[f64; 4]>) -> Option<[f64; 4]> {
    rect.filter(|r| r.iter().all(|n| n.is_finite()) && r[2] > 0.0 && r[3] > 0.0)
}

/// What a drag from `point` does to `selection`, `[x, y, width, height]` from the top left.
pub fn hit_test(selection: Option<[f64; 4]>, [px, py]: [f64; 2]) -> Grip {
    let Some([x, y, w, h]) = usable(selection) else {
        return Grip::Draw;
    };
    let (left, top, right, bottom) = (x, y, x + w, y + h);
    let t = EDGE;
    let within_x = px >= left - t && px <= right + t;
    let within_y = py >= top - t && py <= bottom + t;
    let (dl, dr, dt, db) = (
        (px - left).abs(),
        (px - right).abs(),
        (py - top).abs(),
        (py - bottom).abs(),
    );
    let (near_l, near_r) = (within_y && dl <= t, within_y && dr <= t);
    let (near_t, near_b) = (within_x && dt <= t, within_x && db <= t);
    let horizontal = match (near_l, near_r) {
        (true, true) => Some(if dl <= dr { 'w' } else { 'e' }),
        (true, false) => Some('w'),
        (false, true) => Some('e'),
        (false, false) => None,
    };
    let vertical = match (near_t, near_b) {
        (true, true) => Some(if dt <= db { 'n' } else { 's' }),
        (true, false) => Some('n'),
        (false, true) => Some('s'),
        (false, false) => None,
    };
    let name: String = vertical.into_iter().chain(horizontal).collect();
    if let Some(grip) = Grip::from_name(&name).filter(|_| !name.is_empty()) {
        return grip;
    }
    if px >= left && px <= right && py >= top && py <= bottom {
        Grip::Move
    } else {
        Grip::Draw
    }
}

/// The selection while dragging from `start` to `current`, inside a picker of `size`.
pub fn drag_selection(
    grip: Grip,
    start: [f64; 2],
    current: [f64; 2],
    initial: Option<[f64; 4]>,
    [width, height]: [f64; 2],
) -> [f64; 4] {
    let size = |n: f64| js_round(if n.is_finite() && n != 0.0 { n } else { 1.0 }).max(1.0);
    let (aw, ah) = (size(width), size(height));
    let clamp = |n: f64, low: f64, high: f64| n.max(low).min(high);
    let s = [
        clamp(js_round(start[0]), 0.0, aw),
        clamp(js_round(start[1]), 0.0, ah),
    ];
    let c = [
        clamp(js_round(current[0]), 0.0, aw),
        clamp(js_round(current[1]), 0.0, ah),
    ];
    let initial = usable(initial);
    let (Some(initial), false) = (initial, grip == Grip::Draw) else {
        let (mut left, mut right) = (s[0].min(c[0]), s[0].max(c[0]));
        let (mut top, mut bottom) = (s[1].min(c[1]), s[1].max(c[1]));
        if left == right {
            if right < aw {
                right += 1.0
            } else {
                left = (left - 1.0).max(0.0)
            }
        }
        if top == bottom {
            if bottom < ah {
                bottom += 1.0
            } else {
                top = (top - 1.0).max(0.0)
            }
        }
        return [left, top, right - left, bottom - top];
    };
    let [x, y, w, h] = initial.map(js_round);
    let (dx, dy) = (c[0] - s[0], c[1] - s[1]);
    if grip == Grip::Move {
        return [
            clamp(x + dx, 0.0, (aw - w).max(0.0)),
            clamp(y + dy, 0.0, (ah - h).max(0.0)),
            w,
            h,
        ];
    }
    let (mut left, mut top, mut right, mut bottom) = (x, y, x + w, y + h);
    if grip.has('w') {
        left = clamp(left + dx, 0.0, right - 1.0);
    }
    if grip.has('e') {
        right = clamp(right + dx, left + 1.0, aw);
    }
    if grip.has('n') {
        top = clamp(top + dy, 0.0, bottom - 1.0);
    }
    if grip.has('s') {
        bottom = clamp(bottom + dy, top + 1.0, ah);
    }
    [left, top, right - left, bottom - top]
}

/// The area of a selection in a picker of `size`, if it is at least `minimum` and inside.
pub fn selection_to_area(selection: [f64; 4], size: [f64; 2], minimum: [f64; 2]) -> Option<Area> {
    let [x, y, w, h] = usable(Some(selection))?.map(js_round);
    if !size.iter().all(|n| n.is_finite() && *n > 0.0) {
        return None;
    }
    let (aw, ah) = (js_round(size[0]).max(1.0), js_round(size[1]).max(1.0));
    let least = |n: f64| {
        if n.is_finite() && n != 0.0 {
            n.ceil().max(1.0)
        } else {
            1.0
        }
    };
    if x < 0.0 || y < 0.0 || w < least(minimum[0]) || h < least(minimum[1]) {
        return None;
    }
    if x + w > aw || y + h > ah {
        return None;
    }
    Some(Area {
        left: x / aw,
        top: y / ah,
        right: (x + w) / aw,
        bottom: (y + h) / ah,
    })
}

/// `Math.round`: halves go up.
pub(crate) fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}
