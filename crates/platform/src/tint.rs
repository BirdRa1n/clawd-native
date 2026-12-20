//! Colours applied to the pixels of a drawing, once, when it is loaded.

/// Rows for red, green and blue: the three inputs and a constant.
pub type ColorMatrix = [[f64; 4]; 3];

/// Runs each 8-bit RGBA pixel through the steps, on its sRGB values, clamping after each step.
/// `premultiplied` says whether colour is stored multiplied by alpha; it is kept that way.
/// Transparent pixels stay as they are.
pub fn tint_rgba(pixels: &mut [u8], premultiplied: bool, steps: &[ColorMatrix]) {
    if steps.is_empty() {
        return;
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = f64::from(pixel[3]) / 255.0;
        if alpha == 0.0 {
            continue;
        }
        let unit = |byte: u8| {
            let value = f64::from(byte) / 255.0;
            if premultiplied {
                (value / alpha).min(1.0)
            } else {
                value
            }
        };
        let rgb = [unit(pixel[0]), unit(pixel[1]), unit(pixel[2])];
        let rgb = steps.iter().fold(rgb, |[r, g, b], m| {
            m.map(|row| (row[0] * r + row[1] * g + row[2] * b + row[3]).clamp(0.0, 1.0))
        });
        for (byte, value) in pixel.iter_mut().zip(rgb) {
            let value = if premultiplied { value * alpha } else { value };
            *byte = (value * 255.0).round() as u8;
        }
    }
}
