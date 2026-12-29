//! Draws a clip layer by layer, and says when it next looks different.
//!
//! Tracks are played as held poses, all on one clock, so the picture is only made again when
//! something visible changes. Between two of them the program sleeps.

use super::canvas::{Canvas, Colour, round};
use super::motion::{self as moves, Arrival};
use super::picture::{Affine, Picture, Target, draw};
use crate::motion;
use crate::{ColorMatrix, Fade, Rect};
use anim::{
    Clip, Easing, Layer, Pose, Property, Track, VISIBLE_PIXELS, fade, largest_scale, on_ticks_of,
    reach, steps_of,
};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A track with the poses it holds, and since when in each iteration.
struct Played {
    track: Track,
    held: Vec<(f64, Pose)>,
}

impl Played {
    fn new(track: &Track, ticks: f64, reach: f64, tolerance: f64) -> Self {
        Self {
            track: track.clone(),
            held: steps_of(track, ticks, reach, tolerance),
        }
    }

    /// The pose at this moment, over `base`, and how long it is held, if it ever changes.
    fn at(&self, base: Pose, t_ms: f64) -> (Pose, Option<f64>) {
        let Track {
            property,
            delay_ms,
            duration_ms,
            iterations,
            alternate,
            fill_forwards,
            fill_backwards,
            ..
        } = self.track;
        let (Some(first), Some(last)) = (self.held.first(), self.held.last()) else {
            return (base, None);
        };
        if duration_ms <= 0.0 {
            return (base, None);
        }
        let over = |pose: Pose| match property {
            Property::Transform => Pose {
                opacity: base.opacity,
                ..pose
            },
            Property::Opacity => Pose {
                opacity: pose.opacity,
                ..base
            },
        };
        let t = t_ms - delay_ms;
        if t < 0.0 {
            let pose = if fill_backwards { over(first.1) } else { base };
            return (pose, Some(-t));
        }
        let cycles = t / duration_ms;
        if let Some(count) = iterations.filter(|count| cycles >= *count) {
            if !fill_forwards {
                return (base, None);
            }
            // Where the last iteration stops.
            let backwards = alternate && (count.ceil() - 1.0) % 2.0 == 1.0;
            let part = count.fract();
            let part = if part == 0.0 { 1.0 } else { part };
            let end = if backwards { 1.0 - part } else { part };
            let pose = match end {
                1.0 => last.1,
                0.0 => first.1,
                end => self.held[self.index(end)].1,
            };
            return (over(pose), None);
        }
        let backwards = alternate && cycles.floor() % 2.0 == 1.0;
        let along = cycles.fract();
        let progress = if backwards { 1.0 - along } else { along };
        let at = self.index(progress);
        let next = if backwards {
            progress - self.held[at].0
        } else {
            self.held.get(at + 1).map_or(1.0, |next| next.0) - progress
        };
        (over(self.held[at].1), Some(next.max(0.0) * duration_ms))
    }

    fn index(&self, progress: f64) -> usize {
        // A hair later than the start still counts as the start.
        let after = |held: &(f64, Pose)| held.0 <= progress + 1e-9;
        self.held.partition_point(after).saturating_sub(1)
    }
}

/// What the program moves on top of what a named layer plays: made wider, and then moved.
#[derive(Clone, Copy, PartialEq)]
struct Moved {
    width: f64,
    shift: f64,
    place: [f64; 2],
}

const UNMOVED: Moved = Moved {
    width: 1.0,
    shift: 0.0,
    place: [0.0; 2],
};

impl Moved {
    /// On the way to `to`, at this share of it.
    fn toward(self, to: Self, share: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * share;
        Self {
            width: mix(self.width, to.width),
            shift: mix(self.shift, to.shift),
            place: [0, 1].map(|axis| mix(self.place[axis], to.place[axis])),
        }
    }
}

/// `transition: transform 0.2s ease-out`, as in the original's drawings.
const GLIDE_MS: f64 = 200.0;
const EASE_OUT: Easing = Easing::CubicBezier([0.0, 0.0, 0.58, 1.0]);

/// A layer the program can move.
struct Named {
    pivot: [f64; 2],
    to: Moved,
    seen: Moved,
    /// Where it comes from and since when, until it is there.
    glide: Option<(Moved, f64)>,
}

