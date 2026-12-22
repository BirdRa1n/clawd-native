//! The cases come from `tools/record-fence.cjs`: the original must agree with us.

use clawd_core::{
    Area, Fence, FenceRead, FenceStatus, Grip, Way, drag_selection, fits_area, hit_test,
    parse_area, roam_target, selection_to_area,
};
use serde_json::Value;

const WORK: [f64; 4] = [0.0, 25.0, 1440.0, 875.0];

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fence_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn area(value: &Value) -> Area {
    let edge = |name: &str| value[name].as_f64().unwrap();
    Area {
        left: edge("left"),
        top: edge("top"),
        right: edge("right"),
        bottom: edge("bottom"),
    }
}

fn rect(value: &Value) -> Option<[f64; 4]> {
    let n = |name: &str| value[name].as_f64();
    Some([n("x")?, n("y")?, n("width")?, n("height")?])
}

fn point(value: &Value) -> [f64; 2] {
    [value["x"].as_f64().unwrap(), value["y"].as_f64().unwrap()]
}

#[test]
fn parse_matches_the_original() {
    let cases = cases();
    for case in cases["parsed"].as_array().unwrap() {
        let text = case["text"].as_str().unwrap();
        let theirs = match &case["fence"] {
            Value::Null => None,
            fence if fence["active"] == Value::Bool(false) => Some(FenceStatus::Off),
            fence => Some(FenceStatus::On(area(fence))),
        };
        assert_eq!(parse_area(text), theirs, "{text:?}");
    }
}

#[test]
fn unknown_waits() {
    let mut fence = Fence::new();
    assert_eq!(fence.status(), FenceStatus::Unknown);
    // Nothing confirmed yet: no walk, rather than the whole screen.
    assert_eq!(fence.status().walk_area(), None);
    fence.read(FenceRead::Text("{oops"));
    fence.read(FenceRead::Failed);
    fence.read(FenceRead::Refused);
    assert_eq!(fence.status(), FenceStatus::Unknown);
    fence.read(FenceRead::Missing);
    assert_eq!(fence.status(), FenceStatus::Off);
    assert_eq!(fence.status().walk_area(), Some(None));
}

