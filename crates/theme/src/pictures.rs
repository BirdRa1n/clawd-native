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
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::num::NonZeroU32;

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
struct Part {
    /// x, y, width and height in the file.
    place: [u32; 4],
    pixels: RgbaImage,
}

struct Shown {
    /// Of the frame as it is in the file, to find the same one again.
    digest: u64,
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
            (decoder.into_frames(), gif_loops(bytes)?)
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

/// `image` takes a file that plays once for one that never ends.
fn gif_loops(bytes: &[u8]) -> Result<LoopCount, String> {
    let decoder = gif::DecodeOptions::new().read_info(bytes);
    let repeat = decoder.map_err(|error| error.to_string())?.repeat();
    Ok(match repeat {
        gif::Repeat::Infinite => LoopCount::Infinite,
        // Browsers count the times after the first.
        gif::Repeat::Finite(again) => {
            LoopCount::Finite(NonZeroU32::MIN.saturating_add(again.into()))
        }
    })
}

/// A picture that does not move.
fn one(picture: DynamicImage) -> (Frames<'static>, LoopCount) {
    let frame = image::Frame::new(picture.into_rgba8());
    let frames = Frames::new(Box::new(std::iter::once(Ok(frame))));
    (frames, LoopCount::Infinite)
}

/// What is on screen and when, and the length in ticks.
fn read(frames: Frames, scale: f64) -> Result<(Vec<Shown>, f64), String> {
    let mut kept = Kept::new(scale);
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
        // Between two ticks nobody sees it. The first one is kept in case no other comes.
        if to <= from && !kept.shown.is_empty() {
            continue;
        }
        if from == 0.0 && to > from {
            kept = Kept::new(scale);
        }
        kept.add(frame.into_buffer(), [from, to]);
        from = to;
    }
    if kept.shown.is_empty() {
        return Err("it has no picture".into());
    }
    kept.shrink_to(MAX_BYTES);
    Ok((kept.shown, from))
}

/// Never holds much more than `MAX_BYTES`, however long the file is.
struct Kept {
    shown: Vec<Shown>,
    scale: f64,
    bytes: f64,
}

impl Kept {
    fn new(scale: f64) -> Self {
        Self {
            shown: Vec::new(),
            scale,
            bytes: 0.0,
        }
    }

    fn add(&mut self, frame: RgbaImage, time: [f64; 2]) {
        let mut hasher = DefaultHasher::new();
        frame.hash(&mut hasher);
        let digest = hasher.finish();
        if let Some(same) = self.shown.iter_mut().find(|shown| shown.digest == digest) {
            match same.times.last_mut().filter(|last| last[1] == time[0]) {
                Some(last) => last[1] = time[1],
                None => same.times.push(time),
            }
            return;
        }
        let part = cut(frame, self.scale);
        self.bytes += part.as_ref().map_or(0.0, Part::bytes);
        self.shown.push(Shown {
            digest,
            part,
            times: vec![time],
        });
        // Not at once, because each time costs some sharpness.
        if self.bytes > 2.0 * MAX_BYTES {
            self.shrink_to(MAX_BYTES);
        }
    }

    fn shrink_to(&mut self, bytes: f64) {
        if self.bytes <= bytes {
            return;
        }
        // The sides are rounded up.
        let shrink = (bytes / self.bytes).sqrt() * 0.99;
        self.scale *= shrink;
        let parts = self
            .shown
            .iter_mut()
            .filter_map(|shown| shown.part.as_mut());
        self.bytes = 0.0;
        for part in parts {
            let pixels = std::mem::take(&mut part.pixels);
            part.pixels = resize(pixels, shrink);
            self.bytes += part.bytes();
        }
    }
}

impl Part {
    fn bytes(&self) -> f64 {
        self.pixels.len() as f64
    }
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
    let mut images = Vec::new();
    let mut children = Vec::new();
    for Shown { part, times, .. } in shown {
        let Some(Part { place, pixels }) = part else {
            continue;
        };
        let file = format!("{}.png", images.len());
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
        anchors: Default::default(),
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
        fill_backwards: false,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_stays_bounded_while_reading() {
        let mut kept = Kept::new(1.0);
        let mut most: f64 = 0.0;
        for i in 0..60_u8 {
            let frame = RgbaImage::from_pixel(1_000, 1_000, Rgba([i, 0, 0, 255]));
            kept.add(frame, [f64::from(i), f64::from(i) + 1.0]);
            let parts = kept.shown.iter().filter_map(|shown| shown.part.as_ref());
            most = most.max(parts.map(Part::bytes).sum());
        }
        assert_eq!(kept.shown.len(), 60);
        assert!(most <= 2.0 * MAX_BYTES, "{most}");
        kept.shrink_to(MAX_BYTES);
        assert!(kept.bytes <= MAX_BYTES && kept.bytes > 0.5 * MAX_BYTES);
    }
}
