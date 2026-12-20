//! Pictures that a drawing embeds or points to.

use resvg::usvg::{ImageHrefResolver, ImageKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_FILE_BYTES: u64 = 40 * 1024 * 1024;
const EMBEDDED: [&str; 5] = [
    "data:image/png",
    "data:image/jpeg",
    "data:image/jpg",
    "data:image/gif",
    "data:image/webp",
];

/// Whether an `<image>` may keep this reference.
pub fn is_allowed(href: &str, folder: Option<&Path>) -> bool {
    is_embedded(href) || folder.is_some_and(|folder| resolve(href, folder).is_some())
}

/// A picture inside the drawing. SVG is left out: it could point anywhere in turn.
fn is_embedded(href: &str) -> bool {
    EMBEDDED.iter().any(|start| {
        href.get(..start.len())
            .is_some_and(|own| own.eq_ignore_ascii_case(start))
    })
}

/// The PNG or WebP file inside `folder`, links followed.
fn resolve(href: &str, folder: &Path) -> Option<PathBuf> {
    let name = decode(href.split(['?', '#']).next()?)?;
    let path = Path::new(&name);
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if path.is_absolute() || !matches!(extension.as_str(), "png" | "webp") {
        return None;
    }
    let found = folder.join(path).canonicalize().ok()?;
    let inside = found.starts_with(folder.canonicalize().ok()?);
    let file = std::fs::metadata(&found).ok()?;
    (inside && file.is_file() && file.len() <= MAX_FILE_BYTES).then_some(found)
}

/// Undoes `%20` and the like.
fn decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        if *first == b'%'
            && let Some(code) = after.get(..2)
            && let Ok(code) = std::str::from_utf8(code)
            && let Ok(byte) = u8::from_str_radix(code, 16)
        {
            bytes.push(byte);
            rest = &after[2..];
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    String::from_utf8(bytes).ok().filter(|t| !t.contains('\0'))
}

/// `max_bytes` limits the decoded size of each picture.
pub fn resolver(folder: Option<&Path>, max_bytes: usize) -> ImageHrefResolver<'_> {
    let fits = move |data: &[u8]| {
        imagesize::blob_size(data).is_ok_and(|size| {
            let pixels = size.width.saturating_mul(size.height);
            pixels.saturating_mul(4) <= max_bytes
        })
    };
    ImageHrefResolver {
        resolve_data: Box::new(move |mime, data, _, _| {
            let data = fits(&data).then_some(data)?;
            match mime.to_ascii_lowercase().as_str() {
                "image/png" => Some(ImageKind::PNG(data)),
                "image/jpeg" | "image/jpg" => Some(ImageKind::JPEG(data)),
                "image/gif" => Some(ImageKind::GIF(data)),
                "image/webp" => Some(ImageKind::WEBP(data)),
                _ => None,
            }
        }),
        resolve_string: Box::new(move |href, _, _| {
            let data = std::fs::read(resolve(href, folder?)?).ok()?;
            let data = fits(&data).then(|| Arc::new(data))?;
            match imagesize::image_type(&data).ok()? {
                imagesize::ImageType::Png => Some(ImageKind::PNG(data)),
                imagesize::ImageType::Webp => Some(ImageKind::WEBP(data)),
                _ => None,
            }
        }),
    }
}
