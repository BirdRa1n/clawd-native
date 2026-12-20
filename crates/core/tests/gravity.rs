//! The cases come from `tools/record-gravity.cjs`: the original must agree with us.

use clawd_core::{
    DragSamples, Fall, FallStep, Motion, Wall, Walls, advance_throw, measure_release_velocity,
    spin_rotation, spin_turn_ms, throw_velocity,
};
use serde_json::{Value, json};

const CLOSE: f64 = 1e-9;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/gravity_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn n(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= CLOSE * a.abs().max(b.abs()).max(1.0)
}

/// The floor and the walls the original finds with its rest clamp, which here keeps the window
/// inside the work area.
fn area(work: &Value, size: &Value, start: [f64; 2]) -> (f64, Walls) {
    let [x, y, w, h] = ["x", "y", "width", "height"].map(|k| n(&work[k]));
    let [pw, ph] = ["width", "height"].map(|k| n(&size[k]));
    let rest = |px: f64, py: f64| {
        let px = px.max(x).min(x + w - pw);
        let py = py.max(y).min(y + h - ph);
        [px, py]
    };
    let round = |v: f64| (v + 0.5).floor();
    let floor = round(rest(start[0], y + h * 2.0 + ph)[1]);
    let walls = Walls {
        min_x: round(rest(x - w - pw, start[1])[0]),
        max_x: round(rest(x + w * 2.0 + pw, start[1])[0]),
        min_y: round(rest(start[0], y - h - ph)[1]),
    };
    (floor, walls)
}

/// What the original reported, frame by frame, in its own words.
fn replay(case: &Value, work: &Value, size: &Value) -> (bool, Vec<Value>) {
    let start = [n(&case["start"]["x"]), n(&case["start"]["y"])];
    let velocity = case["velocity"]
        .as_object()
        .map(|v| [n(&v["x"]), n(&v["y"])]);
    let (floor, walls) = area(work, size, start);
    let delays: Vec<f64> = case["delays"].as_array().unwrap().iter().map(n).collect();
    let name = case["name"].as_str().unwrap();
    let mut clock = 1000.0;
    let fall = match velocity {
        Some(velocity) => Fall::throw(start, velocity, floor, Some(walls), clock),
        None => Fall::drop(start, floor, clock),
    };
    let Some(mut fall) = fall else {
        return (false, Vec::new());
    };
    let mut out = Vec::new();
    let stop = |fall: &mut Fall, clock: f64, out: &mut Vec<Value>| {
        if let Some(degrees) = fall.stop() {
            out.push(json!({ "t": clock, "rotation": degrees }));
        }
        out.push(json!({ "t": clock, "end": null }));
    };
    for frame in 0.. {
        if name == "display_changed" && frame == 8 {
            stop(&mut fall, clock, &mut out);
            break;
        }
        clock += delays[frame.min(delays.len() - 1)];
        if name == "caught_mid_air" && frame == 10 || name == "caught_mid_throw" && frame == 12 {
            stop(&mut fall, clock, &mut out);
            break;
        }
        let place = |out: &mut Vec<Value>, [x, y]: [f64; 2], rotation: Option<f64>| {
            out.push(json!({ "t": clock, "place": [x, y] }));
            if let Some(degrees) = rotation {
                out.push(json!({ "t": clock, "rotation": degrees }));
            }
        };
        match fall.step(clock) {
            FallStep::Hold => {}
            FallStep::Move { at, rotation } => place(&mut out, at, rotation),
            FallStep::Landed {
                at,
                rotation,
                intensity,
            } => {
                place(&mut out, at, rotation);
                out.push(json!({ "t": clock, "end": intensity }));
                break;
            }
        }
    }
    (true, out)
}

/// Numbers that came through JSON as integers compare equal to the same floats.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn paths_match_the_original() {
    let cases = cases();
    for case in cases["falls"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let (started, frames) = replay(case, &case["work"], &cases["size"]);
        assert_eq!(started, case["started"].as_bool().unwrap(), "{name}");
        let expected = case["frames"].as_array().unwrap();
        for (i, (ours, theirs)) in frames.iter().zip(expected).enumerate() {
            assert!(same(ours, theirs), "{name}, frame {i}: {ours} vs {theirs}");
        }
        assert_eq!(frames.len(), expected.len(), "{name}");
    }
}

