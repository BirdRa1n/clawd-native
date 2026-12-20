//! GIF, APNG, WebP, PNG and JPG as clips: one layer per picture, which take turns.
//!
//! Only what the pet can show is kept: the pictures that fall on a tick of the clock, without
//! their empty edges, and not larger than on the screen.

use anim::{Clip, Easing, ImageRef, Key, Layer, Pose, Property, TICKS_PER_SECOND, Track};
use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
use image::metadata::LoopCount;
use image::{
    AnimationDecoder, DynamicImage, Frames, ImageDecoder, ImageFormat, ImageReader, Limits, Rgba,
    RgbaImage, imageops,
};
use std::io::Cursor;

const FORMATS: [ImageFormat; 4] = [
    ImageFormat::Gif,
    ImageFormat::Jpeg,
    ImageFormat::Png,
    ImageFormat::WebP,
];
const MAX_FRAMES: usize = 600;
const MAX_SIDE: u32 = 8_192;
/// Of one decoded frame, as large as in the file.
const MAX_FRAME_BYTES: u64 = 64 * 1024 * 1024;
/// Of everything that is kept. Pictures lose resolution to fit in.
const MAX_BYTES: f64 = 28.0 * 1024.0 * 1024.0;
/// Browsers show frames this short for `SLOW_MS`, and files rely on it.
const SHORT_MS: f64 = 10.0;
const SLOW_MS: f64 = 100.0;

#[derive(Debug)]
pub struct Picture {
    pub clip: Clip,
    /// File name and PNG bytes.
    pub images: Vec<(String, Vec<u8>)>,
}

/// Part of a frame, with colours multiplied by their opacity.
#[derive(PartialEq)]
struct Part {
    /// x, y, width and height in the file.
    place: [u32; 4],
    pixels: RgbaImage,
}

struct Shown {
    /// `None` if the frame is empty.
    part: Option<Part>,
    /// From one tick to another.
    times: Vec<[f64; 2]>,
}

/// By content: the name of a file can be wrong.
pub fn is_picture(bytes: &[u8]) -> bool {
    image::guess_format(bytes).is_ok_and(|format| FORMATS.contains(&format))
}

/// `pixels_per_unit` gets the size of the picture as a view box, and says how many pixels of the
/// screen one of its pixels covers.
pub fn convert_picture(
    bytes: &[u8],
    pixels_per_unit: impl FnOnce([f64; 4]) -> f64,
) -> Result<Picture, String> {
    let text = |error: image::ImageError| error.to_string();
    let format = image::guess_format(bytes).map_err(text)?;
    if !FORMATS.contains(&format) {
        return Err("not a GIF, APNG, WebP, PNG or JPG".into());
    }
    // Reads no pixels.
    let size = ImageReader::with_format(Cursor::new(bytes), format).into_dimensions();
    let (width, height) = size.map_err(text)?;
    let frame_bytes = u64::from(width) * u64::from(height) * 4;
    if width == 0 || height == 0 || width.max(height) > MAX_SIDE || frame_bytes > MAX_FRAME_BYTES {
        return Err(format!("{width} by {height} pixels are too many"));
    }
    let view_box = [0.0, 0.0, f64::from(width), f64::from(height)];
    let scale = pixels_per_unit(view_box).clamp(0.0, 1.0);

    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_FRAME_BYTES * 4);
    let input = Cursor::new(bytes);
    let (frames, loops) = match format {
        ImageFormat::Gif => {
            let mut decoder = GifDecoder::new(input).map_err(text)?;
            decoder.set_limits(limits).map_err(text)?;
            let loops = decoder.loop_count();
            (decoder.into_frames(), loops)
        }
        ImageFormat::Png => {
            let decoder = PngDecoder::with_limits(input, limits).map_err(text)?;
            if decoder.is_apng().map_err(text)? {
                let decoder = decoder.apng().map_err(text)?;
                let loops = decoder.loop_count();
                (decoder.into_frames(), loops)
            } else {
                one(DynamicImage::from_decoder(decoder).map_err(text)?)
            }
        }
        ImageFormat::WebP => {
            let mut decoder = WebPDecoder::new(input).map_err(text)?;
            decoder.set_limits(limits).map_err(text)?;
            if decoder.has_animation() {
                let loops = decoder.loop_count();
                (decoder.into_frames(), loops)
            } else {
                one(DynamicImage::from_decoder(decoder).map_err(text)?)
            }
        }
        _ => {
            let mut reader = ImageReader::with_format(input, format);
            reader.limits(limits);
            one(reader.decode().map_err(text)?)
        }
    };
    let (shown, length) = read(frames, scale)?;
    build(view_box, shown, length, loops)
}

/// A picture that does not move.
fn one(picture: DynamicImage) -> (Frames<'static>, LoopCount) {
    let frame = image::Frame::new(picture.into_rgba8());
    let frames = Frames::new(Box::new(std::iter::once(Ok(frame))));
    (frames, LoopCount::Infinite)
}

