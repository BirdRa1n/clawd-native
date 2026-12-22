//! Turns CSS transform and animation text into clip poses and tracks.

use crate::css::{Declarations, Stylesheet, split_top_level};
use crate::dom::Element;
use anim::{Easing, Key, Pose, Property, Track};

/// Reference box for percentages and `fill-box`: x, y, width, height.
pub type Box4 = [f64; 4];

/// One step of a transform list. Shorthands and pivots are expanded into these.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Translate(f64, f64),
    Rotate(f64),
    Scale(f64, f64),
}

/// Whether the list reads translate, rotate, scale, like a pose.
fn in_order(steps: &[Step]) -> bool {
    steps.is_sorted_by_key(|step| step.rank())
}

impl Step {
    fn rank(self) -> u8 {
        match self {
            Step::Translate(..) => 0,
            Step::Rotate(_) => 1,
            Step::Scale(..) => 2,
        }
    }

    fn rest(self) -> Step {
        match self {
            Step::Translate(..) => Step::Translate(0.0, 0.0),
            Step::Rotate(_) => Step::Rotate(0.0),
            Step::Scale(..) => Step::Scale(1.0, 1.0),
        }
    }

    fn mix(self, other: Step, t: f64) -> Option<Step> {
        let lerp = |a: f64, b: f64| a + (b - a) * t;
        match (self, other) {
            (Step::Translate(x, y), Step::Translate(u, v)) => {
                Some(Step::Translate(lerp(x, u), lerp(y, v)))
            }
            (Step::Rotate(a), Step::Rotate(b)) => Some(Step::Rotate(lerp(a, b))),
            (Step::Scale(x, y), Step::Scale(u, v)) => Some(Step::Scale(lerp(x, u), lerp(y, v))),
            _ => None,
        }
    }
}

/// A transform list as a pose. `Err` explains what could not be represented.
pub fn parse_transform(text: &str, reference: Box4) -> Result<Pose, String> {
    to_pose(&parse_steps(text, reference)?)
}

fn to_pose(steps: &[Step]) -> Result<Pose, String> {
    let mut pose = Pose::IDENTITY;
    for step in steps {
        match *step {
            // The move happens inside the rotation and scale so far.
            Step::Translate(x, y) => {
                let (sin, cos) = pose.rotate_deg.to_radians().sin_cos();
                let (x, y) = (x * pose.scale[0], y * pose.scale[1]);
                pose.translate[0] += x * cos - y * sin;
                pose.translate[1] += x * sin + y * cos;
            }
            Step::Scale(x, y) => pose.scale = [pose.scale[0] * x, pose.scale[1] * y],
            Step::Rotate(angle) => {
                if angle != 0.0 && (pose.scale[0] - pose.scale[1]).abs() > 1e-9 {
                    return Err("rotation after uneven scale".into());
                }
                pose.rotate_deg += angle;
            }
        }
    }
    Ok(pose)
}

fn parse_steps(text: &str, reference: Box4) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    let mut rest = text.trim();
    if rest == "none" {
        return Ok(steps);
    }
    while !rest.is_empty() {
        let (name, after) = rest.split_once('(').ok_or("bad transform")?;
        let (arguments, after) = after.split_once(')').ok_or("bad transform")?;
        rest = after.trim_start_matches([',', ' ', '\n', '\t', '\r']);
        let name = name.trim();
        let words: Vec<&str> = arguments
            .split([',', ' ', '\n', '\t', '\r'])
            .filter(|word| !word.is_empty())
            .collect();
        let bad = || format!("bad value in `{name}`");
        let side = |i: usize, size: f64| match words.get(i) {
            Some(word) => length(word, size).ok_or_else(bad),
            None => Ok(0.0),
        };
        let number = |i: usize| {
            words
                .get(i)
                .and_then(|w| length_or_ratio(w))
                .ok_or_else(bad)
        };
        let (w, h) = (reference[2], reference[3]);
        match name {
            "translate" => steps.push(Step::Translate(side(0, w)?, side(1, h)?)),
            "translateX" => steps.push(Step::Translate(side(0, w)?, 0.0)),
            "translateY" => steps.push(Step::Translate(0.0, side(0, h)?)),
            "scale" => {
                let x = number(0)?;
                steps.push(Step::Scale(x, if words.len() > 1 { number(1)? } else { x }));
            }
            "scaleX" => steps.push(Step::Scale(number(0)?, 1.0)),
            "scaleY" => steps.push(Step::Scale(1.0, number(0)?)),
            "rotate" => {
                let turn = words.first().and_then(|w| angle(w)).ok_or_else(bad)?;
                if words.len() == 3 {
                    let (x, y) = (number(1)?, number(2)?);
                    steps.extend([
                        Step::Translate(x, y),
                        Step::Rotate(turn),
                        Step::Translate(-x, -y),
                    ]);
                } else {
                    steps.push(Step::Rotate(turn));
                }
            }
            "matrix" if words.len() == 6 => {
                let m: Option<Vec<f64>> = words.iter().map(|w| w.parse().ok()).collect();
                let m = m.ok_or_else(bad)?;
                let (a, b, c, d) = (m[0], m[1], m[2], m[3]);
                let scale_x = a.hypot(b);
                if scale_x == 0.0 || (a * c + b * d).abs() > 1e-6 * scale_x {
                    return Err("skewed matrix".into());
                }
                steps.extend([
                    Step::Translate(m[4], m[5]),
                    Step::Rotate(b.atan2(a).to_degrees()),
                    Step::Scale(scale_x, (a * d - b * c) / scale_x),
                ]);
            }
            _ => return Err(format!("unsupported transform `{name}`")),
        }
    }
    Ok(steps)
}

