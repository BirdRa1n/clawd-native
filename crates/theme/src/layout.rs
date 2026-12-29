// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Where a drawing and its click area go in the window.

use crate::{Layout, Theme, Tier};
use clawd_core::State;

/// Less of the pet than this, in points, cannot be seen or clicked.
const SMALLEST: f64 = 8.0;
/// No canvas needs to be this many times larger than the window.
const LARGEST: f64 = 50.0;

/// x, y, width, height in points from the top left corner of the window.
type Area = [f64; 4];

impl Theme {
    /// The canvas of a drawing. The window is a square of `side` points, which the canvas may
    /// leave.
    pub fn canvas_rect(&self, state: State, file: &str, side: f64) -> Area {
        let view_box = self.view_box_of(file);
        let scale = &self.object_scale;
        let file_scale = scale.file_scales.get(file).copied().unwrap_or(1.0);
        let [right, up] = scale.file_offsets.get(file).copied().unwrap_or_default();
        let [x, y, width, height] = view_box;

        // An SVG shown as an image keeps its own place if its name starts with "mini-".
        let mini = file.starts_with("mini-")
            && self.file_view_boxes.get(file).copied() != Some(self.view_box);
        if let Some(layout) = self.layout.as_ref().filter(|_| !mini) {
            let Layout {
                content_box,
                center_x,
                baseline_y,
                ..
            } = *layout;
            let unit = side * layout.visible_height_ratio * file_scale / content_box[3];
            let bottom = side * layout.baseline_bottom_ratio - (y + height - baseline_y) * unit;
            return [
                side * layout.center_x_ratio - (center_x - x) * unit + right,
                side - height * unit - bottom - up,
                width * unit,
                height * unit,
            ];
        }
        if self.is_document(state, file) {
            let (outer_width, outer_height) = (side * scale.width_ratio, side * scale.height_ratio);
            let left = side * scale.offset_x + right;
            let top = side - outer_height - side * scale.obj_bottom - up;
            return fit(view_box, [left, top, outer_width, outer_height]);
        }
        let drawn = side * scale.img_width_ratio * file_scale;
        let tall = drawn * height / width;
        [
            side * scale.img_offset_x + right,
            side - tall - side * scale.img_bottom - up,
            drawn,
            tall,
        ]
    }

    /// The part of the window that takes clicks. The whole window if the theme leaves nothing.
    pub fn hit_rect(&self, state: State, file: &str, side: f64) -> Area {
        let named = |files: &[String]| files.iter().any(|name| name == file);
        let name = if named(&self.sleeping_hitbox_files) {
            "sleeping"
        } else if named(&self.wide_hitbox_files) {
            "wide"
        } else {
            "default"
        };
        let body = self
            .file_hit_boxes
            .get(file)
            .unwrap_or(&self.hit_boxes[name]);
        inside(self.on_screen(state, file, *body, side), side).unwrap_or([0.0, 0.0, side, side])
    }

    /// The same with a hat, as `dress` says where it is.
    pub fn hit_rect_wearing(
        &self,
        state: State,
        file: &str,
        side: f64,
        hat: Option<[f64; 4]>,
    ) -> Area {
        let body = self.hit_rect(state, file, side);
        let hat = hat.and_then(|hat| inside(self.on_screen(state, file, hat, side), side));
        hat.map_or(body, |hat| {
            let [x, y] = [0, 1].map(|axis| body[axis].min(hat[axis]));
            let end = |axis: usize| (body[axis] + body[axis + 2]).max(hat[axis] + hat[axis + 2]);
            [x, y, end(0) - x, end(1) - y]
        })
    }

    /// Where the pet stands while idle, whatever it is doing: the box its drawings share and its
    /// body, in points in the window. The HUD and the badge follow these, so that a change of
    /// drawing does not move them. The first is `None` for a theme without a layout.
    pub fn standing(&self, side: f64) -> (Option<Area>, Area) {
        let idle = self.states.get("idle").and_then(|idle| idle.files.first());
        let file = idle.map_or("", String::as_str);
        let on_screen = |part| self.on_screen(State::Idle, file, part, side);
        let shared = self.layout.as_ref().map(|l| on_screen(l.content_box));
        (shared, on_screen(self.hit_boxes["default"]))
    }