#[test]
fn release_speed_matches_the_original() {
    for case in cases()["velocities"].as_array().unwrap() {
        let samples: Vec<[f64; 3]> = (case["samples"].as_array().unwrap().iter())
            .map(|s| [n(&s[0]), n(&s[1]), n(&s[2])])
            .collect();
        let release = n(&case["release"]);
        let pair = |v: &Value| v.as_object().map(|v| [n(&v["x"]), n(&v["y"])]);
        let both = |a: Option<[f64; 2]>, b: Option<[f64; 2]>| match (a, b) {
            (Some(a), Some(b)) => close(a[0], b[0]) && close(a[1], b[1]),
            (a, b) => a.is_none() && b.is_none(),
        };
        let measured = measure_release_velocity(&samples, release);
        assert!(
            both(measured, pair(&case["measured"])),
            "{case}: {measured:?}"
        );
        let thrown = throw_velocity(&samples, release);
        assert!(both(thrown, pair(&case["thrown"])), "{case}: {thrown:?}");
    }
}

#[test]
fn steps_and_spin_match_the_original() {
    let cases = cases();
    for case in cases["steps"].as_array().unwrap() {
        let m = &case["motion"];
        let motion = Motion {
            x: n(&m["x"]),
            y: n(&m["y"]),
            vx: n(&m["vx"]),
            vy: n(&m["vy"]),
        };
        let w = &case["walls"];
        let walls = Walls {
            min_x: n(&w["minX"]),
            max_x: n(&w["maxX"]),
            min_y: n(&w["minY"]),
        };
        let (next, wall) = advance_throw(motion, n(&case["ms"]), walls);
        let e = &case["next"];
        let ours = [next.x, next.y, next.vx, next.vy];
        let theirs = ["x", "y", "vx", "vy"].map(|k| n(&e[k]));
        assert!(
            ours.iter().zip(theirs).all(|(a, b)| close(*a, b)),
            "{case}: {ours:?}"
        );
        let wall_name = wall.map(|wall| match wall {
            Wall::Left => "left",
            Wall::Right => "right",
        });
        assert_eq!(wall_name, e["wall"].as_str(), "{case}");
    }
    for case in cases["spins"].as_array().unwrap() {
        let v = &case["velocity"];
        let ms = spin_turn_ms([n(&v[0]), n(&v[1])]);
        assert!(close(ms, n(&case["turn_ms"])), "{case}: {ms}");
    }
    for case in cases["rotations"].as_array().unwrap() {
        let degrees = spin_rotation(n(&case["direction"]), n(&case["progress"]));
        assert!(close(degrees, n(&case["degrees"])), "{case}: {degrees}");
    }
}

#[test]
fn a_drag_catches_the_pet() {
    let mut fall =
        Fall::throw([300.0, 300.0], [1800.0, -600.0], 585.0, Some(walls()), 0.0).expect("a throw");
    let mut turned = false;
    for frame in 1..=10 {
        if let FallStep::Move { rotation, .. } = fall.step(f64::from(frame) * 16.0) {
            turned |= rotation.is_some_and(|degrees| degrees != 0.0);
        }
    }
    assert!(turned, "it spins in the air");
    assert_eq!(fall.stop(), Some(0.0), "upright when caught");
    assert_eq!(fall.stop(), None, "only once");
}

#[test]
fn resting_before_release_drops() {
    let mut samples = DragSamples::default();
    for (i, x) in [0.0, 40.0, 80.0, 120.0].into_iter().enumerate() {
        samples.record([x, 0.0], i as f64 * 16.0);
    }
    // The hand stopped for more than 80 ms before letting go.
    assert_eq!(samples.clone().release([120.0, 0.0], 48.0 + 81.0), None);
    let thrown = samples.release([140.0, 0.0], 60.0).expect("a throw");
    assert!(thrown[0] > 650.0 && thrown[1] == 0.0, "{thrown:?}");
    // A slow drag does not throw either.
    let mut slow = DragSamples::default();
    slow.record([0.0, 0.0], 0.0);
    slow.record([5.0, 0.0], 16.0);
    assert_eq!(slow.release([10.0, 0.0], 32.0), None);
}

#[test]
fn keeps_sixteen_samples() {
    let mut samples = DragSamples::default();
    // A fast start that falls out of the last 16 samples no longer counts.
    samples.record([0.0, 0.0], 0.0);
    samples.record([500.0, 0.0], 10.0);
    for i in 0..16 {
        samples.record([500.0 + f64::from(i), 0.0], 20.0 + f64::from(i) * 4.0);
    }
    assert_eq!(samples.release([516.0, 0.0], 85.0), None);
}

fn walls() -> Walls {
    Walls {
        min_x: 0.0,
        max_x: 1200.0,
        min_y: 25.0,
    }
}