impl Named {
    /// Moves it, gliding from where it is seen if there is a `now`. Whether anything changed.
    fn go(&mut self, to: Moved, now: Option<f64>) -> bool {
        if self.to == to {
            return false;
        }
        self.to = to;
        self.glide = now.map(|now| (self.seen, now));
        if now.is_none() {
            self.seen = to;
        }
        true
    }

    /// Brings what is seen to this moment. Whether it still moves.
    fn advance(&mut self, now: f64) -> bool {
        let Some((from, since)) = self.glide else {
            return false;
        };
        let share = ((now - since) / GLIDE_MS).max(0.0);
        if share >= 1.0 {
            self.glide = None;
            self.seen = self.to;
            return false;
        }
        self.seen = from.toward(self.to, EASE_OUT.apply(share));
        true
    }
}

struct Node {
    source: Layer,
    picture: Option<Picture>,
    played: Vec<Played>,
    reach: f64,
    /// The largest scale of everything around it.
    around: f64,
    children: Vec<Node>,
}

/// A clip with its pictures at the size they are shown.
struct Drawing {
    root: Node,
    view_box: [f64; 4],
    /// Where the canvas goes in the window, in points from the top left corner.
    area: Rect,
    /// Which layers can be moved.
    named: HashMap<String, Named>,
    /// Whether it was ever drawn: before that there is nowhere to glide from.
    seen: bool,
    points_per_unit: f64,
    pixels_per_point: f64,
    /// The clock of its loops, in changes a second.
    ticks: f64,
    dir: PathBuf,
    tint: Vec<ColorMatrix>,
}

impl Drawing {
    fn new(
        clip: &Clip,
        dir: &Path,
        area: Rect,
        tint: &[ColorMatrix],
        scale: f64,
        ticks: f64,
    ) -> io::Result<Self> {
        let [_, _, w, h] = clip.view_box;
        // Keeps the proportions, as a browser does.
        let points_per_unit = (area.w / w).min(area.h / h);
        let clip = on_ticks_of(clip, ticks);
        let mut named = HashMap::new();
        let density = points_per_unit * scale;
        let making = Making {
            dir,
            tint,
            density,
            ticks,
        };
        let root = build(&clip.root, &making, 1.0, &mut named)?;
        Ok(Self {
            root,
            view_box: clip.view_box,
            area,
            named,
            seen: false,
            points_per_unit,
            pixels_per_point: scale,
            ticks,
            dir: dir.to_path_buf(),
            tint: tint.to_vec(),
        })
    }

    /// For a display of another scale: its pictures and steps are made again. One that can no
    /// longer be read keeps what it had.
    fn fit(&mut self, scale: f64) {
        if self.pixels_per_point == scale {
            return;
        }
        self.pixels_per_point = scale;
        let making = Making {
            dir: &self.dir,
            tint: &self.tint,
            density: self.points_per_unit * scale,
            ticks: self.ticks,
        };
        refit(&mut self.root, &making);
    }

    /// Lays it over the canvas; `place` takes points of the window to pixels. Returns how long
    /// it stays as it is.
    fn draw(&self, target: &mut Target, place: Affine, opacity: f64, t_ms: f64) -> Option<f64> {
        let [x, y, w, h] = self.view_box;
        let area = self.area;
        let left = area.x + (area.w - w * self.points_per_unit) / 2.0;
        let top = area.y + (area.h - h * self.points_per_unit) / 2.0;
        let stage = Affine::translate(-x, -y)
            .then(Affine::scale(self.points_per_unit, self.points_per_unit))
            .then(Affine::translate(left, top))
            .then(place);
        // Nothing is drawn outside its canvas, as in a browser.
        let corners = [
            [area.x, area.y],
            [area.x + area.w, area.y],
            [area.x, area.y + area.h],
            [area.x + area.w, area.y + area.h],
        ]
        .map(|corner| place.point(corner));
        let all = |axis: usize, pick: fn(f64, f64) -> f64| {
            corners.iter().map(|c| c[axis]).reduce(pick).unwrap_or(0.0)
        };
        let before = target.clip;
        target.clip = [
            before[0].max(all(0, f64::min).round() as i32),
            before[1].max(all(1, f64::min).round() as i32),
            before[2].min(all(0, f64::max).round() as i32),
            before[3].min(all(1, f64::max).round() as i32),
        ];
        let mut next = None;
        self.lay(&self.root, target, stage, opacity, t_ms, &mut next);
        target.clip = before;
        next
    }

