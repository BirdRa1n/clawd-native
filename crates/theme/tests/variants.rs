//! Theme variants. The cases come from `tools/record-variants.cjs`.

use serde_json::Value;
use theme::{apply_variant, parse_variant};

#[test]
fn variants_match_the_original() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/variant_cases.json");
    let cases: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    for case in cases.as_array().unwrap() {
        let raw = case["raw"].as_object().unwrap();
        let (resolved, patched) = apply_variant(raw, case["requested"].as_str());
        assert_eq!(
            resolved,
            case["resolved"].as_str().unwrap(),
            "{}",
            case["requested"]
        );
        assert_eq!(
            Value::Object(patched),
            case["patched"],
            "{}",
            case["requested"]
        );
    }
}

const THEME: &str = r#"{
    "schemaVersion": 1,
    "name": "Blob",
    "version": "1.0.0",
    "sleepSequence": { "mode": "direct" },
    "viewBox": { "x": 0, "y": 0, "width": 64, "height": 64 },
    "states": {
        "idle": ["idle.svg"], "thinking": ["idle.svg"], "working": ["idle.svg"],
        "sleeping": ["idle.svg"], "waking": ["idle.svg"]
    },
    "timings": { "yawnDuration": 3000 },
    "variants": {
        "default": { "name": "Plain" },
        "slow": { "name": "Slow", "description": "takes its time", "timings": { "yawnDuration": 9000 } },
        "quiet": { "timings": { "yawnDuration": 1000 } }
    }
}"#;

#[test]
fn a_theme_lists_its_variants_and_shows_the_one_asked() {
    let theme = parse_variant("blob", THEME, Some("slow")).unwrap();
    assert_eq!(theme.variant, "slow");
    assert_eq!(theme.timings.yawn_duration, 9000.0);
    let names: Vec<_> = (theme.variants.iter())
        .map(|v| (v.id.as_str(), v.name.as_str()))
        .collect();
    // The default first; a variant without a name shows its id.
    assert_eq!(
        names,
        [("default", "Plain"), ("quiet", "quiet"), ("slow", "Slow")]
    );
    // Unknown: the default, as the original.
    let theme = parse_variant("blob", THEME, Some("gone")).unwrap();
    assert_eq!(
        (theme.variant.as_str(), theme.timings.yawn_duration),
        ("default", 3000.0)
    );
}
