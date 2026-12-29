use anim::{Easing, Layer, Pose, Property, sample};
use resvg::{tiny_skia, usvg};
use svg2anim::{ConvertError, Limits, Output};

const IDLE: &str = include_str!("../../../assets/themes/pebble/assets/idle.svg");
const SLEEP: &str = include_str!("../../../assets/themes/pebble/assets/sleep.svg");
const SCALE: f64 = 4.0;

fn convert(svg: &str, pixels_per_unit: f64) -> Result<Output, ConvertError> {
    svg2anim::convert(svg, pixels_per_unit, None, &Limits::default())
}

fn find<'a>(layer: &'a Layer, id: &str) -> Option<&'a Layer> {
    if layer.id.as_deref() == Some(id) {
        return Some(layer);
    }
    layer.children.iter().find_map(|child| find(child, id))
}

fn all(layer: &Layer) -> Vec<&Layer> {
    let mut found = vec![layer];
    found.extend(layer.children.iter().flat_map(all));
    found
}

fn svg(body: &str) -> String {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">{body}</svg>"##)
}

/// Composes the layers the way a native compositor would.
fn compose(output: &Output, t_ms: Option<f64>) -> tiny_skia::Pixmap {
    fn draw(
        output: &Output,
        layer: &Layer,
        parent: tiny_skia::Transform,
        t_ms: Option<f64>,
        canvas: &mut tiny_skia::Pixmap,
    ) {
        let pose: Pose = match t_ms {
            Some(t) => layer
                .tracks
                .iter()
                .fold(layer.base, |pose, track| sample(track, &pose, t)),
            None => layer.base,
        };
        let [ox, oy] = layer.origin.map(|v| v as f32);
        let own = parent
            .pre_translate(pose.translate[0] as f32 + ox, pose.translate[1] as f32 + oy)
            .pre_rotate(pose.rotate_deg as f32)
            .pre_scale(pose.scale[0] as f32, pose.scale[1] as f32)
            .pre_translate(-ox, -oy);
        let mut group = tiny_skia::Pixmap::new(canvas.width(), canvas.height()).unwrap();
        if let Some(image) = &layer.image {
            let png = &output
                .images
                .iter()
                .find(|(name, _)| *name == image.file)
                .unwrap()
                .1;
            let pixmap = tiny_skia::Pixmap::decode_png(png).unwrap();
            let [x, y, w, h] = image.rect.map(|v| v as f32);
            let place = own
                .pre_translate(x, y)
                .pre_scale(w / pixmap.width() as f32, h / pixmap.height() as f32);
            group.draw_pixmap(0, 0, pixmap.as_ref(), &Default::default(), place, None);
        }
        for child in &layer.children {
            draw(output, child, own, t_ms, &mut group);
        }
        let paint = tiny_skia::PixmapPaint {
            opacity: pose.opacity as f32,
            ..Default::default()
        };
        canvas.draw_pixmap(0, 0, group.as_ref(), &paint, Default::default(), None);
    }
    let [vx, vy, w, h] = output.clip.view_box;
    let mut canvas = tiny_skia::Pixmap::new((w * SCALE) as u32, (h * SCALE) as u32).unwrap();
    let view = tiny_skia::Transform::from_scale(SCALE as f32, SCALE as f32)
        .pre_translate(-vx as f32, -vy as f32);
    draw(output, &output.clip.root, view, t_ms, &mut canvas);
    canvas
}

fn whole(source: &str) -> tiny_skia::Pixmap {
    let tree = usvg::Tree::from_str(
        source,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .unwrap();
    let size = (64.0 * SCALE) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = tiny_skia::Transform::from_scale(SCALE as f32, SCALE as f32);
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    pixmap
}

fn different_share(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> f64 {
    let pixels = a.data().chunks(4).zip(b.data().chunks(4));
    let different = pixels
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 8))
        .count();
    different as f64 / (a.width() * a.height()) as f64
}

#[test]
fn test_pet_layers() {
    let output = convert(IDLE, SCALE).unwrap();
    for id in ["shadow-js", "body-js", "eyes-js"] {
        assert!(find(&output.clip.root, id).is_some(), "missing layer {id}");
    }
    assert_eq!(output.warnings, Vec::<String>::new());
}