    fn lay(
        &self,
        node: &Node,
        target: &mut Target,
        around: Affine,
        opacity: f64,
        t_ms: f64,
        next: &mut Option<f64>,
    ) {
        let mut pose = node.source.base;
        for played in &node.played {
            let (changed, held) = played.at(pose, t_ms);
            pose = changed;
            if let Some(held) = held {
                *next = Some(next.map_or(held, |next: f64| next.min(held)));
            }
        }
        let moved = (node.source.id.as_ref()).and_then(|id| self.named.get(id));
        let around = match moved {
            Some(Named { seen: moved, .. }) => Affine::scale(moved.width, 1.0)
                .then(Affine::translate(moved.shift, 0.0))
                .then(Affine::translate(moved.place[0], moved.place[1]))
                .then(around),
            None => around,
        };
        let turned = Affine::scale(pose.scale[0], pose.scale[1])
            .then(Affine::rotate(pose.rotate_deg))
            .about(node.source.origin);
        let place = turned
            .then(Affine::translate(pose.translate[0], pose.translate[1]))
            .then(around);
        let opacity = opacity * pose.opacity;
        if let (Some(picture), Some(image)) = (&node.picture, &node.source.image)
            && opacity > 0.0
        {
            let [x, y, w, h] = image.rect;
            let [across, down] = picture.size();
            let whole = Affine::scale(w / across, h / down)
                .then(Affine::translate(x, y))
                .then(place);
            draw(target, picture, whole, opacity);
        }
        for child in &node.children {
            self.lay(child, target, place, opacity, t_ms, next);
        }
    }

    fn turn_back(&mut self, mirror: &Option<Vec<(String, f64)>>) {
        for (id, named) in &mut self.named {
            let width = (mirror.iter().flatten()).find(|(own, _)| own == id);
            let (width, shift) = match width {
                Some((_, width)) => (-1.0, *width),
                None if named.to.width < 0.0 => (1.0, 0.0),
                None => continue,
            };
            let to = Moved {
                width,
                shift,
                ..named.to
            };
            named.go(to, None);
        }
    }
}

/// What every layer of a drawing is made with.
struct Making<'a> {
    dir: &'a Path,
    tint: &'a [ColorMatrix],
    /// Pixels per unit of the drawing.
    density: f64,
    ticks: f64,
}

fn read(source: &Layer, making: &Making, around: f64) -> io::Result<Option<Picture>> {
    let Some(image) = &source.image else {
        return Ok(None);
    };
    let most = around * largest_scale(source) * making.density;
    let [_, _, w, h] = image.rect;
    Picture::read(
        &making.dir.join(&image.file),
        if image.is_added() { &[] } else { making.tint },
        [w * most, h * most],
    )
    .map(Some)
}

fn play(source: &Layer, making: &Making, reach: f64, around: f64) -> Vec<Played> {
    let tolerance = VISIBLE_PIXELS / (making.density * around).max(1e-6);
    (source.tracks.iter())
        .map(|track| Played::new(track, making.ticks, reach, tolerance))
        .collect()
}

fn build(
    source: &Layer,
    making: &Making,
    around: f64,
    named: &mut HashMap<String, Named>,
) -> io::Result<Node> {
    if let Some(id) = &source.id {
        let still = Named {
            pivot: source.origin,
            to: UNMOVED,
            seen: UNMOVED,
            glide: None,
        };
        named.insert(id.clone(), still);
    }
    let inner = around * largest_scale(source);
    let children = (source.children.iter())
        .map(|child| build(child, making, inner, named))
        .collect::<io::Result<_>>()?;
    let reach = reach(source);
    Ok(Node {
        picture: read(source, making, around)?,
        played: play(source, making, reach, around),
        reach,
        around,
        children,
        source: Layer {
            children: Vec::new(),
            ..source.clone()
        },
    })
}

fn refit(node: &mut Node, making: &Making) {
    if let Ok(picture) = read(&node.source, making, node.around) {
        node.picture = picture;
    }
    node.played = play(&node.source, making, node.reach, node.around);
    for child in &mut node.children {
        refit(child, making);
    }
}

