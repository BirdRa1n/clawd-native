//! Where the eyes look. Same rule as upstream's `src/tick.js`.

/// Screen distance, in points, at which the eyes reach their full offset.
const FULL_OFFSET_DISTANCE: f64 = 300.0;

/// Eye offset in viewBox units, in half-unit steps, for a cursor and eye centre in points.
pub fn eye_offset(cursor: [f64; 2], eye_center: [f64; 2], max_offset: f64) -> [f64; 2] {
    let (x, y) = (cursor[0] - eye_center[0], cursor[1] - eye_center[1]);
    let distance = x.hypot(y);
    if distance <= 1.0 {
        return [0.0, 0.0];
    }
    let reach = max_offset * (distance / FULL_OFFSET_DISTANCE).min(1.0);
    let part = |side: f64, limit: f64| {
        let limit = max_offset * limit;
        let stepped = (side / distance * reach * 2.0).round() / 2.0;
        // Adding zero turns -0.0 into 0.0, so equal positions compare equal.
        stepped.clamp(-limit, limit) + 0.0
    };
    [part(x, 0.85), part(y, 0.5)]
}

/// The body leans a little towards where the eyes look.
pub fn body_offset(eyes: [f64; 2], body_scale: f64) -> [f64; 2] {
    eyes.map(|side| side * body_scale)
}

/// What the shadow does when the body leans sideways by `body` units: its width, and how far it
/// moves.
pub fn shadow(body: f64, stretch: f64, shift: f64) -> (f64, f64) {
    (1.0 + body.abs() * stretch, body * shift)
}
