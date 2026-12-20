//! Converts an animated SVG into still image layers plus timelines.
//!
//! Elements that move become layers. Everything between them is drawn once into a PNG.

mod css;
mod dom;
mod motion;

use anim::{Clip, ImageRef, Layer, Pose, Track};
use css::Stylesheet;
use dom::{Element, Node};
use resvg::{tiny_skia, usvg};

/// Layers the player moves on its own, even when the SVG does not animate them.
const NAMED_LAYERS: [&str; 4] = ["eyes-js", "body-js", "shadow-js", "eyes-doze"];
const MAX_IMAGE_SIDE: f64 = 8192.0;
/// Attributes that act on the group as a whole and must not be copied to a fragment's wrapper.
const GROUP_ATTRIBUTES: [&str; 6] = ["id", "transform", "opacity", "clip-path", "mask", "filter"];

#[derive(Debug)]
pub struct Output {
    pub clip: Clip,
    /// File name and PNG bytes.
    pub images: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct ConvertError(String);

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConvertError {}

pub fn convert(svg: &str, pixels_per_unit: f64) -> Result<Output, ConvertError> {
    let mut warnings = Vec::new();
    let (root, sheet) = dom::load(svg, &mut warnings).map_err(ConvertError)?;
    let view_box = view_box(&root).map_err(ConvertError)?;

    let mut shared = Vec::new();
    collect_shared(&root, &mut shared);
    let mut converter = Converter {
        sheet,
        view_box,
        shared,
        fonts: usvg::FontdbResolver::system(),
        images: Vec::new(),
        warnings,
    };
    let mut layer = Layer {
        id: None,
        image: None,
        origin: [0.0, 0.0],
        base: Pose::IDENTITY,
        tracks: Vec::new(),
        children: Vec::new(),
    };
    let inherited = [wrapper(
        &root,
        &["viewBox", "width", "height", "x", "y", "version"],
    )];
    layer.children = converter
        .children(&root, &inherited, pixels_per_unit)
        .map_err(ConvertError)?;

    let mut warnings = converter.warnings;
    warnings.sort();
    warnings.dedup();
    Ok(Output {
        clip: Clip {
            version: 1,
            view_box,
            duration_ms: longest(&layer),
            root: layer,
        },
        images: converter.images,
        warnings,
    })
}

fn view_box(root: &Element) -> Result<[f64; 4], String> {
    let numbers = |text: &str| -> Vec<f64> {
        text.split([',', ' ', '\n', '\t'])
            .filter_map(|n| n.trim_end_matches("px").parse().ok())
            .collect()
    };
    let found = match root.get("viewBox") {
        Some(text) => numbers(text),
        None => {
            let side = |name| root.get(name).map(numbers).unwrap_or_default();
            [vec![0.0, 0.0], side("width"), side("height")].concat()
        }
    };
    match <[f64; 4]>::try_from(found) {
        Ok(view) if view[2] > 0.0 && view[3] > 0.0 && view.iter().all(|n| n.is_finite()) => {
            Ok(view)
        }
        _ => Err("missing or invalid viewBox".into()),
    }
}

/// Definitions every fragment may point to.
fn collect_shared(element: &Element, shared: &mut Vec<Element>) {
    for child in element.elements() {
        match child.tag.as_str() {
            "defs" | "symbol" | "clipPath" | "mask" | "filter" | "linearGradient"
            | "radialGradient" | "pattern" | "marker" => shared.push(child.clone()),
            _ => collect_shared(child, shared),
        }
    }
}

fn longest(layer: &Layer) -> f64 {
    let own = |track: &Track| track.delay_ms + track.duration_ms * track.iterations.unwrap_or(1.0);
    let tracks = layer.tracks.iter().map(own);
    tracks
        .chain(layer.children.iter().map(longest))
        .fold(0.0, f64::max)
}

/// The element without children, keeping only what its children inherit.
fn wrapper(element: &Element, skip: &[&str]) -> Element {
    let mut group = Element {
        tag: "g".into(),
        ..Element::default()
    };
    for (name, value) in &element.attributes {
        if !GROUP_ATTRIBUTES.contains(&name.as_str()) && !skip.contains(&name.as_str()) {
            group.set(name, value.clone());
        }
    }
    group
}

struct Converter {
    sheet: Stylesheet,
    view_box: [f64; 4],
    shared: Vec<Element>,
    fonts: usvg::FontdbResolver,
    images: Vec<(String, Vec<u8>)>,
    warnings: Vec<String>,
}

impl Converter {
    fn moves(element: &Element) -> bool {
        element
            .get("id")
            .is_some_and(|id| NAMED_LAYERS.contains(&id))
            || element
                .motion
                .iter()
                .any(|(name, _)| name.starts_with("animation"))
    }

