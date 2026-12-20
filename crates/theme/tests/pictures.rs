//! Pictures as drawings. The files are made here, from coloured squares.

use anim::{Clip, Layer, sample};
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, ExtendedColorType, Frame, ImageEncoder, ImageFormat, Rgba, RgbaImage};
use std::time::Duration;
use theme::convert_picture;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0; 4];

/// A colour in the middle, nothing around it.
fn picture(side: u32, color: [u8; 4]) -> RgbaImage {
    let middle = side / 4..side * 3 / 4;
    RgbaImage::from_fn(side, side, |x, y| {
        let inside = middle.contains(&x) && middle.contains(&y);
        Rgba(if inside { color } else { CLEAR })
    })
}

fn gif(repeat: impl Into<Option<Repeat>>, frames: &[(RgbaImage, u64)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = GifEncoder::new(&mut bytes);
    if let Some(repeat) = repeat.into() {
        encoder.set_repeat(repeat).unwrap();
    }
    for (picture, ms) in frames {
        let delay = Delay::from_saturating_duration(Duration::from_millis(*ms));
        encoder
            .encode_frame(Frame::from_parts(picture.clone(), 0, 0, delay))
            .unwrap();
    }
    drop(encoder);
    bytes
}

fn blinking(ms: &[u64]) -> Vec<u8> {
    let colors = [RED, BLUE];
    let frames: Vec<_> = (ms.iter().enumerate())
        .map(|(i, ms)| (picture(40, colors[i % 2]), *ms))
        .collect();
    gif(Repeat::Infinite, &frames)
}

fn apng(plays: u32, frames: &[(RgbaImage, u16)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let (width, height) = frames[0].0.dimensions();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_animated(frames.len() as u32, plays).unwrap();
    let mut writer = encoder.write_header().unwrap();
    for (picture, ms) in frames {
        writer.set_frame_delay(*ms, 1_000).unwrap();
        writer.write_image_data(picture).unwrap();
    }
    writer.finish().unwrap();
    bytes
}

fn still(format: ImageFormat, picture: &RgbaImage) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn webp(frames: &[(RgbaImage, u32)]) -> Vec<u8> {
    let chunk = |name: &[u8; 4], body: &[u8]| {
        let size = (body.len() as u32).to_le_bytes();
        let padding = vec![0; body.len() % 2];
        [&name[..], &size, body, &padding].concat()
    };
    let three = |number: u32| number.to_le_bytes()[..3].to_vec();
    let (width, height) = frames[0].0.dimensions();
    let size = [three(width - 1), three(height - 1)].concat();
    // Animated, with transparency.
    let mut body = chunk(b"VP8X", &[&[0b0001_0010, 0, 0, 0][..], &size].concat());
    body.extend(chunk(b"ANIM", &[0; 6]));
    for (picture, ms) in frames {
        let one = still(ImageFormat::WebP, picture);
        // Without the file header; do not blend with the frame before.
        let frame = [
            vec![0; 6],
            size.clone(),
            three(*ms),
            vec![2],
            one[12..].to_vec(),
        ];
        body.extend(chunk(b"ANMF", &frame.concat()));
    }
    let size = (body.len() as u32 + 4).to_le_bytes();
    [&b"RIFF"[..], &size, b"WEBP", &body].concat()
}

fn convert(bytes: &[u8]) -> Clip {
    convert_picture(bytes, |_| 2.0).unwrap().clip
}

/// The image that is visible at a moment.
fn visible(clip: &Clip, ms: f64) -> String {
    let opacity = |layer: &&Layer| {
        let tracks = layer.tracks.iter();
        tracks
            .fold(layer.base, |pose, track| sample(track, &pose, ms))
            .opacity
    };
    let shown: Vec<_> = (clip.root.children.iter())
        .filter(|layer| opacity(layer) > 0.0)
        .collect();
    assert_eq!(shown.len(), 1, "at {ms} ms");
    shown[0].image.as_ref().unwrap().file.clone()
}

fn changes(clip: &Clip, until: u64) -> Vec<u64> {
    let mut last = visible(clip, 0.0);
    let mut found = Vec::new();
    // Off the exact moment of a change.
    for ms in (1..until).step_by(2) {
        let now = visible(clip, ms as f64);
        if now != last {
            found.push(ms / 10 * 10);
            last = now;
        }
    }
    found
}

#[test]
fn animations_keep_their_times() {
    let frames = [
        (picture(40, RED), 500),
        (picture(40, BLUE), 250),
        (picture(40, RED), 250),
    ];
    let short = frames.clone().map(|(p, ms)| (p, ms as u16));
    let files = [
        gif(Repeat::Infinite, &frames),
        apng(0, &short),
        webp(&frames.clone().map(|(p, ms)| (p, ms as u32))),
    ];
    for bytes in files {
        let clip = convert(&bytes);
        assert_eq!(clip.view_box, [0.0, 0.0, 40.0, 40.0]);
        assert_eq!(clip.duration_ms, 1_000.0);
        // The third and the first are the same picture.
        assert_eq!(changes(&clip, 2_400), [500, 750, 1_500, 1_750]);
    }
}

#[test]
fn a_loop_that_ends_stays_on_its_last_picture() {
    let frames = [(picture(40, RED), 500), (picture(40, BLUE), 500)];
    let twice = convert(&apng(2, &frames));
    assert_eq!(changes(&twice, 9_000), [500, 1_000, 1_500]);
}

#[test]
fn frames_fall_on_the_clock() {
    // 50 pictures a second.
    let clip = convert(&blinking(&[20; 99]));
    let changes = changes(&clip, 1_980);
    assert!(changes.len() <= 24, "{}", changes.len());
    assert!(clip.root.children.len() <= 24);
    // Browsers slow these down, and so do we.
    let clip = convert(&blinking(&[0, 0, 0, 0, 0]));
    assert_eq!(clip.duration_ms, 500.0);
}

#[test]
fn fast_files_show_one_picture_at_a_time() {
    for delay in [20, 30, 40, 50] {
        let frames: Vec<_> = (0..10_u8)
            .map(|i| (picture(40, [i * 25, 0, 0, 255]), delay))
            .collect();
        let clip = convert(&gif(Repeat::Infinite, &frames));
        // `visible` checks that it is only one.
        for ms in (0..1_000).step_by(5) {
            visible(&anim::on_ticks(&clip), f64::from(ms));
        }
        visible(&anim::on_ticks(&clip), anim::rest_after(&clip).unwrap());
    }
}

#[test]
fn gifs_repeat_as_in_browsers() {
    let frames = [(picture(40, RED), 500), (picture(40, BLUE), 500)];
    let once = convert(&gif(None, &frames));
    assert_eq!(changes(&once, 9_000), [500], "and stays on the last one");
    // The file counts the times after the first.
    let twice = convert(&gif(Repeat::Finite(1), &frames));
    assert_eq!(changes(&twice, 9_000), [500, 1_000, 1_500]);
    let forever = convert(&gif(Repeat::Infinite, &frames));
    assert_eq!(changes(&forever, 2_400), [500, 1_000, 1_500, 2_000]);
}

#[test]
fn a_still_picture_costs_nothing() {
    let picture = picture(40, RED);
    for format in [ImageFormat::Png, ImageFormat::Gif, ImageFormat::WebP] {
        let clip = convert(&still(format, &picture));
        assert_eq!((clip.duration_ms, clip.root.children.len()), (0.0, 1));
        assert!(clip.root.children[0].tracks.is_empty(), "{format:?}");
    }
    // The same one again and again is still, too.
    let same = [(picture.clone(), 100), (picture.clone(), 100)];
    let clip = convert(&gif(Repeat::Infinite, &same));
    assert!(clip.root.children[0].tracks.is_empty());
}

#[test]
fn jpeg_has_no_transparency() {
    let mut bytes = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new(&mut bytes);
    encoder
        .write_image(&[200; 30 * 20 * 3], 30, 20, ExtendedColorType::Rgb8)
        .unwrap();
    assert_eq!(convert(&bytes).view_box, [0.0, 0.0, 30.0, 20.0]);
}

#[test]
fn pictures_are_cut_and_scaled_to_the_screen() {
    let bytes = still(ImageFormat::Png, &picture(400, RED));
    let small = convert_picture(&bytes, |view_box| {
        assert_eq!(view_box, [0.0, 0.0, 400.0, 400.0]);
        0.1
    })
    .unwrap();
    let image = small.clip.root.children[0].image.as_ref().unwrap();
    assert_eq!(
        image.rect,
        [100.0, 100.0, 200.0, 200.0],
        "without the empty edge"
    );
    let saved = image::load_from_memory(&small.images[0].1)
        .unwrap()
        .to_rgba8();
    assert_eq!(saved.dimensions(), (20, 20));
    assert_eq!(saved.get_pixel(0, 0).0, RED, "no dark edge");

    let large = convert_picture(&bytes, |_| 5.0).unwrap();
    let saved = image::load_from_memory(&large.images[0].1).unwrap();
    assert_eq!(saved.width(), 200, "never larger than the file");
}

#[test]
fn an_empty_picture_shows_nothing() {
    let frames = [(picture(40, CLEAR), 500), (picture(40, RED), 500)];
    let clip = convert(&apng(0, &frames));
    assert_eq!(clip.duration_ms, 1_000.0);
    assert_eq!(clip.root.children.len(), 1);
    let nothing = convert(&still(ImageFormat::Png, &picture(40, CLEAR)));
    assert!(nothing.root.children.is_empty());
}

#[test]
fn many_large_frames_lose_resolution() {
    // Every pixel counts, so nothing can be cut or merged.
    let frames: Vec<_> = (0..45_u8)
        .map(|i| {
            (
                RgbaImage::from_pixel(500, 500, Rgba([i * 5, 0, 0, 255])),
                100,
            )
        })
        .collect();
    let result = convert_picture(&apng(0, &frames), |_| 1.0).unwrap();
    let bytes: u32 = (result.images.iter())
        .map(|(_, png)| {
            let (w, h) = image::load_from_memory(png)
                .unwrap()
                .to_rgba8()
                .dimensions();
            w * h * 4
        })
        .sum();
    assert!(bytes <= 28 * 1024 * 1024, "{bytes}");
    assert!(
        bytes > 22 * 1024 * 1024,
        "but not more than needed: {bytes}"
    );
}

#[test]
fn too_many_or_too_large_frames_are_refused() {
    let error = |bytes: &[u8]| convert_picture(bytes, |_| 1.0).unwrap_err();
    let many = gif(Repeat::Infinite, &vec![(picture(4, RED), 20); 601]);
    assert!(error(&many).contains("600"), "{}", error(&many));

    let mut large = blinking(&[100, 100]);
    large[6..10].copy_from_slice(&[0x20, 0x4e, 0x20, 0x4e]); // 20,000 by 20,000
    assert!(error(&large).contains("20000"), "{}", error(&large));
}

#[test]
fn a_broken_file_says_so() {
    let whole = blinking(&[100, 100]);
    for end in [3, 8, 20, whole.len() / 2] {
        assert!(convert_picture(&whole[..end], |_| 1.0).is_err(), "{end}");
    }
    assert!(convert_picture(b"hello", |_| 1.0).is_err());
}