#[test]
fn breathing_duration() {
    let output = convert(IDLE, SCALE).unwrap();
    let body = find(&output.clip.root, "body-js").unwrap();
    assert_eq!(body.origin, [32.0, 56.0]);
    assert_eq!(body.tracks.len(), 1);
    assert_eq!(body.tracks[0].duration_ms, 3200.0);
    assert_eq!(body.tracks[0].iterations, None);
    assert_eq!(
        sample(&body.tracks[0], &body.base, 1600.0).scale,
        [1.0, 1.03]
    );
}

#[test]
fn sleep_has_no_tracks() {
    let output = convert(SLEEP, SCALE).unwrap();
    assert!(
        all(&output.clip.root)
            .iter()
            .all(|layer| layer.tracks.is_empty())
    );
}

#[test]
fn first_frame_matches_resvg() {
    let output = convert(IDLE, SCALE).unwrap();
    let share = different_share(&compose(&output, Some(0.0)), &whole(IDLE));
    assert!(share <= 0.01, "{share}");
}

#[test]
fn nested_static_transforms_match_resvg() {
    // Animated parts inside moved, rotated and scaled groups, with still siblings around them.
    let source = svg(
        r##"<style>.a{opacity:.8;animation:k 1s infinite}@keyframes k{50%{transform:rotate(9deg)}}</style>
        <defs><rect id="r" width="8" height="8" fill="#c33"/></defs>
        <rect width="64" height="64" fill="#eee"/>
        <g transform="translate(20 10) rotate(30) scale(2 1.5)" fill="#36c" opacity=".7">
          <rect x="1" y="1" width="6" height="6"/>
          <g class="a" transform="translate(5 5)"><circle r="4"/></g>
          <use href="#r" x="6" y="8"/>
        </g>
        <rect x="2" y="50" width="50" height="3"/>"##,
    );
    let output = convert(&source, SCALE).unwrap();
    assert_eq!(output.warnings, Vec::<String>::new());
    let share = different_share(&compose(&output, None), &whole(&source));
    assert!(share <= 0.01, "{share}");
}