enum Clock {
    /// When the clip was at zero.
    Running {
        start: f64,
    },
    Stopped {
        at_ms: f64,
    },
}

/// Something that happens to the whole drawing, once.
struct Once {
    start: f64,
    lasts: f64,
}

impl Once {
    /// How far it is, from 0 to 1, while it lasts.
    fn progress(&self, now: f64) -> Option<f64> {
        let at = (now - self.start) / self.lasts;
        (at < 1.0).then(|| at.max(0.0))
    }
}

pub(super) struct Player {
    begun: Instant,
    drawing: Option<Drawing>,
    clock: Clock,
    /// The drawing before, while it fades out, the moment it stopped at, and since when.
    leaving: Option<(Drawing, f64, f64, Played)>,
    appearing: Option<(f64, Played)>,
    /// Turned around the middle of the window, with the layers turned back in their own width.
    mirror: Option<Vec<(String, f64)>>,
    turn: (f64, [f64; 2]),
    squash: Option<(Once, f64, [f64; 2])>,
    shake: Option<(Once, [f64; 2])>,
    confetti: Vec<Once>,
    /// How it comes onto a screen, since when, and where its feet are.
    arrival: Option<(Arrival, f64, [f64; 2])>,
    /// On a screen and not on the desktop, which have a pace each.
    on_screen: bool,
    visible_part: Option<[f64; 2]>,
    /// Applied to each picture as it is loaded.
    tint: Vec<ColorMatrix>,
}

/// While something moves smoothly, in milliseconds.
const FRAME_MS: f64 = 15.0;
/// Half a tick of the system's clock, which wakes the program that much too late on average: what
/// is drawn is what belongs in the middle until the next tick.
const AHEAD_MS: f64 = 8.0;

/// Wide and flat first, then a small bounce: the original's keyframes, at full strength.
const SQUASH: [(f64, [f64; 2]); 6] = [
    (0.0, [1.0, 1.0]),
    (0.1, [1.35, 0.45]),
    (0.35, [1.25, 0.6]),
    (0.65, [1.08, 0.88]),
    (0.85, [0.97, 1.04]),
    (1.0, [1.0, 1.0]),
];

/// When, how far sideways in points, and how far turned in degrees.
const SHAKE: [(f64, [f64; 2]); 7] = [
    (0.0, [0.0, 0.0]),
    (0.15, [-6.0, -3.0]),
    (0.3, [6.0, 3.0]),
    (0.45, [-5.0, -2.0]),
    (0.6, [5.0, 2.0]),
    (0.75, [-3.0, -1.0]),
    (1.0, [0.0, 0.0]),
];

/// Between the two keys around this moment.
fn between(keys: &[(f64, [f64; 2])], at: f64) -> [f64; 2] {
    let next = keys.partition_point(|key| key.0 <= at);
    let (Some(before), Some(after)) = (keys.get(next.max(1) - 1), keys.get(next)) else {
        return keys.last().map_or([0.0; 2], |last| last.1);
    };
    let share = (at - before.0) / (after.0 - before.0);
    [0, 1].map(|axis| before.1[axis] + (after.1[axis] - before.1[axis]) * share)
}

const BITS: usize = 18;
const FALL_MS: f64 = 1200.0;

impl Player {
    pub fn new() -> Self {
        Self {
            begun: Instant::now(),
            drawing: None,
            clock: Clock::Stopped { at_ms: 0.0 },
            leaving: None,
            appearing: None,
            mirror: None,
            turn: (0.0, [0.0; 2]),
            squash: None,
            shake: None,
            confetti: Vec::new(),
            arrival: None,
            on_screen: false,
            visible_part: None,
            tint: Vec::new(),
        }
    }

    fn now(&self) -> f64 {
        self.begun.elapsed().as_secs_f64() * 1000.0
    }

    /// Follows the pace of the screens from the next clip on.
    pub fn set_on_screen(&mut self) {
        self.on_screen = true;
    }

    /// Comes in after `delay` milliseconds; its feet are in points from the top left corner.
    pub fn arrive(&mut self, how: Arrival, feet: [f64; 2], delay: f64) {
        self.arrival = Some((how, self.now() + delay, feet));
    }

