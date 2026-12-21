//! The pairing link as a QR code, as the original's `mobile-pair-qr.js`: error correction M,
//! four modules of quiet zone, its own light background. It encodes only the link shown beside it.

use qrcodegen::{QrCode, QrCodeEcc};

const MAX_URL: usize = 512;

/// The modules, quiet zone included: `size` rows of `size`, `true` for dark.
pub struct Matrix {
    pub size: usize,
    pub dark: Vec<bool>,
}

pub fn matrix(url: &str, quiet: usize) -> Option<Matrix> {
    if url.is_empty() || url.len() > MAX_URL {
        return None;
    }
    let code = QrCode::encode_text(url, QrCodeEcc::Medium).ok()?;
    let count = code.size() as usize;
    let size = count + quiet * 2;
    let mut dark = vec![false; size * size];
    for row in 0..count {
        for col in 0..count {
            dark[(row + quiet) * size + col + quiet] = code.get_module(col as i32, row as i32);
        }
    }
    Some(Matrix { size, dark })
}

fn color(value: &str, fallback: &'static str) -> String {
    let ok = value.starts_with('#')
        && (4..=9).contains(&value.len())
        && value[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if ok { value.into() } else { fallback.into() }
}

/// A self-contained SVG; `None` for an empty or overlong link.
pub fn svg(
    url: &str,
    quiet: Option<usize>,
    dark: Option<&str>,
    light: Option<&str>,
) -> Option<String> {
    let m = matrix(url, quiet.unwrap_or(4))?;
    let dark = color(dark.unwrap_or(""), "#000000");
    let light = color(light.unwrap_or(""), "#ffffff");
    let mut path = String::new();
    for row in 0..m.size {
        for col in 0..m.size {
            if m.dark[row * m.size + col] {
                path.push_str(&format!("M{col} {row}h1v1h-1z"));
            }
        }
    }
    let n = m.size;
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {n} {n}\" shape-rendering=\"crispEdges\" aria-hidden=\"true\"><rect width=\"{n}\" height=\"{n}\" fill=\"{light}\"/><path d=\"{path}\" fill=\"{dark}\"/></svg>"
    ))
}