#[test]
fn script_is_dropped() {
    let source =
        svg(r##"<script>alert(1)</script><rect width="9" height="9" onclick="alert(2)"/>"##);
    let output = convert(&source, SCALE).unwrap();
    assert!(output.warnings.iter().any(|w| w.contains("script")));
    assert!(output.warnings.iter().any(|w| w.contains("onclick")));
}

#[test]
fn external_reference_is_dropped() {
    let source = svg(r##"<image href="file:///etc/hosts" width="9" height="9"/>"##);
    let output = convert(&source, SCALE).unwrap();
    assert!(output.warnings.iter().any(|w| w.contains("external")));
}

#[test]
fn unsupported_property_is_static() {
    let source = svg(
        r##"<style>rect{animation:c 1s infinite}@keyframes c{to{fill:red}}</style><rect width="9" height="9"/>"##,
    );
    let output = convert(&source, SCALE).unwrap();
    assert!(output.warnings.iter().any(|w| w.contains("fill")));
    assert!(
        all(&output.clip.root)
            .iter()
            .all(|layer| layer.tracks.is_empty())
    );
}

#[test]
fn malformed_svg_is_error() {
    assert!(convert("<svg", SCALE).is_err());
}

#[test]
fn longhands_and_lists() {
    let source = svg(r##"<style>
        .a { animation: in .5s ease-out forwards, spin 2s linear .5s infinite alternate; animation-delay: 100ms, 1s }
        #v { animation-name: hide; animation-duration: 1s; animation-iteration-count: 3; animation-timing-function: step-end }
        @keyframes in { from { opacity: 0 } }
        @keyframes spin { to { transform: translate(2px, 1px) rotate(1turn) } }
        @keyframes hide { 50% { visibility: hidden } }
        </style><rect class="a" width="9" height="9"/><rect id="v" width="9" height="9"/>"##);
    let output = convert(&source, SCALE).unwrap();
    assert_eq!(output.warnings, Vec::<String>::new());
    let moving: Vec<_> = all(&output.clip.root)
        .into_iter()
        .filter(|l| !l.tracks.is_empty())
        .collect();
    let [fade, spin] = &moving[0].tracks[..] else {
        panic!("two tracks")
    };
    assert_eq!(
        (fade.property, fade.delay_ms, fade.iterations),
        (Property::Opacity, 100.0, Some(1.0))
    );
    assert!(fade.fill_forwards);
    // Keys missing at 100% come from the element itself.
    assert_eq!(
        (fade.keys[0].pose.opacity, fade.keys[1].pose.opacity),
        (0.0, 1.0)
    );
    assert_eq!(
        (spin.property, spin.delay_ms, spin.alternate),
        (Property::Transform, 1000.0, true)
    );
    assert_eq!(spin.keys[1].pose.rotate_deg, 360.0);
    assert_eq!(spin.keys[1].pose.translate, [2.0, 1.0]);
    let hide = &moving[1].tracks[0];
    assert_eq!(hide.iterations, Some(3.0));
    assert_eq!(hide.keys[1].pose.opacity, 0.0);
    assert_eq!(hide.keys[0].easing, Easing::StepEnd);
}

#[test]
fn fill_box_origin_uses_the_shape() {
    let source = svg(
        r##"<style>rect{transform-box:fill-box;transform-origin:center bottom;animation:s 1s infinite}
        @keyframes s{50%{transform:scale(2)}}</style><rect x="10" y="20" width="8" height="4"/>"##,
    );
    let output = convert(&source, SCALE).unwrap();
    let layers = all(&output.clip.root);
    let moving = layers.iter().find(|l| !l.tracks.is_empty()).unwrap();
    assert_eq!(moving.origin, [14.0, 24.0]);
}

#[test]
fn move_inside_a_changing_scale_matches_css() {
    let source = svg(r##"<style>rect{animation:b 1s linear infinite}
        @keyframes b{50%{transform:scale(2,.5) translate(4px,8px)}}</style><rect width="9" height="9"/>"##);
    let output = convert(&source, SCALE).unwrap();
    assert_eq!(output.warnings, Vec::<String>::new());
    let layers = all(&output.clip.root);
    let moving = layers.iter().find(|l| !l.tracks.is_empty()).unwrap();
    // Halfway to the key: scale (1.5, 0.75) applied to a move of (2, 4).
    let pose = sample(&moving.tracks[0], &moving.base, 250.0);
    assert!((pose.translate[0] - 3.0).abs() < 0.01, "{pose:?}");
    assert!((pose.translate[1] - 3.0).abs() < 0.01, "{pose:?}");
    assert!((pose.scale[0] - 1.5).abs() < 0.01, "{pose:?}");
}

#[test]
fn blend_between_different_lists_warns_only_when_inexact() {
    let blend = |from: &str, to: &str| {
        let source = svg(&format!(
            r##"<style>rect{{animation:b 1s linear}}@keyframes b{{from{{transform:{from}}}to{{transform:{to}}}}}</style><rect width="9" height="9"/>"##
        ));
        convert(&source, SCALE).unwrap().warnings.len()
    };
    assert_eq!(blend("translate(4px)", "translate(8px) rotate(90deg)"), 0);
    assert_eq!(blend("rotate(10deg) translate(4px)", "rotate(90deg)"), 1);
    assert_eq!(blend("translate(4px)", "translate(8px) rotate(270deg)"), 1);
}

fn moving(output: &Output) -> Vec<&Layer> {
    let layers = all(&output.clip.root).into_iter();
    layers.filter(|layer| !layer.tracks.is_empty()).collect()
}

fn animated(style: &str, body: &str) -> Output {
    let source = svg(&format!(
        "<style>{style} @keyframes k{{to{{transform:translateY(5px)}}}}</style>{body}"
    ));
    convert(&source, SCALE).unwrap()
}

/// `styled` must look like `plain`, which only uses what resvg reads by itself.
fn assert_looks_like(styled: &str, plain: &str) {
    let output = convert(&svg(styled), SCALE).unwrap();
    assert_eq!(output.warnings, Vec::<String>::new());
    let share = different_share(&compose(&output, None), &whole(&svg(plain)));
    assert!(share <= 0.01, "{share}");
}

#[test]
fn empty_longhand_is_a_warning() {
    let output = animated(
        "rect{animation:k 1s;animation-delay:;}",
        r#"<rect width="9" height="9"/>"#,
    );
    assert_eq!(output.warnings.len(), 1);
    assert_eq!(moving(&output).len(), 1);
}

#[test]
fn longhands_may_come_before_the_name() {
    let output = animated(
        ".once{animation-duration:2s;animation-iteration-count:infinite} .a{animation-name:k}",
        r#"<rect class="once a" width="9" height="9"/>"#,
    );
    let track = &moving(&output)[0].tracks[0];
    assert_eq!((track.duration_ms, track.iterations), (2000.0, None));
}

#[test]
fn shorthand_resets_earlier_longhands() {
    let output = animated(
        "rect{animation-delay:3s;animation:k 1s}",
        r#"<rect width="9" height="9"/>"#,
    );
    assert_eq!(moving(&output)[0].tracks[0].delay_ms, 0.0);
}

#[test]
fn css_transform_inside_a_named_layer_is_applied() {
    assert_looks_like(
        r#"<g id="body-js"><rect width="9" height="9" style="transform:translate(20px,20px)"/></g>"#,
        r#"<rect x="20" y="20" width="9" height="9"/>"#,
    );
}

#[test]
fn css_transform_inside_shared_definitions_is_applied() {
    assert_looks_like(
        r##"<defs><clipPath id="c"><rect width="9" height="9" style="transform:translate(20px,20px)"/></clipPath></defs>
            <rect width="64" height="64" clip-path="url(#c)"/>"##,
        r#"<rect x="20" y="20" width="9" height="9"/>"#,
    );
}

#[test]
fn still_fill_box_origin_uses_the_shape() {
    assert_looks_like(
        r#"<rect x="40" y="40" width="16" height="4" style="transform-box:fill-box;transform-origin:center;transform:rotate(90deg)"/>"#,
        r#"<rect x="46" y="34" width="4" height="16"/>"#,
    );
}

#[test]
fn still_percentage_origin_uses_the_view_box() {
    assert_looks_like(
        r#"<rect x="40" y="30" width="16" height="4" style="transform-origin:50% 50%;transform:rotate(180deg)"/>"#,
        r#"<rect x="8" y="30" width="16" height="4"/>"#,
    );
}

#[test]
fn unsupported_still_transform_warns() {
    let source = svg(r#"<rect width="9" height="9" style="transform:skewX(45deg)"/>"#);
    let output = convert(&source, SCALE).unwrap();
    assert!(output.warnings.iter().any(|w| w.contains("skewX")));
}

#[test]
fn no_preference_rules_apply_and_reduce_rules_do_not() {
    let output = animated(
        "@media (prefers-reduced-motion: no-preference){rect{animation:k 1s}}
         @media (prefers-reduced-motion: reduce){rect{animation:none}}",
        r#"<rect width="9" height="9"/>"#,
    );
    assert_eq!(output.warnings, Vec::<String>::new());
    assert_eq!(moving(&output).len(), 1);
}

#[test]
fn keyframe_name_may_start_with_step() {
    let source = svg(
        r#"<style>rect{animation:step-left 1s}@keyframes step-left{to{transform:translateX(5px)}}</style><rect width="9" height="9"/>"#,
    );
    assert_eq!(moving(&convert(&source, SCALE).unwrap()).len(), 1);
}

#[test]
fn transform_origin_attribute_is_the_pivot() {
    let output = animated(
        "rect{animation:k 1s}",
        r#"<rect width="9" height="9" transform-origin="32 56"/>"#,
    );
    assert_eq!(moving(&output)[0].origin, [32.0, 56.0]);
}

#[test]
fn root_opacity_is_kept() {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" opacity=".5"><rect width="9" height="9"/></svg>"#;
    let output = convert(source, SCALE).unwrap();
    assert_eq!(output.clip.root.base.opacity, 0.5);
}

#[test]
fn animation_that_cannot_play_warns() {
    let a = "svg.root,.a{animation:k 1s}";
    for body in [
        r##"<symbol id="s"><rect class="a" width="9" height="9"/></symbol><use href="#s"/>"##,
        r##"<defs><clipPath id="c"><rect class="a" width="9" height="9"/></clipPath></defs><rect width="9" height="9" clip-path="url(#c)"/>"##,
        r#"<svg x="9" y="9" viewBox="0 0 9 9"><rect class="a" width="9" height="9"/></svg>"#,
        r##"<mask id="m"><rect class="a" width="9" height="9"/></mask><rect width="9" height="9"/>"##,
    ] {
        let output = animated(a, body);
        assert_eq!(output.warnings.len(), 1, "{body}: {:?}", output.warnings);
        assert!(moving(&output).is_empty(), "{body}");
    }
    let root = format!(
        r#"<svg class="root" xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><style>{a} @keyframes k{{to{{opacity:0}}}}</style><rect width="9" height="9"/></svg>"#
    );
    assert_eq!(convert(&root, SCALE).unwrap().warnings.len(), 1);
}

#[test]
fn mask_outside_defs_is_not_artwork() {
    assert_looks_like(
        r#"<style>.a{animation:k 1s}@keyframes k{to{opacity:0}}</style><mask id="eyes-js"><rect id="body-js" width="40" height="40"/></mask><rect x="50" width="9" height="9"/>"#,
        r#"<rect x="50" width="9" height="9"/>"#,
    );
}

#[test]
fn no_drawing_exceeds_the_clock() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/themes/pebble/assets"
    );
    let mut seen = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let output = convert(&std::fs::read_to_string(&path).unwrap(), SCALE).unwrap();
        let redraws = anim::redraws_per_second(&anim::on_ticks(&output.clip), SCALE);
        assert!(
            redraws <= anim::TICKS_PER_SECOND,
            "{}: {redraws}",
            path.display()
        );
        seen += 1;
    }
    assert!(seen > 10);
}

#[test]
fn art_far_outside_the_canvas_is_cut() {
    let output = convert(
        &svg(r##"<rect width="9" height="9" fill="red"/><rect x="90000" width="9" height="9"/>"##),
        SCALE,
    )
    .unwrap();
    assert_eq!(output.warnings, ["art far outside the canvas was cut"]);
    let plain = svg(r##"<rect width="9" height="9" fill="red"/>"##);
    assert_eq!(
        different_share(&compose(&output, None), &whole(&plain)),
        0.0
    );
}

#[test]
fn whole_turns_with_a_move_go_around() {
    let source = svg(r##"<style>rect{animation:o 1s linear infinite}
        @keyframes o{from{transform:rotate(0deg) translateX(10px)}to{transform:rotate(720deg) translateX(10px)}}
        </style><rect width="9" height="9"/>"##);
    let output = convert(&source, SCALE).unwrap();
    let layer = moving(&output)[0];
    // A quarter of the way into the first turn.
    let pose = sample(&layer.tracks[0], &layer.base, 125.0);
    assert!(pose.translate[0].abs() < 0.5, "{pose:?}");
    assert!((pose.translate[1] - 10.0).abs() < 0.5, "{pose:?}");
}

#[test]
fn becoming_visible_keeps_the_own_opacity() {
    let output = convert(
        &svg(
            r##"<style>rect{opacity:.4;animation:v 1s step-end infinite}
            @keyframes v{0%{visibility:visible}50%{visibility:hidden}}</style><rect width="9" height="9"/>"##,
        ),
        SCALE,
    )
    .unwrap();
    let layer = moving(&output)[0];
    assert_eq!(sample(&layer.tracks[0], &layer.base, 100.0).opacity, 0.4);
    assert_eq!(sample(&layer.tracks[0], &layer.base, 600.0).opacity, 0.0);
}

#[test]
fn quoted_references_are_kept() {
    for quoted in ["url('#g')", "url( \"#g\" )"] {
        let painted = |reference: &str| {
            format!(
                r##"<style>rect{{fill:{reference}}}</style><defs><linearGradient id="g"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs><rect width="40" height="40"/>"##
            )
        };
        assert_looks_like(
            &painted(quoted),
            &painted("url(#g)").replace("<rect", r##"<rect fill="url(#g)""##),
        );
    }
}

#[test]
fn important_wins() {
    let plain = r##"<rect width="9" height="9" fill="red"/>"##;
    for style in [
        "rect{fill:red!important} #r{fill:blue}",
        "rect{fill:red ! important} #r{fill:blue}",
        "#r{fill:blue!important} #r{fill:red!important}",
    ] {
        let styled = format!(
            r##"<style>{style}</style><rect id="r" width="9" height="9" style="fill:green"/>"##
        );
        assert_looks_like(&styled, plain);
    }
}

#[test]
fn document_type_without_definitions_is_accepted() {
    let source = format!(
        r##"<?xml version="1.0"?><!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">{}"##,
        svg(r##"<rect width="9" height="9"/>"##)
    );
    assert_eq!(convert(&source, SCALE).unwrap().images.len(), 1);
}

#[test]
fn a_single_step_is_a_jump() {
    let jumps = |easing: &str| {
        let style = format!(".a{{animation:k 1s {easing} infinite}}");
        let output = animated(&style, r#"<rect class="a" width="9" height="9"/>"#);
        assert!(
            output.warnings.is_empty(),
            "{easing}: {:?}",
            output.warnings
        );
        moving(&output)[0].tracks[0].keys[0].easing
    };
    for easing in ["steps(1)", "steps(1, end)", "steps(1,jump-end)", "step-end"] {
        assert_eq!(jumps(easing), anim::Easing::StepEnd, "{easing}");
    }
}

#[test]
fn the_first_pose_may_show_during_the_delay() {
    let at_zero = |fill: &str| {
        let style = format!(".a{{animation:k 1s linear 1s infinite {fill}}}");
        let style = style.replace(":k ", ":from-above ")
            + "@keyframes from-above{from{transform:translateY(-9px)}to{transform:none}}";
        let output = animated(&style, r#"<rect class="a" width="9" height="9"/>"#);
        assert!(output.warnings.is_empty(), "{fill}: {:?}", output.warnings);
        let layer = moving(&output)[0].clone();
        anim::sample(&layer.tracks[0], &layer.base, 0.0).translate[1]
    };
    assert_eq!(at_zero("both"), -9.0);
    assert_eq!(at_zero("backwards"), -9.0);
    assert_eq!(at_zero("none"), 0.0);
}

fn anchored(body: &str, ids: &[&str]) -> Output {
    let ids: Vec<String> = ids.iter().map(|id| (*id).to_string()).collect();
    svg2anim::convert_at(&svg(body), |_| 1.0, None, &Limits::default(), &ids).unwrap()
}

#[test]
fn an_anchor_keeps_the_motion_around_a_still_element() {
    let output = anchored(
        r#"<style>.sway { transform-origin: 32px 60px; animation: sway 2s infinite; }
        @keyframes sway { 0%, 100% { transform: rotate(0deg); } 50% { transform: rotate(9deg); } }</style>
        <g transform="translate(5 0)"><g><g class="sway" opacity="0.5">
        <rect id="torso" x="2" y="6" width="11" height="7"/></g></g></g>"#,
        &["torso", "missing"],
    );
    let chain = &output.clip.anchors["torso"];
    assert_eq!(chain.len(), 2, "the group that does nothing is left out");
    assert_eq!(chain[0].base.translate, [5.0, 0.0]);
    assert_eq!(chain[1].origin, [32.0, 60.0]);
    assert_eq!(chain[1].tracks.len(), 1);
    assert_eq!(chain[1].tracks[0].keys[1].pose.rotate_deg, 9.0);
    // What is worn does not fade with the drawing below it.
    assert_eq!(chain[1].base.opacity, 1.0);
    assert!(
        chain
            .iter()
            .all(|l| l.image.is_none() && l.children.is_empty())
    );
    assert!(!output.clip.anchors.contains_key("missing"));
}

#[test]
fn an_anchor_has_its_own_motion_and_the_layers_the_app_moves() {
    let output = anchored(
        r#"<g id="body-js"><g id="other"><rect id="arm" transform="scale(-1 1)" width="2" height="2"/></g></g>"#,
        &["arm"],
    );
    let chain = &output.clip.anchors["arm"];
    let ids: Vec<_> = chain.iter().map(|layer| layer.id.as_deref()).collect();
    assert_eq!(ids, [Some("body-js"), None]);
    assert_eq!(chain[1].base.scale, [-1.0, 1.0]);
}

#[test]
fn no_anchor_where_the_motion_cannot_be_followed() {
    for body in [
        r#"<g transform="skewX(20)"><rect id="a" width="2" height="2"/></g>"#,
        r#"<g display="none"><rect id="a" width="2" height="2"/></g>"#,
        r#"<defs><rect id="a" width="2" height="2"/></defs><rect width="3" height="3"/>"#,
    ] {
        assert!(anchored(body, &["a"]).clip.anchors.is_empty(), "{body}");
    }
}