    /// Colours the pictures of the clips loaded from now on.
    pub fn set_tint(&mut self, steps: &[ColorMatrix]) {
        self.tint = steps.to_vec();
    }

    /// Replaces the clip and starts it from zero, keeping the paused state. `area` is where its
    /// canvas goes, and `change` how long it takes to appear. An error changes nothing.
    pub fn load(
        &mut self,
        clip: &Clip,
        dir: &Path,
        area: Rect,
        scale: f64,
        change: Fade,
    ) -> io::Result<()> {
        let pace = if self.on_screen {
            motion().screens
        } else {
            motion().pet
        };
        let ticks = pace.ticks();
        let mut drawing = Drawing::new(clip, dir, area, &self.tint, scale, ticks)?;
        drawing.turn_back(&self.mirror);
        let now = self.now();
        let stopped_at = match self.clock {
            Clock::Running { start } => Some(now - start),
            Clock::Stopped { .. } => None,
        };
        let old = self.drawing.replace(drawing);
        let change = if motion().fades {
            change
        } else {
            Fade::default()
        };
        let track =
            |ms, appears| fade(ms, appears).map(|track| Played::new(&track, ticks, 0.0, 1.0));
        self.leaving = (old.zip(stopped_at).zip(track(change.before, false)))
            .map(|((old, at), track)| (old, at, now, track));
        self.appearing =
            (track(change.after, true).filter(|_| stopped_at.is_some())).map(|track| (now, track));
        self.clock = match stopped_at {
            Some(_) => Clock::Running { start: now },
            None => Clock::Stopped { at_ms: 0.0 },
        };
        Ok(())
    }

    /// `scale` in pixels per point.
    pub fn fit(&mut self, scale: f64) {
        if let Some(drawing) = &mut self.drawing {
            drawing.fit(scale);
        }
        self.leaving = None;
    }

    /// Turns the drawing around the middle of the window, this one and the next ones. `turn_back`
    /// names layers, such as text, turned again inside the width given, so they read.
    pub fn set_mirrored(&mut self, turn_back: Option<Vec<(String, f64)>>) -> bool {
        if self.mirror == turn_back {
            return false;
        }
        self.mirror = turn_back;
        if let Some(drawing) = &mut self.drawing {
            drawing.turn_back(&self.mirror);
        }
        true
    }

    /// Turns the drawing clockwise by `degrees` around `pivot`, in points from the window's top
    /// left corner. Separate from the mirror.
    pub fn set_turn(&mut self, degrees: f64, pivot: [f64; 2]) -> bool {
        // Upright is upright around any point.
        let same = self.turn == (degrees, pivot) || (degrees == 0.0 && self.turn.0 == 0.0);
        self.turn = (degrees, pivot);
        !same
    }

    /// Squashes the drawing onto `pivot` and back, as much as `intensity`, 0 to 1, says.
    pub fn squash(&mut self, intensity: f64, pivot: [f64; 2]) {
        let once = Once {
            start: self.now(),
            lasts: (200.0 + 160.0 * intensity + 0.5).floor(),
        };
        self.squash = Some((once, intensity, pivot));
    }

    /// How long the squash under way lasts, in milliseconds.
    pub fn squashing(&self) -> Option<f64> {
        self.squash.as_ref().map(|(once, ..)| once.lasts)
    }

    pub fn end_squash(&mut self) {
        self.squash = None;
    }

    /// Wobbles the drawing around `pivot`, as for tests that failed.
    pub fn shake(&mut self, pivot: [f64; 2]) {
        let once = Once {
            start: self.now(),
            lasts: 600.0,
        };
        self.shake = Some((once, pivot));
    }

    /// Throws paper bits up from the middle of the window, as for tests that passed. They take
    /// themselves away.
    pub fn confetti(&mut self) {
        let now = self.now();
        let bits = (0..BITS).map(|bit| Once {
            start: now + (bit % 6) as f64 * 40.0,
            lasts: FALL_MS,
        });
        self.confetti = bits.collect();
    }

    pub fn is_celebrating(&self) -> bool {
        !self.confetti.is_empty()
    }

    pub fn is_shaking(&self) -> bool {
        self.shake.is_some()
    }

    pub fn is_fading(&self) -> bool {
        self.leaving.is_some()
    }

