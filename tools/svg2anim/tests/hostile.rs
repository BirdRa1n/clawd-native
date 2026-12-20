//! Drawings from other people: nothing outside the theme is read, and limits hold.

use resvg::tiny_skia::{Color, Pixmap};
use std::path::{Path, PathBuf};
use svg2anim::{ConvertError, Limits, Output};

fn svg(body: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 64 64">{body}</svg>"##
    )
}

fn convert(source: &str, folder: Option<&Path>) -> Result<Output, ConvertError> {
    svg2anim::convert(source, 1.0, folder, &Limits::default())
}

/// `<root>/theme/ok.png` may be read, `<root>/secret.png` may not.
fn folders(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("svg2anim-{name}-{}", std::process::id()));
    let theme = root.join("theme");
    std::fs::create_dir_all(&theme).unwrap();
    let mut picture = Pixmap::new(4, 4).unwrap();
    picture.fill(Color::BLACK);
    let png = picture.encode_png().unwrap();
    std::fs::write(root.join("secret.png"), &png).unwrap();
    std::fs::write(theme.join("ok.png"), &png).unwrap();
    std::fs::write(theme.join("a b.png"), &png).unwrap();
    (root, theme)
}

fn image(href: &str) -> String {
    svg(&format!(
        r##"<image href="{href}" width="9" height="9"/><image xlink:href="{href}" width="9" height="9"/>"##
    ))
}

#[test]
fn reads_pictures_next_to_the_drawing() {
    let (root, theme) = folders("inside");
    for href in ["ok.png", "./ok.png", "a%20b.png", "ok.png?v=2"] {
        let output = convert(&image(href), Some(&theme)).unwrap();
        assert_eq!(output.images.len(), 1, "{href}");
        assert!(output.warnings.is_empty(), "{href}: {:?}", output.warnings);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn does_not_read_outside_the_folder() {
    let (root, theme) = folders("outside");
    let secret = root.join("secret.png");
    let secret = secret.to_str().unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(secret, theme.join("link.png")).unwrap();
    let inner = svg(&format!(
        r##"<image href="{secret}" width="9" height="9"/>"##
    ));
    let nested = format!("data:image/svg+xml,{}", percent(&inner));
    let plain = format!("data:text/plain,{}", percent(&inner));
    for href in [
        secret,
        &format!("file://{secret}"),
        "../secret.png",
        "%2e%2e/secret.png",
        "..%2fsecret.png",
        "link.png",
        "https://example.com/a.png",
        "//example.com/a.png",
        &nested,
        &plain,
    ] {
        for folder in [None, Some(theme.as_path())] {
            let output = convert(&image(href), folder).unwrap();
            assert!(output.images.is_empty(), "{href}");
            assert_eq!(output.warnings, ["dropped external reference"], "{href}");
        }
    }
    // Without a folder, not even its neighbours.
    assert!(convert(&image("ok.png"), None).unwrap().images.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

fn percent(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02x}")).collect()
}

#[test]
fn does_not_expand_entities() {
    let bomb = format!(
        r##"<!DOCTYPE svg [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;">]>{}"##,
        svg("<text>&b;</text>")
    );
    assert!(convert(&bomb, None).is_err());
}

#[test]
fn refuses_deep_nesting() {
    for depth in [300, 100_000] {
        let deep = svg(&format!("{}{}", "<g>".repeat(depth), "</g>".repeat(depth)));
        let error = convert(&deep, None).unwrap_err().to_string();
        assert_eq!(error, "more than 256 nested elements");
    }
}

#[test]
fn refuses_too_many_elements() {
    let many = svg(&"<g/>".repeat(50_001));
    assert!(convert(&many, None).is_err());
}

#[test]
fn refuses_huge_output() {
    let limits = Limits {
        image_bytes: 100 * 100 * 4,
        ..Limits::default()
    };
    let source = svg(r##"<rect width="64" height="64"/>"##);
    assert!(svg2anim::convert(&source, 1.0, None, &limits).is_ok());
    let error = svg2anim::convert(&source, 4.0, None, &limits).unwrap_err();
    assert_eq!(error.to_string(), "the images take too much memory");
}

#[test]
fn ignores_scripts_and_events() {
    let output = convert(
        &svg(
            r##"<script>1</script><rect width="9" height="9" onload="1" oNclick="1"/><foreignObject/>"##,
        ),
        None,
    )
    .unwrap();
    assert_eq!(output.images.len(), 1);
    assert_eq!(output.warnings.len(), 4, "{:?}", output.warnings);
}

#[test]
fn endless_durations_stay_playable() {
    for duration in ["1e300s", "10000000s", "infs", "nans"] {
        let source = svg(&format!(
            "<style>@keyframes a {{ to {{ transform: rotate(1turn); }} }}
            rect {{ animation: a {duration} linear -{duration} infinite; }}</style>
            <rect width='9' height='9'/>"
        ));
        let Ok(output) = convert(&source, None) else {
            continue;
        };
        let clip = anim::on_ticks(&output.clip);
        for layer in &clip.root.children {
            for track in &layer.tracks {
                assert!(track.duration_ms <= 86_400_000.0, "{duration}");
                let steps = anim::steps(track, 1e6, 1e-9);
                assert!(steps.len() < 10_000, "{duration}: {}", steps.len());
            }
        }
    }
}

#[test]
fn too_many_layers_are_refused() {
    let rect = "<rect class='a' width='1' height='1'/>";
    let style =
        "<style>@keyframes a { to { opacity: 0; } } .a { animation: a 1s infinite; }</style>";
    let error = convert(&svg(&format!("{style}{}", rect.repeat(2_000))), None).unwrap_err();
    assert!(
        error.to_string().contains("too many moving parts"),
        "{error}"
    );
}

#[test]
fn too_much_motion_is_refused() {
    let rect = "<rect class='a' width='1' height='1'/>";
    let style =
        "<style>@keyframes a { to { opacity: 0; } } .a { animation: a 9999s infinite; }</style>";
    let error = convert(&svg(&format!("{style}{}", rect.repeat(100))), None).unwrap_err();
    assert!(error.to_string().contains("too much motion"), "{error}");
}
