//! Walks along one axis at a time, checked against the original's
//! (`tools/record-roam-axis.cjs`).

use clawd_core::{Area, Way, roam_target};
use serde_json::Value;

#[test]
fn as_the_original() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/roam_axis_cases.json");
    let recorded: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let four = |value: &Value| [0, 1, 2, 3].map(|at| value[at].as_f64().unwrap());
    let work = four(&recorded["work"]);
    for case in recorded["cases"].as_array().unwrap() {
        let side = |name: &str| case["area"][name].as_f64();
        let area = side("left").map(|left| Area {
            left,
            top: side("top").unwrap(),
            right: side("right").unwrap(),
            bottom: side("bottom").unwrap(),
        });
        let mut turn = 0;
        let random = || {
            turn += 1;
            case["random"][(turn - 1) % 2].as_f64().unwrap()
        };
        let to = roam_target(four(&case["window"]), work, Way::OneAxis, area, random);
        let want =
            (case["to"].as_array()).map(|to| [to[0].as_f64().unwrap(), to[1].as_f64().unwrap()]);
        assert_eq!(to, want, "{case}");
    }
}
