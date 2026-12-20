//! Writes a theme made of pictures, to measure and try them.
//! Usage: cargo run --release -p theme --example gif_theme -- <new folder> [frames]

use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, Frame, Rgba, RgbaImage};
use std::f64::consts::TAU;
use std::path::Path;
use std::{fs, io};

const SIDE: u32 = 480;
const THEME: &str = r#"{
  "schemaVersion": 1, "name": "Balls (GIF)", "version": "1.0.0",
  "viewBox": { "x": 0, "y": 0, "width": 480, "height": 480 },
  "layout": { "contentBox": { "x": 0, "y": 0, "width": 480, "height": 480 }, "visibleHeightRatio": 1, "baselineBottomRatio": 0 },
  "states": { "idle": ["idle.gif"], "thinking": ["thinking.gif"], "working": ["working.gif"], "attention": ["still.png"], "sleeping": ["still.png"] },
  "sleepSequence": { "mode": "direct" },
  "reactions": { "double": { "file": "working.gif" }, "drag": { "file": "still.png" } },
  "transitions": { "idle.gif": { "in": 300, "out": 300 }, "working.gif": { "in": 300, "out": 300 } },
  "hitBoxes": { "default": { "x": 0, "y": 0, "w": 480, "h": 480 } }
}"#;

/// A ring of balls that turns, as large as the window.
fn ball(color: [u8; 3], turn: f64) -> RgbaImage {
    let mut picture = RgbaImage::new(SIDE, SIDE);
    let middle = f64::from(SIDE) / 2.0;
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let (x, y) = (f64::from(x) - middle, f64::from(y) - middle);
        let wave = (y.atan2(x) * 5.0 + turn * TAU).cos();
        let edge = middle * (0.85 + 0.15 * wave);
        if x.hypot(y) < edge {
            let light = 0.75 + 0.25 * wave * x.hypot(y) / edge;
            let [r, g, b] = color.map(|part| (f64::from(part) * light) as u8);
            *pixel = Rgba([r, g, b, 255]);
        }
    }
    picture
}

fn main() -> io::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let folder = arguments.next().expect("the new folder");
    let frames: u32 = arguments.next().map_or(120, |text| text.parse().unwrap());
    let assets = Path::new(&folder).join("assets");
    fs::create_dir_all(&assets)?;
    fs::write(Path::new(&folder).join("theme.json"), THEME)?;
    let colors = [
        ("idle.gif", [63, 143, 163]),
        ("thinking.gif", [242, 184, 75]),
        ("working.gif", [124, 199, 106]),
    ];
    for (name, color) in colors {
        let mut encoder = GifEncoder::new_with_speed(fs::File::create(assets.join(name))?, 30);
        encoder.set_repeat(Repeat::Infinite).unwrap();
        for i in 0..frames {
            let picture = ball(color, f64::from(i) / f64::from(frames));
            let delay = Delay::from_numer_denom_ms(80, 1);
            let frame = Frame::from_parts(picture, 0, 0, delay);
            encoder.encode_frame(frame).unwrap();
        }
    }
    let still = ball([217, 105, 79], 0.0);
    still.save(assets.join("still.png")).unwrap();
    Ok(())
}
