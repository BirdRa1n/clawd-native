//! Where the bubbles go, as upstream `computeBubbleStackLayout` and `areBubbleBoundsSafe` in
//! `permission.js` place them, and which wait in the queue when they do not all fit, as
//! `selectOverflowRepresentatives` in `permission-overflow-model.js` chooses.
//!
//! Coordinates are top-left, in points. The oldest bubble is always the highest.

/// A rectangle: top-left corner and size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The pet's body on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

impl Corner {
    /// As the original's `bubbleFixedCorner`; anything else is its default.
    pub fn from_setting(value: &str) -> Self {
        match value {
            "top-left" => Self::TopLeft,
            "top-right" => Self::TopRight,
            "bottom-left" => Self::BottomLeft,
            _ => Self::BottomRight,
        }
    }

    fn left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }
}

/// Bubbles beside the pet instead of in a corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Follow {
    /// As the original's `bubbleFollowPreference`: "auto", "left" or "right".
    pub preference: String,
    /// `None` falls back to the corner.
    pub hit: Option<Edges>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub follow: Option<Follow>,
    pub corner: Corner,
    /// Width and height of each bubble, oldest first.
    pub sizes: Vec<[f64; 2]>,
    pub margin: f64,
    pub gap: f64,
    pub work: Bounds,
    /// Room kept below the pet, for the HUD.
    pub reserve: f64,
    /// Places the stack must not cover.
    pub avoid: Vec<Bounds>,
}

/// One frame per bubble, oldest first.
pub fn layout(input: &Layout) -> Vec<Bounds> {
    if input.sizes.is_empty() {
        return Vec::new();
    }
    let sizes: Vec<[f64; 2]> = (input.sizes.iter())
        .map(|[w, h]| [js_round(*w).max(1.0), js_round(*h).max(1.0)])
        .collect();
    let width = sizes.iter().map(|[w, _]| *w).fold(f64::MIN, f64::max);
    let heights: Vec<f64> = sizes.iter().map(|[_, h]| *h).collect();
    let uniform = uniform_layout(input, &heights, width);
    align(&uniform, &sizes, width, input)
}

/// Inside the work area and clear of every place to avoid.
pub fn safe(bounds: &[Bounds], work: &Bounds, avoid: &[Bounds]) -> bool {
    if !usable(work) {
        return false;
    }
    let avoid: Vec<&Bounds> = avoid.iter().filter(|rect| usable(rect)).collect();
    bounds.iter().all(|rect| {
        usable(rect)
            && rect.x >= work.x
            && rect.y >= work.y
            && rect.x + rect.width <= work.x + work.width
            && rect.y + rect.height <= work.y + work.height
            && !avoid.iter().any(|other| intersects(rect, other))
    })
}

/// Which requests stay on screen when they do not all fit: the oldest of each session, oldest
/// first, while `fits` says the chosen ones (and the queue) fit; something is always left for
/// the queue. `sessions` holds each request's session, oldest first; an empty one is a session
/// of its own. Returns the indices shown and those waiting.
pub fn overflow(sessions: &[&str], fits: impl Fn(&[usize]) -> bool) -> (Vec<usize>, Vec<usize>) {
    let mut seen: Vec<&str> = Vec::new();
    let mut chosen: Vec<usize> = Vec::new();
    for (index, session) in sessions.iter().enumerate() {
        if !session.is_empty() {
            if seen.contains(session) {
                continue;
            }
            seen.push(session);
        }
        let mut candidate = chosen.clone();
        candidate.push(index);
        if fits(&candidate) {
            chosen = candidate;
        }
    }
    if chosen.len() == sessions.len() {
        chosen.pop();
    }
    let hidden = (0..sessions.len())
        .filter(|i| !chosen.contains(i))
        .collect();
    (chosen, hidden)
}

/// `Math.round`: halves go up.
fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn usable(rect: &Bounds) -> bool {
    [rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|n| n.is_finite())
        && rect.width > 0.0
        && rect.height > 0.0
}

fn intersects(a: &Bounds, b: &Bounds) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

fn from_top(heights: &[f64], x: f64, top: f64, width: f64, gap: f64) -> Vec<Bounds> {
    let mut y = top;
    (heights.iter())
        .map(|&height| {
            let bounds = Bounds {
                x,
                y,
                width,
                height,
            };
            y += height + gap;
            bounds
        })
        .collect()
}

/// The top nearest `ideal` that keeps the stack inside the margins and clear of `avoid`.
fn clear_top(x: f64, width: f64, total: f64, ideal: f64, input: &Layout) -> Option<f64> {
    let work = &input.work;
    let min = work.y + input.margin;
    let max = work.y + work.height - input.margin - total;
    let avoid: Vec<&Bounds> = input.avoid.iter().filter(|r| usable(r)).collect();
    if max < min {
        let rect = Bounds {
            x,
            y: min,
            width,
            height: total,
        };
        return (!avoid.iter().any(|other| intersects(&rect, other))).then_some(min);
    }
    let mut candidates = vec![ideal.clamp(min, max), min, max];
    for rect in &avoid {
        if x >= rect.x + rect.width || x + width <= rect.x {
            continue;
        }
        candidates.push(rect.y - input.gap - total);
        candidates.push(rect.y + rect.height + input.gap);
    }
    let mut unique: Vec<f64> = Vec::new();
    for candidate in candidates {
        if !unique.contains(&candidate) {
            unique.push(candidate);
        }
    }
    unique.retain(|c| c.is_finite() && *c >= min && *c <= max);
    unique.sort_by(|a, b| ((a - ideal).abs().total_cmp(&(b - ideal).abs())).then(a.total_cmp(b)));
    unique.into_iter().find(|&top| {
        let rect = Bounds {
            x,
            y: top,
            width,
            height: total,
        };
        !avoid.iter().any(|other| intersects(&rect, other))
    })
}