    fn has_moving(element: &Element) -> bool {
        element
            .elements()
            .any(|e| Self::moves(e) || Self::has_moving(e))
    }

    /// Children as layers, with still runs merged into one image each.
    fn children(
        &mut self,
        element: &Element,
        inherited: &[Element],
        scale: f64,
    ) -> Result<Vec<Layer>, String> {
        let mut layers = Vec::new();
        let mut still: Vec<&Element> = Vec::new();
        for child in element.elements() {
            if child.tag == "defs" || child.tag == "symbol" {
                continue;
            }
            if Self::moves(child) || Self::has_moving(child) {
                layers.extend(self.still_layer(&still, inherited, scale)?);
                still.clear();
                layers.extend(self.layer(child, inherited, scale)?);
            } else {
                still.push(child);
            }
        }
        layers.extend(self.still_layer(&still, inherited, scale)?);
        Ok(layers)
    }

    fn still_layer(
        &mut self,
        elements: &[&Element],
        inherited: &[Element],
        scale: f64,
    ) -> Result<Option<Layer>, String> {
        let nodes = elements.iter().map(|e| flatten_css_transform(e)).collect();
        let image = self.draw(nodes, inherited, scale)?;
        Ok(image.map(|image| Layer {
            id: None,
            image: Some(image),
            origin: [0.0, 0.0],
            base: Pose::IDENTITY,
            tracks: Vec::new(),
            children: Vec::new(),
        }))
    }

    /// One layer for a moving element, or for a still group that contains moving ones.
    fn layer(
        &mut self,
        element: &Element,
        inherited: &[Element],
        scale: f64,
    ) -> Result<Option<Layer>, String> {
        if element.get("display") == Some("none") {
            return Ok(None);
        }
        let mut nested = Self::has_moving(element);
        if nested
            && ["clip-path", "mask", "filter"]
                .iter()
                .any(|name| element.get(name).is_some())
        {
            self.warnings
                .push("clip, mask or filter around animated parts: the parts stay still".into());
            nested = false;
        }

        let fill_box = element.motion("transform-box") == Some("fill-box");
        let mut bare = element.clone();
        for name in ["transform", "opacity", "visibility"] {
            bare.remove(name);
        }
        let reference = if fill_box {
            self.shape_box(&bare, inherited)?
        } else {
            self.view_box
        };
        let origin = motion::parse_origin(element.motion("transform-origin"), reference, fill_box)
            .unwrap_or_else(|reason| {
                self.warnings.push(reason);
                [0.0, 0.0]
            });
        let placed = element
            .motion("transform")
            .or(element.get("transform"))
            .unwrap_or("none");
        let mut base = match motion::parse_transform(placed, reference) {
            Ok(base) => base,
            Err(reason) => {
                // Cannot be a layer transform, so draw it in place and keep it still.
                self.warnings.push(reason);
                return self.still_layer(&[element], inherited, scale);
            }
        };
        base.opacity = element
            .get("opacity")
            .and_then(|text| text.parse::<f64>().ok())
            .map_or(1.0, |opacity| opacity.clamp(0.0, 1.0));
        if element.get("visibility").is_some_and(|v| v != "visible") {
            base.opacity = 0.0;
        }

        let tracks = motion::tracks(element, &self.sheet, &base, reference, &mut self.warnings);
        let side = |[x, y]: [f64; 2]| x.abs().max(y.abs());
        let rest = side(base.scale);
        let largest = tracks
            .iter()
            .flat_map(|track| &track.keys)
            .map(|key| side(key.pose.scale))
            .fold(rest, f64::max);
        // Small pulses keep the resting size, so the image is not resampled while at rest.
        let density = if largest <= rest * 1.25 {
            rest
        } else {
            largest
        };
        let scale = scale * if density > 0.0 { density } else { 1.0 };

        let mut layer = Layer {
            id: element.get("id").map(str::to_string),
            image: None,
            origin,
            base,
            tracks,
            children: Vec::new(),
        };
        if nested {
            let mut inherited = inherited.to_vec();
            inherited.push(wrapper(element, &["visibility"]));
            layer.children = self.children(element, &inherited, scale)?;
        } else {
            layer.image = self.draw(vec![bare], inherited, scale)?;
        }
        Ok(Some(layer))
    }

