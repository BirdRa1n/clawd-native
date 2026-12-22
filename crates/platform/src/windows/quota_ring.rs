//! The quota coins beside the pet: one or two rings, and a number next to them.
//!
//! It never takes focus. Only a ring that is almost used up moves: it breathes, a few times a
//! second.

use super::canvas::{Canvas, Colour, arc, circle, dashed, line, round_line};
use super::hud::button_panel;
use super::main_loop::{FrameClock, MainThreadMarker};
use super::panel::reduce_motion;
use super::scale::text_scale;
use super::text::{self, DT_CENTER, DT_RIGHT, Font, ONE_LINE, REGULAR, SEMIBOLD, fitting};
use super::tooltip::Hints;
use super::window::Panel;
use crate::motion;
use crate::{Rect, RingArc, RingCoin, RingPaint};
use std::cell::{OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

/// The original's measures, for a coin of 26 points.
const COIN: f64 = 26.0;
const GAP: f64 = 10.0;
const PAD: f64 = 6.0;
const READOUT: f64 = 44.0;
const READOUT_GAP: f64 = 6.0;
/// Radius and thickness, the outer ring first.
const RINGS: [(f64, f64); 2] = [(11.0, 3.0), (6.8, 2.6)];
/// What is left in the middle, with one ring and with two.
const PLATES: [f64; 2] = [7.9, 5.3];
/// A breath is slow: this many pictures of it are enough.
const BREATH: Duration = Duration::from_millis(125);

struct Shared {
    panel: Panel,
    /// The coins, and whether they are at the pet's left.
    shown: RefCell<(Vec<RingCoin>, bool)>,
    /// Runs only while a ring breathes in sight.
    clock: OnceCell<FrameClock>,
    begun: Instant,
}

fn colour(([r, g, b], alpha): RingPaint, fade: f64) -> Colour {
    Colour(r, g, b, alpha * fade)
}

/// From whole to half and back every two seconds.
fn breath(seconds: f64) -> f64 {
    0.75 + 0.25 * (std::f64::consts::PI * seconds).cos()
}

impl Shared {
    fn breathes(&self) -> bool {
        let (coins, _) = &*self.shown.borrow();
        (coins.iter()).any(|coin| coin.arcs.iter().any(|arc| arc.breathes))
    }

    fn draw(&self) {
        if let Some(canvas) = self.picture() {
            self.panel.present(&canvas);
        }
    }

    fn picture(&self) -> Option<Canvas> {
        let mut canvas = Canvas::new(self.panel.pixels())?;
        let (coins, left) = &*self.shown.borrow();
        let scale = text_scale() * self.panel.scale();
        let breath = breath(self.begun.elapsed().as_secs_f64());
        for (index, coin) in coins.iter().enumerate() {
            let top = (PAD + index as f64 * (COIN + GAP)) * scale;
            draw_coin(&mut canvas, coin, *left, top, scale, breath);
        }
        Some(canvas)
    }

    /// The clock runs only when there is something to move.
    fn wind(&self) {
        let Some(clock) = self.clock.get() else {
            return;
        };
        if self.panel.is_visible() && self.breathes() {
            clock.start();
        } else {
            clock.stop();
        }
    }
}

fn draw_coin(canvas: &mut Canvas, coin: &RingCoin, left: bool, top: f64, scale: f64, breath: f64) {
    let fade = if coin.faded { 0.72 } else { 1.0 };
    let width = f64::from(canvas.size()[0]);
    let side = COIN * scale;
    let x = if left {
        width - PAD * scale - side
    } else {
        PAD * scale
    };
    let centre = [x + side / 2.0, top + side / 2.0];
    for (ring, (radius, thickness)) in coin.arcs.iter().zip(RINGS) {
        let (radius, thickness) = (radius * scale, thickness * scale);
        draw_ring(canvas, ring, centre, radius, thickness, fade, breath);
    }
    let plate = PLATES[usize::from(coin.arcs.len() > 1)] * scale;
    if let Some(path) = circle(centre, plate) {
        canvas.fill(&path, colour(([246, 246, 248], 0.92), fade));
    }
    let around = [centre[0] - side / 2.0, centre[1] - side / 2.0, side, side];
    let font = Font::new(plate * 1.15, SEMIBOLD);
    let how = ONE_LINE | DT_CENTER;
    canvas.text(&coin.mark, font, around, how, Colour(39, 39, 42, fade));

    let room = READOUT * scale;
    let mut lines = vec![
        (coin.number.clone(), Font::new(11.0 * scale, SEMIBOLD), fade),
        (
            coin.note.clone(),
            Font::new(8.5 * scale, REGULAR),
            0.74 * fade,
        ),
    ];
    if let Some(foot) = &coin.foot {
        let font = Font::new(6.5 * scale, REGULAR);
        lines.push((fitting(foot, font, room), font, 0.6 * fade));
    }
    // The room a line takes, tighter than the font's own.
    let tall = |font: Font| text::line_height(font) * 0.86;
    let total: f64 = lines.iter().map(|(_, font, _)| tall(*font)).sum();
    let mut y = top + (side - total) / 2.0;
    let gap = (PAD + COIN + READOUT_GAP) * scale;
    for (words, font, alpha) in &lines {
        // A little more than its share, so that nothing is cut off.
        let height = text::line_height(*font);
        let (x, w, how) = if left {
            (0.0, width - gap, ONE_LINE | DT_RIGHT)
        } else {
            (gap, width - gap, ONE_LINE)
        };
        // A dark edge keeps the letters readable over any desktop.
        let step = scale.max(1.0);
        let halo = Colour(0, 0, 0, 0.34 * alpha);
        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, 1), (1, 1), (0, 2)] {
            let (dx, dy) = (f64::from(dx) * step, f64::from(dy) * step);
            canvas.text(words, *font, [x + dx, y + dy, w, height], how, halo);
        }
        let ink = Colour(255, 255, 255, *alpha);
        canvas.text(words, *font, [x, y, w, height], how, ink);
        y += tall(*font);
    }
}