fn length(text: &str, percent_of: f64) -> Option<f64> {
    if let Some(percent) = text.strip_suffix('%') {
        return Some(percent.parse::<f64>().ok()? / 100.0 * percent_of);
    }
    text.strip_suffix("px").unwrap_or(text).parse().ok()
}

fn length_or_ratio(text: &str) -> Option<f64> {
    length(text, 1.0)
}

fn angle(text: &str) -> Option<f64> {
    for (unit, degrees) in [("deg", 1.0), ("grad", 0.9), ("turn", 360.0)] {
        if let Some(number) = text.strip_suffix(unit) {
            return Some(number.parse::<f64>().ok()? * degrees);
        }
    }
    if let Some(number) = text.strip_suffix("rad") {
        return Some(number.parse::<f64>().ok()?.to_degrees());
    }
    text.parse().ok()
}

pub fn parse_origin(
    text: Option<&str>,
    reference: Box4,
    fill_box: bool,
) -> Result<[f64; 2], String> {
    let [x, y, w, h] = reference;
    // `view-box` origins are plain user coordinates; `fill-box` ones start at the shape.
    let start = if fill_box { [x, y] } else { [0.0, 0.0] };
    let Some(text) = text else {
        return Ok(start);
    };
    let mut words: Vec<&str> = text.split_whitespace().collect();
    if words
        .first()
        .is_some_and(|word| matches!(*word, "top" | "bottom"))
        || words
            .get(1)
            .is_some_and(|word| matches!(*word, "left" | "right"))
    {
        words.resize(2, "center");
        words.swap(0, 1);
    }
    let part = |word: &str, size: f64| match word {
        "left" | "top" => Some(0.0),
        "center" => Some(size / 2.0),
        "right" | "bottom" => Some(size),
        other => length(other, size),
    };
    let first = words.first().copied().unwrap_or("center");
    let second = words.get(1).copied().unwrap_or("center");
    match (part(first, w), part(second, h)) {
        (Some(dx), Some(dy)) => Ok([start[0] + dx, start[1] + dy]),
        _ => Err(format!("unsupported transform-origin `{text}`")),
    }
}

struct Animation {
    name: String,
    duration_ms: f64,
    delay_ms: f64,
    easing: Result<Easing, String>,
    iterations: Option<f64>,
    direction: String,
    fill: String,
}

/// In milliseconds, a day at most: what is slower looks still.
fn time(text: &str) -> Option<f64> {
    const DAY: f64 = 86_400_000.0;
    let (number, unit) = match text.strip_suffix("ms") {
        Some(number) => (number, 1.0),
        None => (text.strip_suffix('s')?, 1000.0),
    };
    let number: f64 = number.parse().ok()?;
    (number.is_finite()).then(|| (number * unit).clamp(-DAY, DAY))
}