/// What is on screen and when, and the length in ticks.
fn read(frames: Frames, scale: f64) -> Result<(Vec<Shown>, f64), String> {
    let mut shown: Vec<Shown> = Vec::new();
    let mut time = 0.0;
    let mut from = 0.0;
    for (count, frame) in frames.enumerate() {
        if count == MAX_FRAMES {
            return Err(format!("more than {MAX_FRAMES} frames"));
        }
        let frame = frame.map_err(|error| error.to_string())?;
        let (number, per) = frame.delay().numer_denom_ms();
        let delay = f64::from(number) / f64::from(per.max(1));
        time += if delay <= SHORT_MS { SLOW_MS } else { delay };
        let to = (time / 1000.0 * TICKS_PER_SECOND).round();
        // Between two ticks nobody sees it.
        if to <= from && count > 0 {
            continue;
        }
        let part = cut(frame.into_buffer(), scale);
        match shown.iter_mut().find(|shown| shown.part == part) {
            Some(Shown { times, .. }) => match times.last_mut().filter(|last| last[1] == from) {
                Some(last) => last[1] = to,
                None => times.push([from, to]),
            },
            None => shown.push(Shown {
                part,
                times: vec![[from, to]],
            }),
        }
        from = to;
    }
    if shown.is_empty() {
        return Err("it has no picture".into());
    }
    Ok((shown, from))
}

/// The part that is not empty, as large as on the screen.
fn cut(mut frame: RgbaImage, scale: f64) -> Option<Part> {
    for Rgba([r, g, b, a]) in frame.pixels_mut() {
        for color in [r, g, b] {
            *color = (u16::from(*color) * u16::from(*a) / 255) as u8;
        }
    }
    let (width, height) = frame.dimensions();
    let (mut left, mut top, mut right, mut bottom) = (width, height, 0, 0);
    for (x, y, pixel) in frame.enumerate_pixels() {
        if pixel.0[3] > 0 {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
        }
    }
    if right <= left {
        return None;
    }
    let cut = imageops::crop_imm(&frame, left, top, right - left, bottom - top).to_image();
    Some(Part {
        place: [left, top, right - left, bottom - top],
        pixels: resize(cut, scale),
    })
}

fn resize(pixels: RgbaImage, scale: f64) -> RgbaImage {
    let (width, height) = pixels.dimensions();
    let side = |length: u32| ((f64::from(length) * scale).ceil() as u32).clamp(1, length);
    let (wide, high) = (side(width), side(height));
    if (wide, high) == (width, height) {
        return pixels;
    }
    imageops::resize(&pixels, wide, high, imageops::FilterType::Triangle)
}

fn build(
    view_box: [f64; 4],
    shown: Vec<Shown>,
    length: f64,
    loops: LoopCount,
) -> Result<Picture, String> {
    let is_still = shown.len() == 1;
    let parts = shown.iter().filter_map(|shown| shown.part.as_ref());
    let bytes: f64 = parts.map(|part| part.pixels.len() as f64).sum();
    // The sides are rounded up.
    let shrink = (MAX_BYTES / bytes).sqrt() * 0.99;
    let mut images = Vec::new();
    let mut children = Vec::new();
    for Shown { part, times } in shown {
        let Some(Part { place, pixels }) = part else {
            continue;
        };
        let file = format!("{}.png", images.len());
        let pixels = if shrink < 0.99 {
            resize(pixels, shrink)
        } else {
            pixels
        };
        images.push((file.clone(), encode(pixels)?));
        children.push(Layer {
            id: None,
            image: Some(ImageRef {
                file,
                rect: place.map(f64::from),
            }),
            origin: [0.0; 2],
            base: opacity(if times[0][0] == 0.0 { 1.0 } else { 0.0 }),
            tracks: if is_still {
                Vec::new()
            } else {
                vec![turn(&times, length, loops)]
            },
            children: Vec::new(),
        });
    }
    let clip = Clip {
        version: 1,
        view_box,
        duration_ms: if is_still {
            0.0
        } else {
            length * 1000.0 / TICKS_PER_SECOND
        },
        root: Layer {
            id: None,
            image: None,
            origin: [0.0; 2],
            base: Pose::IDENTITY,
            tracks: Vec::new(),
            children,
        },
    };
    Ok(Picture { clip, images })
}

fn opacity(opacity: f64) -> Pose {
    Pose {
        opacity,
        ..Pose::IDENTITY
    }
}

/// Visible at these times of each loop.
fn turn(times: &[[f64; 2]], length: f64, loops: LoopCount) -> Track {
    let key = |tick: f64, visible: f64| Key {
        at: tick / length,
        pose: opacity(visible),
        easing: Easing::StepEnd,
    };
    let mut keys = Vec::new();
    if times[0][0] > 0.0 {
        keys.push(key(0.0, 0.0));
    }
    for [from, to] in times {
        keys.push(key(*from, 1.0));
        if *to < length {
            keys.push(key(*to, 0.0));
        }
    }
    let last = keys[keys.len() - 1].pose.opacity;
    keys.push(key(length, last));
    Track {
        property: Property::Opacity,
        delay_ms: 0.0,
        duration_ms: length * 1000.0 / TICKS_PER_SECOND,
        iterations: match loops {
            LoopCount::Infinite => None,
            LoopCount::Finite(count) => Some(f64::from(count.get())),
        },
        alternate: false,
        fill_forwards: true,
        keys,
    }
}

fn encode(mut pixels: RgbaImage) -> Result<Vec<u8>, String> {
    for Rgba([r, g, b, a]) in pixels.pixels_mut().filter(|pixel| pixel.0[3] > 0) {
        for color in [r, g, b] {
            *color = (u16::from(*color) * 255 / u16::from(*a)).min(255) as u8;
        }
    }
    let mut png = Cursor::new(Vec::new());
    let written = pixels.write_to(&mut png, ImageFormat::Png);
    written.map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}