fn draw_ring(
    canvas: &mut Canvas,
    ring: &RingArc,
    centre: [f64; 2],
    radius: f64,
    thickness: f64,
    fade: f64,
    breath: f64,
) {
    let stroke = if ring.dashed {
        dashed(thickness, 1.5, 2.0)
    } else {
        line(thickness)
    };
    if let Some(bed) = arc(centre, radius, 1.0) {
        canvas.stroke(&bed, colour(ring.bed, fade), &stroke);
    }
    if let Some((share, paint)) = ring.fill.filter(|(share, _)| *share > 0.0)
        && let Some(path) = arc(centre, radius, share.min(1.0))
    {
        let fade = if ring.breathes { fade * breath } else { fade };
        canvas.stroke(&path, colour(paint, fade), &round_line(thickness));
    }
}

pub struct QuotaRing {
    shared: Rc<Shared>,
    hints: Hints,
    hint: RefCell<String>,
}

impl QuotaRing {
    /// Made hidden.
    pub fn new(mtm: MainThreadMarker, on_click: impl Fn() + 'static) -> Self {
        let shared = Rc::new(Shared {
            panel: button_panel(mtm, on_click),
            shown: RefCell::default(),
            clock: OnceCell::new(),
            begun: Instant::now(),
        });
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let clock = FrameClock::new(BREATH, move || {
            if let Some(shared) = own.upgrade() {
                shared.draw();
            }
        });
        let _ = shared.clock.set(clock);
        Self {
            hints: Hints::new(shared.panel.hwnd()),
            shared,
            hint: RefCell::default(),
        }
    }

    /// `left` says the coins stand at the pet's left, with the numbers away from it.
    pub fn show(&self, coins: &[RingCoin], frame: Rect, left: bool, tooltip: &str) {
        let mut coins = coins.to_vec();
        if reduce_motion() || !motion().rings {
            let arcs = coins.iter_mut().flat_map(|coin| &mut coin.arcs);
            arcs.for_each(|arc| arc.breathes = false);
        }
        let resized = self.shared.panel.set_frame(frame);
        let new = (coins, left);
        if resized || *self.shared.shown.borrow() != new {
            self.shared.shown.replace(new);
            self.shared.draw();
        }
        if resized || *self.hint.borrow() != tooltip {
            self.hint.replace(tooltip.to_owned());
            self.hints.clear_places();
            let [w, h] = self.shared.panel.pixels();
            self.hints.add_place([0, 0, w, h], tooltip);
        }
        self.shared.panel.show();
        self.shared.wind();
    }

    pub fn hide(&self) {
        self.shared.panel.hide();
        self.shared.wind();
    }

    pub fn set_on_top(&self, on_top: bool) {
        self.shared.panel.set_on_top(on_top);
    }

    pub fn is_visible(&self) -> bool {
        self.shared.panel.is_visible()
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.shared.panel.hwnd() as isize
    }

    /// The colour at this point, for tests: red, green, blue and opacity.
    pub fn shown(&self, [x, y]: [f64; 2]) -> [u8; 4] {
        let scale = self.shared.panel.scale();
        let canvas = self.shared.picture().expect("a size");
        let (x, y) = ((x * scale) as usize, (y * scale) as usize);
        let at = (y * canvas.size()[0] as usize + x) * 4;
        let [b, g, r, a] = [0, 1, 2, 3].map(|n| canvas.bytes()[at + n]);
        [r, g, b, a]
    }

    /// Whether something moves, for tests.
    pub fn is_moving(&self) -> bool {
        self.shared.clock.get().is_some_and(FrameClock::is_running)
    }
}