fn easing(text: &str) -> Option<Result<Easing, String>> {
    let curve = |points| Some(Ok(Easing::CubicBezier(points)));
    match text {
        "linear" => Some(Ok(Easing::Linear)),
        "ease" => curve([0.25, 0.1, 0.25, 1.0]),
        "ease-in" => curve([0.42, 0.0, 1.0, 1.0]),
        "ease-out" => curve([0.0, 0.0, 0.58, 1.0]),
        "ease-in-out" => curve([0.42, 0.0, 0.58, 1.0]),
        "step-end" => Some(Ok(Easing::StepEnd)),
        _ if is_one_step(text) => Some(Ok(Easing::StepEnd)),
        _ if text.starts_with("cubic-bezier(") => {
            let inner = text.strip_prefix("cubic-bezier(")?.strip_suffix(')')?;
            let points: Vec<f64> = inner
                .split(',')
                .filter_map(|n| n.trim().parse().ok())
                .collect();
            match <[f64; 4]>::try_from(points) {
                Ok(points)
                    if (0.0..=1.0).contains(&points[0]) && (0.0..=1.0).contains(&points[2]) =>
                {
                    curve(points)
                }
                _ => Some(Err(format!("bad easing `{text}`"))),
            }
        }
        _ if text == "step-start" || text.starts_with("steps(") => {
            Some(Err(format!("unsupported easing `{text}`")))
        }
        _ => None,
    }
}

/// `steps(1)`, whose jump is at the end unless it says otherwise.
fn is_one_step(text: &str) -> bool {
    let inner = (text.strip_prefix("steps(")).and_then(|rest| rest.strip_suffix(')'));
    let words = inner.map(|inner| inner.split(',').map(str::trim).collect::<Vec<_>>());
    matches!(words.as_deref(), Some(["1"] | ["1", "end" | "jump-end"]))
}

fn iterations(text: &str) -> Option<Option<f64>> {
    if text == "infinite" {
        return Some(None);
    }
    let count = text.parse::<f64>().ok()?;
    count.is_finite().then_some(Some(count))
}

fn animations(motion: &Declarations, warnings: &mut Vec<String>) -> Vec<Animation> {
    let mut list: Vec<Animation> = Vec::new();
    // Longhands wait until the number of animations is known: the names may come last.
    let mut longhands: Vec<(&str, Vec<&str>)> = Vec::new();
    for (property, value) in motion
        .iter()
        .filter(|(name, _)| name.starts_with("animation"))
    {
        let items = split_top_level(value, ',');
        if items.is_empty() {
            warnings.push(format!("empty `{property}`"));
        } else if property == "animation" {
            list = items.iter().map(|item| shorthand(item, warnings)).collect();
            longhands.clear();
        } else {
            longhands.push((property, items));
        }
    }
    if let Some((_, names)) = longhands.iter().rfind(|(p, _)| *p == "animation-name") {
        list.resize_with(names.len(), || shorthand("", &mut Vec::new()));
    }
    for (property, items) in longhands {
        for (animation, item) in list.iter_mut().zip(items.iter().cycle()) {
            if !animation.set(property, item) {
                warnings.push(format!("unsupported `{property}: {item}`"));
            }
        }
    }
    list.retain(|animation| animation.name != "none" && !animation.name.is_empty());
    list
}

impl Animation {
    /// Applies one longhand. `false` when the property or value is not understood.
    fn set(&mut self, property: &str, item: &str) -> bool {
        fn store<T>(target: &mut T, value: Option<T>) -> bool {
            value.map(|value| *target = value).is_some()
        }
        match property {
            "animation-name" => store(&mut self.name, Some(item.to_string())),
            "animation-duration" => store(&mut self.duration_ms, time(item)),
            "animation-delay" => store(&mut self.delay_ms, time(item)),
            "animation-timing-function" => store(&mut self.easing, easing(item)),
            "animation-iteration-count" => store(&mut self.iterations, iterations(item)),
            "animation-direction" => store(&mut self.direction, Some(item.to_string())),
            "animation-fill-mode" => store(&mut self.fill, Some(item.to_string())),
            _ => false,
        }
    }
}

fn shorthand(text: &str, warnings: &mut Vec<String>) -> Animation {
    let mut animation = Animation {
        name: String::new(),
        duration_ms: 0.0,
        delay_ms: 0.0,
        easing: easing("ease").unwrap(),
        iterations: Some(1.0),
        direction: "normal".into(),
        fill: "none".into(),
    };
    let mut times = 0;
    for word in split_top_level(text, ' ') {
        if let Some(t) = time(word) {
            if times == 0 {
                animation.duration_ms = t;
            } else {
                animation.delay_ms = t;
            }
            times += 1;
        } else if let Some(e) = easing(word) {
            animation.easing = e;
        } else if let Some(n) = iterations(word) {
            animation.iterations = n;
        } else if matches!(
            word,
            "normal" | "reverse" | "alternate" | "alternate-reverse"
        ) {
            animation.direction = word.into();
        } else if matches!(word, "forwards" | "backwards" | "both") {
            animation.fill = word.into();
        } else if word == "paused" {
            warnings.push("unsupported paused animation".into());
        } else if word != "running" && word != "none" {
            animation.name = word.into();
        }
    }
    animation
}