    /// Whether the eyes of the drawing follow the cursor.
    pub fn follows_cursor(&self, state: State) -> bool {
        if state == State::Idle && !self.rests_as_drawn() {
            return false;
        }
        let eyes = &self.eye_tracking;
        let follows = |name: &str| eyes.enabled && eyes.states.iter().any(|state| state == name);
        let no_own_files = || {
            let own = self.states.get("executing");
            own.is_none_or(|state| state.files.is_empty())
        };
        follows(state.name()) || state == State::Executing && follows("working") && no_own_files()
    }

    /// The middle between the eyes, in points from the top left corner of the window.
    pub fn eye_center(&self, state: State, file: &str, side: f64) -> [f64; 2] {
        let [x, y, width, height] = self.canvas_rect(state, file, side);
        let eyes = &self.eye_tracking;
        [x + width * eyes.eye_ratio_x, y + height * eyes.eye_ratio_y]
    }

    /// The canvas of a drawing, in its own units.
    pub fn view_box_of(&self, file: &str) -> [f64; 4] {
        *self.file_view_boxes.get(file).unwrap_or(&self.view_box)
    }

    fn on_screen(&self, state: State, file: &str, part: [f64; 4], side: f64) -> Area {
        let [x, y, width, height] = self.canvas_rect(state, file, side);
        let view_box = self.view_box_of(file);
        let (across, down) = (width / view_box[2], height / view_box[3]);
        [
            x + (part[0] - view_box[0]) * across,
            y + (part[1] - view_box[1]) * down,
            part[2] * across,
            part[3] * down,
        ]
    }

    /// The original shows some drawings as documents and the others as images, and places them
    /// differently if the theme has no layout.
    fn is_document(&self, state: State, file: &str) -> bool {
        if !file.to_lowercase().ends_with(".svg") {
            return false;
        }
        self.all_documents
            || self.follows_cursor(state)
            || self.document_files.iter().any(|name| name == file)
    }

    /// Drawings that nobody would see.
    pub(crate) fn out_of_sight(&self) -> Vec<String> {
        // Only the proportions count.
        const SIDE: f64 = 240.0;
        let tiers = |name, tiers: &'_ [Tier]| -> Vec<(State, String)> {
            let files = tiers.iter().flat_map(|tier| tier.files.clone());
            files.map(|file| (name, file)).collect()
        };
        let states = self.states.iter().filter_map(|(name, binding)| {
            let state = State::from_name(name)?;
            Some(binding.files.iter().map(move |file| (state, file.clone())))
        });
        let mut hidden: Vec<String> = states
            .flatten()
            .chain(tiers(State::Working, &self.working_tiers))
            .chain(tiers(State::Juggling, &self.juggling_tiers))
            .chain(self.extra_files().map(|file| (State::Idle, file.clone())))
            .filter(|(state, file)| {
                let canvas = self.canvas_rect(*state, file, SIDE);
                let art = match &self.layout {
                    Some(layout) => self.on_screen(*state, file, layout.content_box, SIDE),
                    None => canvas,
                };
                let seen = inside(art, SIDE)
                    .is_some_and(|[_, _, width, height]| width.min(height) >= SMALLEST);
                // Written so that NaN counts as too large.
                let reasonable = canvas[2].max(canvas[3]) <= LARGEST * SIDE;
                !(seen && reasonable)
            })
            .map(|(_, file)| file)
            .collect();
        hidden.sort_unstable();
        hidden.dedup();
        hidden
    }
}

/// The largest area with the proportions of `view_box` in the middle of `outer`.
fn fit([_, _, width, height]: [f64; 4], outer: Area) -> Area {
    let scale = (outer[2] / width).min(outer[3] / height);
    let (width, height) = (width * scale, height * scale);
    [
        outer[0] + (outer[2] - width) / 2.0,
        outer[1] + (outer[3] - height) / 2.0,
        width,
        height,
    ]
}

/// The part of `area` in the window, if any.
fn inside([x, y, width, height]: Area, side: f64) -> Option<Area> {
    let (left, top) = (x.max(0.0), y.max(0.0));
    let (right, bottom) = ((x + width).min(side), (y + height).min(side));
    (right > left && bottom > top).then_some([left, top, right - left, bottom - top])
}