#[test]
fn bad_file_keeps_the_last_area() {
    let mut fence = Fence::new();
    fence.read(FenceRead::Text(r#"{"enabled": true, "left": 0.25}"#));
    let on = fence.status();
    assert!(matches!(on, FenceStatus::On(_)));
    for bad in [
        FenceRead::Text(r#"{"enabled": true, "left":"#),
        FenceRead::Refused,
        FenceRead::Failed,
    ] {
        fence.read(bad);
        assert_eq!(fence.status(), on);
    }
    fence.read(FenceRead::Text(r#"{"enabled": false}"#));
    assert_eq!(fence.status(), FenceStatus::Off);
}

#[test]
fn one_missing_read_is_kept() {
    let mut fence = Fence::new();
    fence.read(FenceRead::Text(r#"{"enabled": true, "left": 0.25}"#));
    let on = fence.status();
    // A save that replaces the file can be missing for a moment.
    fence.read(FenceRead::Missing);
    assert_eq!(fence.status(), on);
    fence.read(FenceRead::Text(r#"{"enabled": true, "left": 0.25}"#));
    fence.read(FenceRead::Missing);
    assert_eq!(fence.status(), on);
    // Another problem in between breaks the streak.
    fence.read(FenceRead::Failed);
    fence.read(FenceRead::Missing);
    assert_eq!(fence.status(), on);
    fence.read(FenceRead::Missing);
    assert_eq!(fence.status(), FenceStatus::Off);
}

#[test]
fn selection_hit_test() {
    let cases = cases();
    for case in cases["hits"].as_array().unwrap() {
        let mode = hit_test(rect(&case["selection"]), point(&case["point"]));
        assert_eq!(mode.name(), case["mode"].as_str().unwrap(), "{case}");
    }
    assert_eq!(Grip::from_name("se"), Some(Grip::SouthEast));
}

#[test]
fn selection_to_fractions() {
    let cases = cases();
    let size = [
        cases["pickerArea"]["width"].as_f64().unwrap(),
        cases["pickerArea"]["height"].as_f64().unwrap(),
    ];
    for case in cases["updates"].as_array().unwrap() {
        let grip = Grip::from_name(case["mode"].as_str().unwrap()).unwrap();
        let ours = drag_selection(
            grip,
            point(&case["start"]),
            point(&case["current"]),
            rect(&case["initial"]),
            size,
        );
        assert_eq!(Some(ours), rect(&case["result"]), "{case}");
    }
    let size = [
        cases["area"]["width"].as_f64().unwrap(),
        cases["area"]["height"].as_f64().unwrap(),
    ];
    for case in cases["picked"].as_array().unwrap() {
        let minimum = [
            case["minimum"]["width"].as_f64().unwrap(),
            case["minimum"]["height"].as_f64().unwrap(),
        ];
        let ours = selection_to_area(rect(&case["selection"]).unwrap(), size, minimum);
        let theirs = (!case["fence"].is_null()).then(|| area(&case["fence"]));
        // Reading the recorded numbers may be off in the last binary digit.
        let close = |a: Area, b: Area| {
            let edges = |a: Area| [a.left, a.top, a.right, a.bottom];
            edges(a)
                .iter()
                .zip(edges(b))
                .all(|(a, b)| (a - b).abs() < 1e-12)
        };
        match (ours, theirs) {
            (Some(ours), Some(theirs)) => assert!(close(ours, theirs), "{case}"),
            _ => assert_eq!(ours, theirs, "{case}"),
        }
        if let Some(ours) = ours {
            assert_eq!(ours.rounded(), area(&case["saved"]), "{case}");
        }
    }
}

#[test]
fn too_small_is_refused() {
    let size = [1440.0, 875.0];
    let pet = [240.0, 240.0];
    assert!(selection_to_area([0.0, 0.0, 240.0, 240.0], size, pet).is_some());
    assert_eq!(selection_to_area([0.0, 0.0, 239.0, 400.0], size, pet), None);
    assert_eq!(selection_to_area([0.0, 0.0, 400.0, 239.0], size, pet), None);
    assert_eq!(
        selection_to_area([1300.0, 0.0, 240.0, 400.0], size, pet),
        None,
        "outside"
    );
    assert_eq!(
        selection_to_area([0.0, 0.0, f64::NAN, 400.0], size, pet),
        None
    );
}

fn numbers(list: &[f64]) -> impl FnMut() -> f64 + '_ {
    let mut i = 0;
    move || {
        let n = list[i.min(list.len() - 1)];
        i += 1;
        n
    }
}

#[test]
fn area_beats_the_band() {
    // The left 30%: x from 0 to 432, so the window can go from 0 to 192, outside the band.
    let left = Area {
        left: 0.0,
        top: 0.0,
        right: 0.3,
        bottom: 1.0,
    };
    let window = [100.0, 300.0, 240.0, 240.0];
    for random in [0.0, 0.5, 0.99] {
        let to = roam_target(
            window,
            WORK,
            Way::Free,
            Some(left),
            numbers(&[random, 1.0 - random]),
        )
        .unwrap();
        assert!(
            (0.0..=192.0).contains(&to[0]) && (156.0..=529.0).contains(&to[1]),
            "{to:?}"
        );
        assert!(fits_area(to, [240.0, 240.0], WORK, left));
    }
    assert_eq!(
        roam_target(window, WORK, Way::Free, Some(left), numbers(&[0.0])),
        Some([0.0, 156.0])
    );
    // Without an area, the band.
    assert_eq!(
        roam_target(window, WORK, Way::Free, None, numbers(&[0.0])),
        Some([216.0, 156.0])
    );
    // A smaller area allows shorter walks: one axis of 192 points allows min(100, 192 / 2).
    let window = [0.0, 300.0, 240.0, 240.0];
    let to = roam_target(window, WORK, Way::Floor, Some(left), numbers(&[0.5])).unwrap();
    assert_eq!(to, [96.0, 300.0]);
}

#[test]
fn outside_walks_back() {
    let right = Area {
        left: 0.5,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };
    let window = [100.0, 300.0, 240.0, 240.0];
    let to = roam_target(window, WORK, Way::Free, Some(right), numbers(&[0.0])).unwrap();
    assert_eq!(to, [720.0, 156.0]);
    assert!(fits_area(to, [240.0, 240.0], WORK, right));
    assert!(!fits_area([100.0, 300.0], [240.0, 240.0], WORK, right));
    // Sideways, only x can be wrong: it is brought back.
    let to = roam_target(window, WORK, Way::Floor, Some(right), numbers(&[0.0])).unwrap();
    assert_eq!(to, [720.0, 300.0]);
    // Sideways cannot fix the height.
    let top = Area {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 0.5,
    };
    assert_eq!(
        roam_target(
            [600.0, 500.0, 240.0, 240.0],
            WORK,
            Way::Floor,
            Some(top),
            numbers(&[0.0])
        ),
        None
    );
}
