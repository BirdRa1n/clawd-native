//! The cases come from `tools/record-gravity.cjs`: the original must agree with us.

use clawd_core::{
    DragSamples, Fall, FallStep, Motion, Room, Wall, Walls, advance_throw,
    measure_release_velocity, spin_rotation, spin_turn_ms, throw_velocity,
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

/// The body is 100 by 100, in the middle of a window of 200.
const BODY: [f64; 4] = [50.0, 50.0, 100.0, 100.0];

/// A display with a taskbar of this height.
fn room(bounds: [f64; 4], taskbar: f64) -> Room {
    let [x, y, w, h] = bounds;
    Room {
        bounds,
        walls: Walls {
            min_x: x - 50.0,
            max_x: x + w - 150.0,
            min_y: y - 50.0,
        },
        floor_y: y + h - taskbar - 150.0,
    }
}

struct Flight {
    places: Vec<[f64; 2]>,
    hits: u32,
}

impl Flight {
    fn end(&self) -> [f64; 2] {
        *self.places.last().unwrap()
    }

    /// The farthest it went from one frame to the next.
    fn longest_step(&self) -> f64 {
        let steps = self.places.windows(2);
        steps
            .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
            .fold(0.0, f64::max)
    }
}

fn fly(at: [f64; 2], velocity: [f64; 2], rooms: &[Room]) -> Flight {
    let mut fall = Fall::throw_across(at, velocity, rooms.to_vec(), BODY, 0.0).expect("a throw");
    let mut places = vec![at];
    for frame in 1..1000 {
        match fall.step(f64::from(frame) * 16.0) {
            FallStep::Hold => {}
            FallStep::Move { at, .. } => places.push(at),
            FallStep::Landed { at, .. } => {
                places.push(at);
                assert!(rests(at, rooms), "{at:?} is not a place to stay");
                return Flight {
                    places,
                    hits: fall.wall_hits(),
                };
            }
        }
    }
    panic!("it never landed");
}

/// Fully on one display, on its floor.
fn rests([x, y]: [f64; 2], rooms: &[Room]) -> bool {
    (rooms.iter()).any(|r| (r.walls.min_x..=r.walls.max_x).contains(&x) && y == r.floor_y)
}

const LEFT: [f64; 4] = [-1920.0, 0.0, 1920.0, 1080.0];
const MAIN: [f64; 4] = [0.0, 0.0, 1920.0, 1080.0];

#[test]
fn a_throw_goes_on_into_the_display_beside() {
    let rooms = [room(MAIN, 0.0), room(LEFT, 0.0)];
    let left = fly([200.0, 400.0], [-2000.0, -900.0], &rooms);
    assert!(left.end()[0] < -600.0, "{:?}", left.end());
    assert_eq!(left.hits, 0);
    // The same movement: every frame goes as far sideways as the one before.
    let sideways = left.places.windows(2).map(|p| p[1][0] - p[0][0]);
    let all = left.places.len() - 2;
    assert!(sideways.take(all).all(|dx| (dx + 32.0).abs() <= 1.0));

    let right = fly([-500.0, 400.0], [2000.0, -900.0], &rooms);
    assert!(right.end()[0] > 0.0 && right.hits == 0);
    // The far side has no display: a wall as always.
    let far = fly([1500.0, 400.0], [2500.0, -900.0], &rooms);
    assert!(far.hits > 0 && far.end()[0] <= 1770.0);
}

#[test]
fn without_a_display_beside_it_is_a_plain_throw() {
    let rooms = [room(MAIN, 0.0), room([5000.0, 0.0, 800.0, 600.0], 0.0)];
    let throw = |mut fall: Fall| {
        let mut steps = Vec::new();
        while !fall.is_over() {
            steps.push(fall.step(steps.len() as f64 * 16.0 + 16.0));
        }
        steps
    };
    let (at, speed) = ([1200.0, 400.0], [2400.0, -1500.0]);
    let plain = Fall::throw(at, speed, rooms[0].floor_y, Some(rooms[0].walls), 0.0).unwrap();
    let one = Fall::throw_across(at, speed, rooms[..1].to_vec(), BODY, 0.0).unwrap();
    let apart = Fall::throw_across(at, speed, rooms.to_vec(), BODY, 0.0).unwrap();
    let plain = throw(plain);
    assert_eq!(throw(one), plain);
    assert_eq!(throw(apart).last(), plain.last());
}

#[test]
fn the_arrangement_says_where_it_can_pass() {
    // The display beside begins 700 points lower.
    let rooms = [room(MAIN, 0.0), room([1920.0, 700.0, 1920.0, 1080.0], 0.0)];
    let above = fly([1500.0, 100.0], [2500.0, -200.0], &rooms);
    assert!(above.hits > 0 && above.end()[0] <= 1770.0);
    let beside = fly([1500.0, 850.0], [2500.0, -200.0], &rooms);
    assert!(beside.hits == 0 && beside.end()[0] >= 1870.0);
    assert_eq!(beside.end()[1], 1630.0, "down to the floor there");
}

#[test]
fn it_never_rests_between_two_displays() {
    // Floors of other heights, both ways, from every place near the side.
    for (here, there) in [(0.0, 0.0), (48.0, 0.0), (0.0, 48.0)] {
        let rooms = [room(MAIN, here), room(LEFT, there)];
        for x in (-40..400).step_by(7) {
            for speed in [660.0, 1100.0, 1900.0] {
                let start = [f64::from(x), 700.0];
                let flight = fly(start, [-speed, 0.0], &rooms);
                assert!(flight.longest_step() < 60.0, "{x} {speed}: a jump");
            }
        }
    }
}

#[test]
fn up_and_down_between_displays() {
    let rooms = [room(MAIN, 48.0), room([0.0, -1080.0, 1920.0, 1080.0], 48.0)];
    let up = fly([800.0, 300.0], [100.0, -2900.0], &rooms);
    assert_eq!(up.end()[1], -198.0, "on the floor above");
    let weak = fly([800.0, 300.0], [100.0, -1300.0], &rooms);
    assert_eq!(weak.end()[1], 882.0, "too slow to clear the floor above");
    let down = fly([800.0, -800.0], [100.0, 1500.0], &rooms);
    assert_eq!(down.end()[1], 882.0, "aimed at the display below");
    let across = fly([800.0, -800.0], [900.0, 200.0], &rooms);
    assert_eq!(across.end()[1], -198.0, "a floor for every other throw");
}

#[test]
fn it_crosses_several_displays() {
    let rooms = [
        room([0.0, 0.0, 600.0, 1080.0], 0.0),
        room([600.0, 0.0, 600.0, 1080.0], 40.0),
        room([1200.0, 0.0, 900.0, 1080.0], 0.0),
    ];
    let flight = fly([100.0, 500.0], [2600.0, -1200.0], &rooms);
    assert!(flight.end()[0] >= 1150.0, "{:?}", flight.end());
}
