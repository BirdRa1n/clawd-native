//! Where the bubbles go, and which wait in the queue when they do not all fit.
//! The cases come from `tools/record-stack.cjs`.

use clawd_core::bubble_stack::{Bounds, Corner, Edges, Follow, Layout, layout, overflow, safe};
use serde_json::Value;

fn cases() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/bubble_stack_cases.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn bounds(value: &Value) -> Bounds {
    let n = |name: &str| value[name].as_f64().unwrap();
    Bounds {
        x: n("x"),
        y: n("y"),
        width: n("width"),
        height: n("height"),
    }
}

#[test]
fn stack_matches_the_original() {
    for case in cases()["layouts"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let hit = case
            .get("hitRect")
            .filter(|hit| hit.is_object())
            .map(|hit| Edges {
                left: hit["left"].as_f64().unwrap(),
                top: hit["top"].as_f64().unwrap(),
                right: hit["right"].as_f64().unwrap(),
                bottom: hit["bottom"].as_f64().unwrap(),
            });
        let follow = (case["followPet"] == true).then(|| Follow {
            preference: case["followPreference"].as_str().unwrap_or("auto").into(),
            hit,
        });
        let avoid: Vec<Bounds> = case["avoidRects"]
            .as_array()
            .map(|rects| rects.iter().map(bounds).collect())
            .unwrap_or_default();
        let input = Layout {
            follow,
            corner: Corner::from_setting(case["fixedCorner"].as_str().unwrap_or("bottom-right")),
            sizes: case["sizes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| [s["width"].as_f64().unwrap(), s["height"].as_f64().unwrap()])
                .collect(),
            margin: 8.0,
            gap: 6.0,
            work: bounds(&case["workArea"]),
            reserve: case["hudReservedOffset"].as_f64().unwrap_or(0.0),
            avoid: avoid.clone(),
        };
        let got = layout(&input);
        let want: Vec<Bounds> = case["bounds"]
            .as_array()
            .unwrap()
            .iter()
            .map(bounds)
            .collect();
        assert_eq!(got, want, "{name}");
        assert_eq!(
            safe(&got, &input.work, &avoid),
            case["safe"] == true,
            "{name}"
        );
    }
}

#[test]
fn overflow_matches_the_original() {
    for case in cases()["overflow"].as_array().unwrap() {
        let sessions: Vec<&str> = case["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        let fit = case["fit"].as_u64().unwrap() as usize;
        let (visible, hidden) = overflow(&sessions, |chosen| chosen.len() <= fit);
        let list = |name: &str| -> Vec<usize> {
            case[name]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i.as_u64().unwrap() as usize)
                .collect()
        };
        assert_eq!(
            (visible, hidden),
            (list("visible"), list("hidden")),
            "{case}"
        );
    }
}