    fn tree(&self, nodes: Vec<Element>, inherited: &[Element]) -> Result<usvg::Tree, String> {
        let mut content: Vec<Node> = nodes.into_iter().map(Node::Element).collect();
        for group in inherited.iter().rev() {
            let mut group = group.clone();
            group.children = content;
            content = vec![Node::Element(group)];
        }
        let [_, _, w, h] = self.view_box;
        let mut source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">"#
        );
        for element in &self.shared {
            element.write(&mut source);
        }
        for node in &content {
            if let Node::Element(element) = node {
                element.write(&mut source);
            }
        }
        source.push_str("</svg>");
        let resolvers = usvg::Resolvers {
            font: &self.fonts,
            ..usvg::Resolvers::default()
        };
        usvg::Tree::from_str(&source, &usvg::Options::default(), &resolvers)
            .map_err(|error| error.to_string())
    }

    fn shape_box(&self, element: &Element, inherited: &[Element]) -> Result<[f64; 4], String> {
        let bounds = self
            .tree(vec![element.clone()], inherited)?
            .root()
            .abs_bounding_box();
        Ok(bounds.map_or([0.0; 4], |b| {
            [b.x(), b.y(), b.width(), b.height()].map(f64::from)
        }))
    }

    fn draw(
        &mut self,
        nodes: Vec<Element>,
        inherited: &[Element],
        scale: f64,
    ) -> Result<Option<ImageRef>, String> {
        if nodes.is_empty() {
            return Ok(None);
        }
        let tree = self.tree(nodes, inherited)?;
        if !tree.root().has_children() {
            return Ok(None);
        }
        let Some(bounds) = tree.root().abs_layer_bounding_box() else {
            return Ok(None);
        };
        // Whole pixels, so neighbouring images meet without a seam.
        let left = (f64::from(bounds.left()) * scale).floor() - 1.0;
        let top = (f64::from(bounds.top()) * scale).floor() - 1.0;
        let width = (f64::from(bounds.right()) * scale).ceil() + 1.0 - left;
        let height = (f64::from(bounds.bottom()) * scale).ceil() + 1.0 - top;
        if width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
            return Err(format!("image too large: {width}x{height}"));
        }
        let mut pixmap =
            tiny_skia::Pixmap::new(width as u32, height as u32).ok_or("invalid image size")?;
        let transform = tiny_skia::Transform::from_translate(-left as f32, -top as f32)
            .pre_scale(scale as f32, scale as f32);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        if pixmap.data().iter().all(|byte| *byte == 0) {
            return Ok(None);
        }
        let png = pixmap.encode_png().map_err(|error| error.to_string())?;
        let file = format!("{}.png", self.images.len());
        self.images.push((file.clone(), png));
        Ok(Some(ImageRef {
            file,
            rect: [left, top, width, height].map(|side| side / scale),
        }))
    }
}

/// Still elements go to the renderer as is, which does not read transforms from CSS.
fn flatten_css_transform(element: &Element) -> Element {
    let mut flat = element.clone();
    if let Some(transform) = element.motion("transform") {
        let origin = motion::parse_origin(element.motion("transform-origin"), [0.0; 4], false);
        if let (Ok(pose), Ok([x, y])) = (motion::parse_transform(transform, [0.0; 4]), origin) {
            let [tx, ty] = pose.translate;
            let [sx, sy] = pose.scale;
            flat.set(
                "transform",
                format!(
                    "translate({} {}) rotate({}) scale({sx} {sy}) translate({} {})",
                    tx + x,
                    ty + y,
                    pose.rotate_deg,
                    -x,
                    -y
                ),
            );
        }
    }
    for node in &mut flat.children {
        if let Node::Element(child) = node {
            *child = flatten_css_transform(child);
        }
    }
    flat
}