    pub fn set_visible_part(&mut self, part: Option<[f64; 2]>) -> bool {
        std::mem::replace(&mut self.visible_part, part) != part
    }

    /// Moves a named layer, in viewBox units, on top of whatever it is playing.
    pub fn set_offset(&mut self, id: &str, dx: f64, dy: f64) -> bool {
        self.glide(id, |named| Moved {
            place: [dx, dy],
            ..named.to
        })
    }

    /// Makes a named layer wider around its pivot and moves it.
    pub fn set_stretch(&mut self, id: &str, width: f64, dx: f64) -> bool {
        self.glide(id, |named| Moved {
            width,
            shift: 0.0,
            place: [named.pivot[0] * (1.0 - width) + dx, 0.0],
        })
    }

    /// From where it is seen now, so a cursor that goes on moving never makes the eyes jump. At
    /// once while the drawing stands still or was not seen yet.
    fn glide(&mut self, id: &str, to: impl Fn(&Named) -> Moved) -> bool {
        let now = self.now();
        let Some(drawing) = &mut self.drawing else {
            return false;
        };
        let glides = drawing.seen && matches!(self.clock, Clock::Running { .. });
        let named = drawing.named.get_mut(id);
        named.is_some_and(|named| named.go(to(named), glides.then_some(now)))
    }

    pub fn play(&mut self) {
        if let Clock::Stopped { at_ms } = self.clock {
            let start = self.now() - at_ms;
            self.clock = Clock::Running { start };
        }
    }

    /// Freezes the current moment.
    pub fn stop(&mut self) {
        if let Clock::Running { start } = self.clock {
            let at_ms = self.now() - start;
            self.hold(at_ms);
        }
    }

    /// Freezes this moment of the clip.
    pub fn hold(&mut self, at_ms: f64) {
        self.clock = Clock::Stopped { at_ms };
        self.leaving = None;
        self.appearing = None;
    }

    /// The first pixel of the first picture, for tests.
    pub fn first_pixel(&self) -> Option<[u8; 4]> {
        fn find(node: &Node) -> Option<[u8; 4]> {
            let own = node.picture.as_ref().map(Picture::first);
            own.or_else(|| node.children.iter().find_map(find))
        }
        find(&self.drawing.as_ref()?.root)
    }

    /// Takes points of the window to where the drawing goes, in points.
    pub fn place(&self, size: [f64; 2], now: f64) -> Affine {
        let mut place = match self.mirror {
            Some(_) => Affine::scale(-1.0, 1.0).about([size[0] / 2.0, 0.0]),
            None => Affine::IDENTITY,
        };
        if let Some((once, intensity, pivot)) = &self.squash
            && let Some(at) = once.progress(now)
        {
            let [x, y] = between(&SQUASH, at).map(|scale| 1.0 + (scale - 1.0) * intensity);
            place = place.then(Affine::scale(x, y).about(*pivot));
        }
        if let Some((once, pivot)) = &self.shake
            && let Some(at) = once.progress(now)
        {
            let [x, degrees] = between(&SHAKE, at);
            place = place
                .then(Affine::rotate(degrees).about(*pivot))
                .then(Affine::translate(x, 0.0));
        }
        place.then(Affine::rotate(self.turn.0).about(self.turn.1))
    }

    pub fn place_now(&self, size: [f64; 2]) -> Affine {
        self.place(size, self.now())
    }

    /// Draws this moment. Returns how long it stays as it is, in milliseconds, if it changes.
    pub fn draw(&mut self, canvas: &mut Canvas, size: [f64; 2], scale: f64) -> Option<f64> {
        canvas.clear();
        let [w, h] = canvas.size();
        self.draw_over(canvas, size, [0.0; 2], scale, [0, 0, w, h])
    }

