//! The colour filters, as CSS filter functions (Filter Effects Module Level 1).

use theme::{CssFilter, Tint, apply_steps, parse_filters};

fn near(a: [f64; 3], b: [f64; 3]) {
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() < 1e-9, "{a:?} != {b:?}");
    }
}

#[test]
fn filters_follow_the_css() {
    let red = [1.0, 0.0, 0.0];
    // hue-rotate(180deg) turns red into the spec's cyan, below zero clamped.
    let turned = apply_steps(&[CssFilter::HueRotate(180.0).matrix()], red);
    near(turned, [0.0, 0.426, 0.426]);
    let gray = apply_steps(&[CssFilter::Grayscale(1.0).matrix()], red);
    near(gray, [0.2126, 0.2126, 0.2126]);
    // Sepia brightens white past 1 in red and green: clamped.
    let sepia = apply_steps(&[CssFilter::Sepia(1.0).matrix()], [1.0; 3]);
    near(sepia, [1.0, 1.0, 0.937]);
    let flat = apply_steps(&[CssFilter::Saturate(0.0).matrix()], red);
    near(flat, [0.213, 0.213, 0.213]);
    let dark = apply_steps(&[CssFilter::Brightness(0.5).matrix()], [0.8, 0.4, 0.2]);
    near(dark, [0.4, 0.2, 0.1]);
    let sharp = apply_steps(&[CssFilter::Contrast(2.0).matrix()], [0.25, 0.5, 0.9]);
    near(sharp, [0.0, 0.5, 1.0]);
}

#[test]
fn each_step_is_clamped() {
    // Without the clamp between them, doubling then halving would give back 0.8.
    let steps = [
        CssFilter::Brightness(2.0).matrix(),
        CssFilter::Brightness(0.5).matrix(),
    ];
    near(apply_steps(&steps, [0.8, 0.2, 0.0]), [0.5, 0.2, 0.0]);
}

#[test]
fn recipes_are_the_originals() {
    use CssFilter::*;
    let steps = |tint: Tint| parse_filters(tint.css()).unwrap();
    assert_eq!(Tint::None.css(), "");
    assert_eq!(steps(Tint::None), []);
    assert_eq!(
        steps(Tint::Midnight),
        [HueRotate(200.0), Saturate(1.2), Brightness(0.82)]
    );
    assert_eq!(
        steps(Tint::Gold),
        [
            Sepia(0.8),
            Saturate(2.2),
            HueRotate(-18.0),
            Brightness(1.05)
        ]
    );
    assert_eq!(
        steps(Tint::Vaporwave),
        [HueRotate(265.0), Saturate(1.6), Contrast(1.05)]
    );
    assert_eq!(
        steps(Tint::Matcha),
        [HueRotate(75.0), Saturate(1.25), Brightness(1.0)]
    );
    assert_eq!(steps(Tint::Mono), [Grayscale(1.0), Brightness(1.05)]);
}

#[test]
fn unknown_filter_is_none() {
    assert_eq!(Tint::from_id("midnight"), Tint::Midnight);
    assert_eq!(Tint::from_id("mono"), Tint::Mono);
    for id in ["", "Midnight", "neon", "none", "url(x)"] {
        assert_eq!(Tint::from_id(id), Tint::None, "{id}");
    }
    assert!(parse_filters("url(#x)").is_none());
    assert!(parse_filters("blur(2px)").is_none());
}

#[test]
fn only_themes_that_allow_it_are_tinted() {
    let steps =
        |tint: Tint, theme: &str, allows: bool, built_in: bool| tint.steps(theme, allows, built_in);
    assert!(steps(Tint::Gold, "pebble", false, true).is_empty());
    assert_eq!(steps(Tint::Gold, "pebble", true, true).len(), 4);
    // The original swaps two recipes for its built-in Cloudling only.
    let matcha = Tint::Matcha.steps("x", true, true);
    assert_eq!(steps(Tint::Vaporwave, "cloudling", true, true), matcha);
    assert_ne!(steps(Tint::Vaporwave, "cloudling", true, false), matcha);
    // Ours are blue as well, so the names match what they show.
    for pebble in ["pebble", "pebble-dots"] {
        assert_eq!(steps(Tint::Vaporwave, pebble, true, true), matcha);
        let vaporwave = Tint::Vaporwave.steps("x", true, true);
        assert_eq!(steps(Tint::Matcha, pebble, true, true), vaporwave);
    }
}

#[test]
fn dark_follows_the_system() {
    use theme::Appearance;
    assert_eq!(Appearance::from_setting(None), Appearance::System);
    assert_eq!(Appearance::from_setting(Some("dark")), Appearance::Dark);
    assert_eq!(Appearance::from_setting(Some("light")), Appearance::Light);
    assert_eq!(Appearance::from_setting(Some("night")), Appearance::System);
    assert!(Appearance::System.is_dark(true));
    assert!(!Appearance::System.is_dark(false));
    assert!(Appearance::Dark.is_dark(false));
    assert!(!Appearance::Light.is_dark(true));
    assert_eq!(Appearance::System.setting(), None, "no entry, as upstream");
    assert_eq!(Appearance::Dark.setting(), Some("dark"));
}
