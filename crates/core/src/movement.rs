//! The paths the pet's window follows, as functions of time in milliseconds. Positions are the top
//! left corner of the window in points, with y growing downwards.
//!
//! Follows `animateWindowX` and `animateWindowParabola` in `src/mini.js` and the walk in
//! `src/roam.js` of clawd-on-desk.

/// Height of a jump's arc, in points.
pub const JUMP_HEIGHT: f64 = 40.0;
/// How long a jump lasts.
pub const JUMP_MS: f64 = 350.0;

/// One movement from a place to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Path {
    from: [f64; 2],
    to: [f64; 2],
    start_ms: f64,
    duration_ms: f64,
    arc: f64,
}

impl Path {
    /// Eases out with `t * (2 - t)`.
    pub fn slide(from: [f64; 2], to: [f64; 2], start_ms: f64, duration_ms: f64) -> Self {
        Self::new(from, to, start_ms, duration_ms, 0.0)
    }

    /// A slide with an arc of 40 points, in 350 ms.
    pub fn jump(from: [f64; 2], to: [f64; 2], start_ms: f64) -> Self {
        Self::new(from, to, start_ms, JUMP_MS, JUMP_HEIGHT)
    }

    /// A slide at `points_per_s` that lasts at least `min_ms`.
    pub fn walk(
        from: [f64; 2],
        to: [f64; 2],
        start_ms: f64,
        points_per_s: f64,
        min_ms: f64,
    ) -> Self {
        let distance = (to[0] - from[0]).hypot(to[1] - from[1]);
        let duration_ms = (distance / points_per_s * 1000.0).max(min_ms);
        Self::new(from, to, start_ms, duration_ms, 0.0)
    }

    fn new(from: [f64; 2], to: [f64; 2], start_ms: f64, duration_ms: f64, arc: f64) -> Self {
        let finite = |p: [f64; 2]| p[0].is_finite() && p[1].is_finite();
        let to = if finite(to) { to } else { from };
        let duration_ms = if duration_ms.is_finite() {
            duration_ms.max(0.0)
        } else {
            0.0
        };
        Self {
            from,
            to,
            start_ms,
            duration_ms,
            arc,
        }
    }

    pub fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    pub fn end(&self) -> [f64; 2] {
        self.to
    }

    /// Where the window is. Before the start it is at the start, after the end at the end.
    pub fn at(&self, now_ms: f64) -> [f64; 2] {
        if self.duration_ms <= 0.0 || now_ms >= self.start_ms + self.duration_ms {
            return self.to;
        }
        let t = ((now_ms - self.start_ms) / self.duration_ms).clamp(0.0, 1.0);
        let eased = t * (2.0 - t);
        let lift = 4.0 * self.arc * t * (1.0 - t);
        [
            self.from[0] + (self.to[0] - self.from[0]) * eased,
            self.from[1] + (self.to[1] - self.from[1]) * eased - lift,
        ]
    }

    pub fn is_done(&self, now_ms: f64) -> bool {
        now_ms >= self.start_ms + self.duration_ms
    }
}

/// Follows one path at a time.
#[derive(Clone, Debug)]
pub struct Mover {
    at: [f64; 2],
    path: Option<Path>,
}

impl Mover {
    pub fn new(at: [f64; 2]) -> Self {
        Self { at, path: None }
    }

    pub fn is_moving(&self) -> bool {
        self.path.is_some()
    }

    /// Where the window is, or would be, at that time.
    pub fn position(&self, now_ms: f64) -> [f64; 2] {
        self.path.map_or(self.at, |path| path.at(now_ms))
    }

    /// Starts a path from where the window is now, which ends any other.
    pub fn go(&mut self, path: impl FnOnce([f64; 2], f64) -> Path, now_ms: f64) {
        let from = self.position(now_ms);
        let path = path(from, now_ms);
        self.at = from;
        self.path = (path.end() != from || path.arc != 0.0).then_some(path);
        if path.duration_ms <= 0.0 {
            self.at = path.end();
            self.path = None;
        }
    }

    /// The place for this frame, or `None` when standing still. The last frame is exactly the end.
    pub fn frame(&mut self, now_ms: f64) -> Option<[f64; 2]> {
        let path = self.path?;
        let at = path.at(now_ms);
        self.at = at;
        if path.is_done(now_ms) {
            self.path = None;
        }
        Some(at)
    }

    /// Ends the path where it is now.
    pub fn stop(&mut self, now_ms: f64) -> [f64; 2] {
        self.at = self.position(now_ms);
        self.path = None;
        self.at
    }

    /// Puts the window somewhere at once, for a drag or a display change.
    pub fn place(&mut self, at: [f64; 2]) {
        self.at = at;
        self.path = None;
    }
}