    /// The same over what is there, `from` this point, and only inside `clip`: left, top, right
    /// and bottom in pixels.
    pub fn draw_over(
        &mut self,
        canvas: &mut Canvas,
        size: [f64; 2],
        from: [f64; 2],
        scale: f64,
        clip: [i32; 4],
    ) -> Option<f64> {
        let now = self.now() + AHEAD_MS;
        let over = |once: &Once| once.progress(now).is_none();
        if self.squash.as_ref().is_some_and(|(once, ..)| over(once)) {
            self.squash = None;
        }
        if self.shake.as_ref().is_some_and(|(once, _)| over(once)) {
            self.shake = None;
        }
        if self.confetti.iter().all(over) {
            self.confetti.clear();
        }
        let mut next: Option<f64> = None;
        let mut sooner = |held: Option<f64>| {
            if let Some(held) = held {
                next = Some(next.map_or(held, |next| next.min(held)));
            }
        };
        if self.squash.is_some() || self.shake.is_some() || !self.confetti.is_empty() {
            sooner(Some(FRAME_MS));
        }
        let mut place = self.place(size, now);
        let mut shows = 1.0;
        if let Some((how, start, feet)) = self.arrival {
            if let Some((comes, part)) = how.at(now, start, feet) {
                place = place.then(comes);
                shows = part;
                sooner(Some(moves::frame_time().as_secs_f64() * 1000.0));
            } else {
                self.arrival = None;
            }
        }
        let pixels =
            (place.then(Affine::translate(from[0], from[1]))).then(Affine::scale(scale, scale));
        let [w, h] = canvas.size();
        let mut clip = [
            clip[0].max(0),
            clip[1].max(0),
            clip[2].min(w),
            clip[3].min(h),
        ];
        if let Some([left, right]) = self.visible_part {
            clip[0] = clip[0].max((left * scale).round() as i32);
            clip[2] = clip[2].min((right.max(left) * scale).round() as i32);
        }
        let mut target = Target {
            pixels: canvas.pixels_mut(),
            width: w as usize,
            clip,
        };
        if let Some((old, at, since, track)) = &self.leaving {
            let (pose, held) = track.at(Pose::IDENTITY, now - since);
            if held.is_some() {
                old.draw(&mut target, pixels, pose.opacity, *at);
                sooner(held);
            } else {
                self.leaving = None;
            }
        }
        let mut opacity = shows;
        if let Some((since, track)) = &self.appearing {
            let (pose, held) = track.at(Pose::IDENTITY, now - since);
            opacity *= pose.opacity;
            sooner(held);
            if held.is_none() {
                self.appearing = None;
            }
        }
        if let Some(drawing) = &mut self.drawing {
            drawing.seen = true;
            for named in drawing.named.values_mut() {
                if named.advance(now) {
                    sooner(Some(FRAME_MS));
                }
            }
            let (at, running) = match self.clock {
                Clock::Running { start } => (now - start, true),
                Clock::Stopped { at_ms } => (at_ms, false),
            };
            let held = drawing.draw(&mut target, pixels, opacity, at);
            sooner(held.filter(|_| running));
        }
        for (bit, once) in self.confetti.iter().enumerate() {
            if now >= once.start
                && let Some(at) = once.progress(now)
            {
                throw(canvas, bit, at, size, scale);
            }
        }
        next
    }
}

/// One paper bit, part of its way down.
fn throw(canvas: &mut Canvas, bit: usize, at: f64, size: [f64; 2], scale: f64) {
    const SIDE: f64 = 7.0;
    let share = bit as f64 / BITS as f64;
    let side = if bit.is_multiple_of(2) { 1.0 } else { -1.0 };
    let across = side * (10 + (bit * 7) % 60) as f64;
    let small = 1.0 - 0.4 * at;
    let place = Affine::scale(small, small)
        .then(Affine::rotate(540.0 * at))
        .then(Affine::translate(
            size[0] * (0.3 + 0.4 * share) + across * at,
            size[1] * 0.34 + 90.0 * at,
        ))
        .then(Affine::scale(scale, scale));
    let [a, b, c, d, e, f] = place.0.map(|n| n as f32);
    let half = SIDE / 2.0;
    let path = round([-half, -half, SIDE, SIDE], 1.0)
        .and_then(|path| path.transform(tiny_skia::Transform::from_row(a, b, c, d, e, f)));
    if let Some(path) = path {
        canvas.fill(&path, hue((share * 7.0).fract()).alpha(1.0 - at));
    }
}

