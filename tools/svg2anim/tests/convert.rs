use anim::{Easing, Layer, Pose, Property, sample};
use resvg::{tiny_skia, usvg};
use svg2anim::{Output, convert};

const IDLE: &str = include_str!("../../../assets/test-pet/idle.svg");
const SLEEP: &str = include_str!("../../../assets/test-pet/sleep.svg");
const SCALE: f64 = 4.0;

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