pub fn tracks(
    element: &Element,
    sheet: &Stylesheet,
    base: &Pose,
    reference: Box4,
    warnings: &mut Vec<String>,
) -> Vec<Track> {
    let mut tracks = Vec::new();
    for animation in animations(&element.motion, warnings) {
        let Some(keys) = sheet.keyframes.get(&animation.name) else {
            warnings.push(format!("missing @keyframes `{}`", animation.name));
            continue;
        };
        if animation.duration_ms <= 0.0 {
            continue;
        }
        if animation.direction.contains("reverse") {
            warnings.push(format!("unsupported direction `{}`", animation.direction));
            continue;
        }
        for property in [Property::Transform, Property::Opacity] {
            let shown = crate::opacity(element);
            let rest = (base, shown);
            let keys = match property_keys(keys, property, &animation, rest, reference, warnings) {
                Ok(keys) if keys.is_empty() => continue,
                Ok(keys) => keys,
                Err(reason) => {
                    warnings.push(format!("{reason} in @keyframes `{}`", animation.name));
                    continue;
                }
            };
            tracks.push(Track {
                property,
                delay_ms: animation.delay_ms,
                duration_ms: animation.duration_ms,
                iterations: animation.iterations,
                alternate: animation.direction == "alternate",
                fill_forwards: matches!(animation.fill.as_str(), "forwards" | "both"),
                fill_backwards: matches!(animation.fill.as_str(), "backwards" | "both"),
                keys,
            });
        }
        let mut others: Vec<&str> = keys
            .iter()
            .flat_map(|(_, declarations)| declarations)
            .map(|(name, _)| name.as_str())
            .filter(|name| {
                !matches!(
                    *name,
                    "transform" | "opacity" | "visibility" | "animation-timing-function"
                )
            })
            .collect();
        others.sort_unstable();
        others.dedup();
        for name in others {
            warnings.push(format!(
                "unsupported property `{name}` in @keyframes `{}`",
                animation.name
            ));
        }
    }
    tracks
}

fn property_keys(
    source: &[(f64, Declarations)],
    property: Property,
    animation: &Animation,
    // At rest, and its opacity whenever it is visible.
    (base, shown): (&Pose, f64),
    reference: Box4,
    warnings: &mut Vec<String>,
) -> Result<Vec<Key>, String> {
    let rest = vec![
        Step::Translate(base.translate[0], base.translate[1]),
        Step::Rotate(base.rotate_deg),
        Step::Scale(base.scale[0], base.scale[1]),
    ];
    let mut keys = Vec::new();
    let mut lists = Vec::new();
    let mut uses = (false, false);
    for (at, declarations) in source {
        let mut pose = *base;
        let mut steps = None;
        let mut own = false;
        let mut ease = animation.easing.clone();
        for (name, value) in declarations {
            match (property, name.as_str()) {
                (Property::Transform, "transform") => {
                    let parsed = parse_steps(value, reference)?;
                    pose = Pose {
                        opacity: base.opacity,
                        ..to_pose(&parsed)?
                    };
                    steps = Some(parsed);
                    own = true;
                }
                (Property::Opacity, "opacity") => {
                    pose.opacity = length_or_ratio(value).ok_or("bad opacity")?.clamp(0.0, 1.0);
                    uses.0 = true;
                    own = true;
                }
                (Property::Opacity, "visibility") => {
                    pose.opacity = if value == "visible" { shown } else { 0.0 };
                    uses.1 = true;
                    own = true;
                }
                (_, "animation-timing-function") => {
                    ease = easing(value).unwrap_or_else(|| Err(format!("bad easing `{value}`")));
                }
                _ => {}
            }
        }
        if own {
            keys.push(Key {
                at: *at,
                pose,
                easing: ease?,
            });
            lists.push(steps.unwrap_or_default());
        }
    }
    if uses.0 && uses.1 {
        return Err("opacity and visibility together".into());
    }
    if uses.1 && keys.iter().any(|key| key.easing != Easing::StepEnd) {
        // Visibility never fades: it is visible whenever either side is.
        return Err("visibility without step-end".into());
    }
    if let Some(first) = keys.first().copied() {
        let easing = animation.easing.clone()?;
        // A missing first or last key is the element at rest.
        let resting = if *base
            == (Pose {
                opacity: base.opacity,
                ..Pose::IDENTITY
            }) {
            Vec::new()
        } else {
            rest
        };
        if first.at > 0.0 {
            keys.insert(
                0,
                Key {
                    at: 0.0,
                    pose: *base,
                    easing,
                },
            );
            lists.insert(0, resting.clone());
        }
        if keys.last().is_some_and(|last| last.at < 1.0) {
            keys.push(Key {
                at: 1.0,
                pose: *base,
                easing,
            });
            lists.push(resting);
        }
    }
    if property == Property::Transform {
        return subdivide(&keys, &lists, warnings);
    }
    Ok(keys)
}