/// A bright colour, by its place around the colour wheel, 0 to 1.
fn hue(at: f64) -> Colour {
    let part = |shift: f64| {
        let from_peak = ((at + shift).fract() * 6.0 - 3.0).abs() - 1.0;
        ((0.35 + 0.65 * from_peak.clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    Colour(part(0.0), part(2.0 / 3.0), part(1.0 / 3.0), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anim::Key;

    fn track(iterations: Option<f64>, alternate: bool, fill_forwards: bool) -> Track {
        let key = |at, x| Key {
            at,
            pose: Pose {
                translate: [x, 0.0],
                ..Pose::IDENTITY
            },
            easing: Easing::Linear,
        };
        Track {
            property: Property::Transform,
            delay_ms: 500.0,
            duration_ms: 1000.0,
            iterations,
            alternate,
            fill_forwards,
            fill_backwards: false,
            keys: vec![key(0.0, 0.0), key(1.0, 12.0)],
        }
    }

    /// Follows a track by its own word on when it changes, against the clip's own sampling.
    fn follow(track: &Track, until: f64) -> Vec<f64> {
        let played = Played::new(track, anim::TICKS_PER_SECOND, 0.0, 0.05);
        let (mut at, mut seen) = (0.0, Vec::new());
        while at < until {
            let (pose, held) = played.at(Pose::IDENTITY, at + 0.001);
            let exact = anim::sample(track, &Pose::IDENTITY, at + 0.001);
            let off = (pose.translate[0] - exact.translate[0]).abs();
            assert!(off <= 1.01, "{at}: {pose:?} {exact:?}");
            seen.push(at);
            let Some(held) = held else { break };
            assert!(held > 0.0);
            at += held + 0.001;
        }
        seen
    }

    #[test]
    fn a_track_changes_at_its_rate_and_waits_in_between() {
        // One wait for the delay, then 60 poses in each second of a motion that ends, and 24
        // of a loop.
        assert_eq!(follow(&track(Some(1.0), false, true), 9000.0).len(), 62);
        assert_eq!(follow(&track(Some(2.0), true, true), 9000.0).len(), 122);
        assert!(follow(&track(None, true, false), 20_500.0).len() <= 482);
        let ticks = anim::TICKS_PER_SECOND;
        let still = Played::new(&track(Some(1.0), false, false), ticks, 0.0, 0.5);
        assert_eq!(still.at(Pose::IDENTITY, 1600.0), (Pose::IDENTITY, None));
        let back = Played::new(&track(Some(2.0), true, true), ticks, 0.0, 0.5);
        assert_eq!(back.at(Pose::IDENTITY, 9000.0).0.translate[0], 0.0);
        // During the delay, the first pose for one that fills backwards.
        let base = Pose {
            translate: [5.0, 0.0],
            ..Pose::IDENTITY
        };
        let mut filled = track(Some(1.0), false, false);
        assert_eq!(
            Played::new(&filled, ticks, 0.0, 0.5).at(base, 100.0).0,
            base
        );
        filled.fill_backwards = true;
        let (pose, held) = Played::new(&filled, ticks, 0.0, 0.5).at(base, 100.0);
        assert_eq!((pose.translate[0], held), (0.0, Some(400.0)));
    }

    #[test]
    fn a_moved_layer_glides_from_where_it_is_seen() {
        let at = |x| Moved {
            place: [x, 0.0],
            ..UNMOVED
        };
        let mut eyes = Named {
            pivot: [0.0; 2],
            to: UNMOVED,
            seen: UNMOVED,
            glide: None,
        };
        assert!(eyes.go(at(10.0), Some(1000.0)) && eyes.advance(1100.0));
        let half = eyes.seen.place[0];
        assert!(half > 5.0 && half < 10.0, "fast first: {half}");
        assert!(!eyes.go(at(10.0), Some(1100.0)), "it is on its way there");
        assert!(eyes.go(at(0.0), Some(1100.0)) && eyes.advance(1100.0));
        assert_eq!(eyes.seen.place[0], half, "no jump when it turns around");
        assert!(!eyes.advance(1300.0));
        assert!(eyes.seen == UNMOVED);
    }

    #[test]
    fn once_things_go_through_their_keys() {
        assert_eq!(between(&SQUASH, 0.0), [1.0, 1.0]);
        assert_eq!(between(&SQUASH, 0.1), [1.35, 0.45]);
        let [x, y] = between(&SQUASH, 0.05);
        assert!((x - 1.175).abs() < 1e-9 && (y - 0.725).abs() < 1e-9);
        assert_eq!(between(&SHAKE, 1.0), [0.0, 0.0]);
    }
}