/// Below the pet: the first top at or under `ideal` clear of `avoid`.
fn downward_top(x: f64, width: f64, total: f64, ideal: f64, input: &Layout) -> Option<f64> {
    let work = &input.work;
    let max = work.y + work.height - total;
    if max < work.y || ideal > max {
        return None;
    }
    let mut y = ideal.max(work.y);
    let avoid: Vec<&Bounds> = input.avoid.iter().filter(|r| usable(r)).collect();
    for _ in 0..=avoid.len() {
        let rect = Bounds {
            x,
            y,
            width,
            height: total,
        };
        let hits: Vec<&&Bounds> = avoid.iter().filter(|o| intersects(&rect, o)).collect();
        if hits.is_empty() {
            return Some(y);
        }
        for other in hits {
            y = y.max(other.y + other.height + input.gap);
        }
        if y > max {
            return None;
        }
    }
    None
}

fn uniform_layout(input: &Layout, heights: &[f64], width: f64) -> Vec<Bounds> {
    let (work, margin, gap) = (&input.work, input.margin, input.gap);
    let total: f64 = heights.iter().sum::<f64>() + gap * (heights.len() - 1) as f64;
    let corner = |corner: Corner, fallback: bool| -> Option<Vec<Bounds>> {
        let x = if corner.left() {
            work.x + margin
        } else {
            work.x + work.width - width - margin
        };
        let min = work.y + margin;
        let bottom = work.y + work.height - margin - total;
        let ideal = if corner.top() || bottom < min {
            min
        } else {
            bottom
        };
        match clear_top(x, width, total, ideal, input) {
            Some(top) => Some(from_top(heights, x, top, width, gap)),
            None => fallback.then(|| from_top(heights, x, ideal, width, gap)),
        }
    };
    let Some(Follow {
        preference,
        hit: Some(hit),
    }) = &input.follow
    else {
        return corner(input.corner, true).unwrap_or_default();
    };
    let (bottom, left, right) = (
        js_round(hit.bottom),
        js_round(hit.left),
        js_round(hit.right),
    );
    let centre_x = js_round((hit.left + hit.right) / 2.0);
    let centre_y = js_round((hit.top + hit.bottom) / 2.0);
    let reserve = input.reserve.max(0.0);
    let room_right = work.x + work.width - right;
    let room_left = left - work.x;
    let sides = if room_right >= room_left {
        ["right", "left"]
    } else {
        ["left", "right"]
    };
    let order = match preference.as_str() {
        "left" => ["left", "below", "right"],
        "right" => ["right", "below", "left"],
        _ => ["below", sides[0], sides[1]],
    };
    for candidate in order {
        let found = if candidate == "below" {
            let x = (centre_x - js_round(width / 2.0))
                .min(work.x + work.width - width)
                .max(work.x);
            downward_top(x, width, total, bottom + reserve, input)
                .map(|top| from_top(heights, x, top, width, gap))
        } else {
            let fits = if candidate == "right" {
                room_right >= width
            } else {
                room_left >= width
            };
            let x = if candidate == "right" {
                right
            } else {
                left - width
            };
            if fits {
                clear_top(x, width, total, centre_y - js_round(total / 2.0), input)
                    .map(|top| from_top(heights, x, top, width, gap))
            } else {
                None
            }
        };
        if let Some(found) = found {
            return found;
        }
    }
    corner(Corner::BottomRight, true).unwrap_or_default()
}

/// Bubbles narrower than the widest line up with the pet's side, or the corner's.
fn align(uniform: &[Bounds], sizes: &[[f64; 2]], width: f64, input: &Layout) -> Vec<Bounds> {
    let Some(first) = uniform.first() else {
        return Vec::new();
    };
    #[derive(PartialEq)]
    enum Side {
        Left,
        Right,
        Centre,
    }
    let side = match &input.follow {
        Some(Follow { hit: Some(hit), .. }) => {
            let fallback = input.work.x + input.work.width - width - input.margin;
            if first.x == js_round(hit.right) {
                Side::Left
            } else if first.x + width == js_round(hit.left) || first.x == fallback {
                Side::Right
            } else {
                Side::Centre
            }
        }
        _ if input.corner.left() => Side::Left,
        _ => Side::Right,
    };
    (uniform.iter().zip(sizes))
        .map(|(bounds, [w, h])| {
            let x = match side {
                Side::Left => bounds.x,
                Side::Right => bounds.x + width - w,
                Side::Centre => bounds.x + js_round((width - w) / 2.0),
            };
            Bounds {
                x,
                y: bounds.y,
                width: *w,
                height: *h,
            }
        })
        .collect()
}