/// CSS blends transform lists step by step, the player blends whole poses. Where the two
/// paths drift apart, adds keys along the CSS path.
fn subdivide(
    keys: &[Key],
    lists: &[Vec<Step>],
    warnings: &mut Vec<String>,
) -> Result<Vec<Key>, String> {
    const TOLERANCE: f64 = 0.02; // viewBox units or degrees
    let mut out = Vec::new();
    for i in 0..keys.len() {
        out.push(keys[i]);
        let Some(next) = keys
            .get(i + 1)
            .filter(|_| keys[i].easing != Easing::StepEnd)
        else {
            continue;
        };
        let at_rest = |list: &[Step]| list.iter().map(|step| step.rest()).collect::<Vec<_>>();
        let (from, to) = match (&lists[i][..], &lists[i + 1][..]) {
            ([], to) => (at_rest(to), to.to_vec()),
            (from, []) => (from.to_vec(), at_rest(from)),
            (from, to) => (from.to_vec(), to.to_vec()),
        };
        let path = |t: f64| -> Option<Result<Pose, String>> {
            if from.len() != to.len() {
                return None;
            }
            let steps: Option<Vec<Step>> =
                from.iter().zip(&to).map(|(a, b)| a.mix(*b, t)).collect();
            Some(to_pose(&steps?))
        };
        if path(0.5).is_none() {
            // CSS blends the shared start of the lists, then decomposed matrices. That equals
            // blending poses unless the order differs or the turn is not the short way round.
            let same_start = from
                .first()
                .zip(to.first())
                .is_some_and(|(a, b)| a.rank() == b.rank());
            let turn = (keys[i].pose.rotate_deg - next.pose.rotate_deg).abs();
            if turn > 180.0 || same_start && !(in_order(&from) && in_order(&to)) {
                warnings.push("approximated blend between different transform lists".into());
            }
            continue;
        }
        let (a, b) = (keys[i].pose, next.pose);
        // At least every 15 degrees, so whole turns are not mistaken for standing still.
        let turn = (a.rotate_deg - b.rotate_deg).abs();
        let pieces = (turn / 15.0).ceil().clamp(12.0, 240.0) as usize;
        let mut drift = 0.0_f64;
        for piece in 1..pieces {
            let t = piece as f64 / pieces as f64;
            let pose = path(t).expect("same shape as the middle")?;
            for axis in 0..2 {
                let straight = a.translate[axis] + (b.translate[axis] - a.translate[axis]) * t;
                drift = drift.max((pose.translate[axis] - straight).abs());
            }
        }
        if drift <= TOLERANCE {
            continue;
        }
        let ease = Track {
            property: Property::Opacity,
            delay_ms: 0.0,
            duration_ms: 1.0,
            iterations: None,
            alternate: false,
            fill_forwards: false,
            fill_backwards: false,
            keys: vec![
                Key {
                    at: 0.0,
                    pose: Pose {
                        opacity: 0.0,
                        ..Pose::IDENTITY
                    },
                    easing: keys[i].easing,
                },
                Key {
                    at: 1.0,
                    pose: Pose::IDENTITY,
                    easing: Easing::Linear,
                },
            ],
        };
        out.last_mut().unwrap().easing = Easing::Linear;
        for piece in 1..pieces {
            let t = piece as f64 / pieces as f64;
            let eased = anim::sample(&ease, &Pose::IDENTITY, t).opacity;
            let pose = path(eased).expect("same shape as the middle")?;
            out.push(Key {
                at: keys[i].at + (next.at - keys[i].at) * t,
                pose: Pose {
                    opacity: a.opacity,
                    ..pose
                },
                easing: Easing::Linear,
            });
        }
    }
    Ok(out)
}
