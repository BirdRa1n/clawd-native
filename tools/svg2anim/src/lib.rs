//! Converts an animated SVG into still image layers plus timelines.
//!
//! Elements that move become layers. Everything between them is drawn once into a PNG.

mod css;
mod dom;
mod motion;
mod pictures;

use anim::{Clip, ImageRef, Layer, MAX_STEPS, Pose, Property, TICKS_PER_SECOND, Track};
use css::Stylesheet;
use dom::{Element, Node};
use resvg::{tiny_skia, usvg};
use std::collections::BTreeMap;
use std::path::Path;

/// Layers the player moves on its own, even when the SVG does not animate them.
const NAMED_LAYERS: [&str; 4] = ["eyes-js", "body-js", "shadow-js", "eyes-doze"];
const MAX_IMAGE_SIDE: f64 = 8192.0;
const CUT: &str = "art far outside the canvas was cut";
/// Never drawn where they stand; other elements point to them.
const DEFINITIONS: [&str; 9] = [
    "defs",
    "symbol",
    "clipPath",
    "mask",
    "filter",
    "linearGradient",
    "radialGradient",
    "pattern",
    "marker",
];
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

/// What a drawing may use at most.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub depth: usize,
    pub elements: usize,
    /// Decoded pixels of all output images together, and of each picture that is read.
    pub image_bytes: usize,
    /// Layers of the result, which the pet builds each time it shows the drawing.
    pub layers: usize,
    /// Poses of all tracks together, for one iteration of each.
    pub poses: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            depth: 256,
            elements: 50_000,
            image_bytes: 64 * 1024 * 1024,
            layers: 500,
            poses: 100_000.0,
        }
    }
}

/// `<image>` may read PNG and WebP files inside `folder`, and none without it.
pub fn convert(
    svg: &str,
    pixels_per_unit: f64,
    folder: Option<&Path>,
    limits: &Limits,
) -> Result<Output, ConvertError> {
    convert_at(svg, |_| pixels_per_unit, folder, limits, &[])
}

/// Like `convert`, with a resolution that depends on the viewBox of the drawing.
pub fn convert_at(
    svg: &str,
    pixels_per_unit: impl FnOnce([f64; 4]) -> f64,
    folder: Option<&Path>,
    limits: &Limits,
    anchors: &[String],
) -> Result<Output, ConvertError> {
    let mut warnings = Vec::new();
    let (root, sheet) = dom::load(svg, folder, limits, &mut warnings).map_err(ConvertError)?;
    let view_box = view_box(&root).map_err(ConvertError)?;
    let pixels_per_unit = pixels_per_unit(view_box);

    if Converter::animated(&root) || root.motion("transform").is_some() {
        warnings.push("animation or transform on the root <svg>".into());
    }
    let mut shared = Vec::new();
    collect_shared(&root, &mut shared, &mut warnings);
    let mut converter = Converter {
        sheet,
        view_box,
        shared,
        fonts: usvg::FontdbResolver::system(),
        images: Vec::new(),
        warnings,
        folder,
        canvas_pixels: [view_box[2] * pixels_per_unit, view_box[3] * pixels_per_unit],
        picture_bytes: limits.image_bytes,
        bytes_left: limits.image_bytes,
        layers_left: limits.layers,
        poses_left: limits.poses,
    };
    converter.shared = converter
        .shared
        .clone()
        .iter()
        .map(|element| converter.flatten(element))
        .collect::<Result<_, _>>()
        .map_err(ConvertError)?;
    let mut layer = Layer {
        id: None,
        image: None,
        origin: [0.0, 0.0],
        base: Pose {
            opacity: opacity(&root),
            ..Pose::IDENTITY
        },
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
    let mut found = BTreeMap::new();
    for id in anchors {
        let chain = converter.anchor(&root, id, &mut inherited.to_vec());
        if let Some(chain) = chain.map_err(ConvertError)?.flatten() {
            found.insert(id.clone(), chain);
        }
    }

    let mut warnings = converter.warnings;
    warnings.sort();
    warnings.dedup();
    Ok(Output {
        clip: Clip {
            version: 1,
            view_box,
            duration_ms: longest(&layer),
            root: layer,
            anchors: found,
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

fn opacity(element: &Element) -> f64 {
    element
        .get("opacity")
        .and_then(|text| text.parse::<f64>().ok())
        .map_or(1.0, |opacity| opacity.clamp(0.0, 1.0))
}

/// Definitions every fragment may point to.
fn collect_shared(element: &Element, shared: &mut Vec<Element>, warnings: &mut Vec<String>) {
    for child in element.elements() {
        if DEFINITIONS.contains(&child.tag.as_str()) {
            warn_animated_definition(child, warnings);
            shared.push(child.clone());
        } else {
            collect_shared(child, shared, warnings);
        }
    }
}

/// `<defs>` itself is fine: whatever `<use>` takes from it was already copied out.
fn warn_animated_definition(element: &Element, warnings: &mut Vec<String>) {
    if element.tag != "defs" && DEFINITIONS.contains(&element.tag.as_str()) {
        if Converter::has(element, Converter::animated) {
            warnings.push(format!("animation inside <{}> stays still", element.tag));
        }
        return;
    }
    for child in element.elements() {
        warn_animated_definition(child, warnings);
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

/// The element as it is drawn before it is placed.
fn bare(element: &Element) -> Element {
    let mut bare = element.clone();
    for name in ["transform", "opacity", "visibility"] {
        bare.remove(name);
    }
    bare.motion.clear();
    bare
}

struct Placed {
    origin: [f64; 2],
    base: Pose,
    tracks: Vec<Track>,
}

struct Converter<'a> {
    sheet: Stylesheet,
    view_box: [f64; 4],
    shared: Vec<Element>,
    fonts: usvg::FontdbResolver,
    images: Vec<(String, Vec<u8>)>,
    warnings: Vec<String>,
    folder: Option<&'a Path>,
    canvas_pixels: [f64; 2],
    picture_bytes: usize,
    /// What the output images may still take.
    bytes_left: usize,
    layers_left: usize,
    poses_left: f64,
}

impl Converter<'_> {
    fn animated(element: &Element) -> bool {
        element
            .motion
            .iter()
            .any(|(name, _)| name.starts_with("animation"))
    }

    fn moves(element: &Element) -> bool {
        let named = |id| NAMED_LAYERS.contains(&id);
        element.get("id").is_some_and(named) || Self::animated(element)
    }

    /// Whether any descendant that is drawn in place passes the test.
    fn has(element: &Element, test: fn(&Element) -> bool) -> bool {
        element
            .elements()
            .filter(|child| !DEFINITIONS.contains(&child.tag.as_str()))
            .any(|child| test(child) || Self::has(child, test))
    }

    fn has_moving(element: &Element) -> bool {
        Self::has(element, Self::moves)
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
            if DEFINITIONS.contains(&child.tag.as_str()) {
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
        let nodes = elements.iter().map(|e| (*e).clone()).collect();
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
        if nested && element.tag == "svg" {
            self.warnings
                .push("animated parts inside a nested <svg> stay still".into());
            nested = false;
        }

        let bare = bare(element);
        let Some(Placed {
            origin,
            base,
            tracks,
        }) = self.placed(element, &bare, inherited)?
        else {
            // Cannot be a layer transform, so draw it in place and keep it still.
            return self.still_layer(&[element], inherited, scale);
        };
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

        self.layers_left = (self.layers_left.checked_sub(1)).ok_or("too many moving parts")?;
        for track in &tracks {
            let ticks = track.duration_ms / 1000.0 * TICKS_PER_SECOND;
            self.poses_left -= ticks.min(MAX_STEPS) + track.keys.len() as f64;
        }
        if self.poses_left < 0.0 {
            return Err("too much motion".into());
        }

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

    /// Where the element is and how it moves. `None` if a layer cannot be placed like that.
    fn placed(
        &mut self,
        element: &Element,
        bare: &Element,
        inherited: &[Element],
    ) -> Result<Option<Placed>, String> {
        let reference = self.reference(element, bare, inherited)?;
        let origin = motion::parse_origin(
            element.motion("transform-origin"),
            reference,
            is_fill_box(element),
        )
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
                self.warnings.push(reason);
                return Ok(None);
            }
        };
        base.opacity = opacity(element);
        if element.get("visibility").is_some_and(|v| v != "visible") {
            base.opacity = 0.0;
        }
        let tracks = motion::tracks(element, &self.sheet, &base, reference, &mut self.warnings);
        Ok(Some(Placed {
            origin,
            base,
            tracks,
        }))
    }

    /// The layers around the first element with this ID, and its own, without their drawings:
    /// what is put inside the last one moves with the element. The outer `None` is that it is
    /// not below `around`; the inner one, that its motion cannot be followed.
    fn anchor(
        &mut self,
        around: &Element,
        id: &str,
        inherited: &mut Vec<Element>,
    ) -> Result<Option<Option<Vec<Layer>>>, String> {
        for element in around.elements() {
            if DEFINITIONS.contains(&element.tag.as_str()) {
                continue;
            }
            let is_it = element.get("id") == Some(id);
            let mut chain = Vec::new();
            if !is_it {
                inherited.push(wrapper(element, &["visibility"]));
                let inner = self.anchor(element, id, inherited)?;
                inherited.pop();
                match inner {
                    None => continue,
                    Some(None) => return Ok(Some(None)),
                    Some(Some(inner)) => chain = inner,
                }
                // What is inside these stays still, or is placed another way.
                let holds = ["clip-path", "mask", "filter"];
                if element.tag == "svg" || holds.iter().any(|name| element.get(name).is_some()) {
                    return Ok(Some(None));
                }
            }
            if element.get("display") == Some("none") {
                return Ok(Some(None));
            }
            let Some(mut placed) = self.placed(element, &bare(element), inherited)? else {
                return Ok(Some(None));
            };
            placed.base.opacity = 1.0;
            placed.tracks.retain(|t| t.property == Property::Transform);
            let own = (element.get("id")).filter(|id| NAMED_LAYERS.contains(id));
            let moves = placed.base != Pose::IDENTITY || !placed.tracks.is_empty();
            if own.is_some() || moves {
                let layer = Layer {
                    id: own.map(str::to_string),
                    image: None,
                    origin: placed.origin,
                    base: placed.base,
                    tracks: placed.tracks,
                    children: Vec::new(),
                };
                chain.insert(0, layer);
            }
            return Ok(Some(Some(chain)));
        }
        Ok(None)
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
            image_href: pictures::resolver(self.folder, self.picture_bytes),
        };
        usvg::Tree::from_str(&source, &usvg::Options::default(), &resolvers)
            .map_err(|error| error.to_string())
    }

    /// Box that percentages and keywords of a transform refer to.
    fn reference(
        &mut self,
        element: &Element,
        bare: &Element,
        inherited: &[Element],
    ) -> Result<[f64; 4], String> {
        if !is_fill_box(element) {
            return Ok(self.view_box);
        }
        let bare = self.flatten(bare)?;
        let bounds = self.tree(vec![bare], inherited)?.root().abs_bounding_box();
        Ok(bounds.map_or([0.0; 4], |b| {
            [b.x(), b.y(), b.width(), b.height()].map(f64::from)
        }))
    }

    /// Writes CSS transforms as attributes, the only form the renderer reads.
    fn flatten(&mut self, element: &Element) -> Result<Element, String> {
        let mut flat = element.clone();
        for node in &mut flat.children {
            if let Node::Element(child) = node {
                *child = self.flatten(child)?;
            }
        }
        let origin = element.motion("transform-origin");
        let placed = match (element.motion("transform"), element.get("transform")) {
            (Some(css), _) => css,
            (None, Some(attribute)) if origin.is_some() => attribute,
            _ => return Ok(flat),
        };
        flat.motion.clear();
        flat.remove("transform");
        let reference = self.reference(element, &flat, &[])?;
        let pose = motion::parse_transform(placed, reference);
        let origin = motion::parse_origin(origin, reference, is_fill_box(element));
        match pose.and_then(|pose| Ok((pose, origin?))) {
            Ok((pose, [x, y])) => {
                let [tx, ty] = pose.translate;
                let [sx, sy] = pose.scale;
                let turn = pose.rotate_deg;
                let (tx, ty) = (tx + x, ty + y);
                flat.set(
                    "transform",
                    format!(
                        "translate({tx} {ty}) rotate({turn}) scale({sx} {sy}) translate({} {})",
                        -x, -y
                    ),
                );
            }
            Err(reason) => self.warnings.push(reason),
        }
        Ok(flat)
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
        let nodes = nodes
            .iter()
            .map(|node| self.flatten(node))
            .collect::<Result<_, _>>()?;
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
        let [left, width, top, height] = if width.max(height) > MAX_IMAGE_SIDE {
            // Five canvases around the middle one are more than a window shows.
            let [x, y, ..] = self.view_box;
            let [across, down] = self.canvas_pixels;
            self.warnings.push(CUT.into());
            let cut = |from: f64, size: f64, start: f64, canvas: f64| {
                let canvas = canvas.min(MAX_IMAGE_SIDE / 5.0);
                let first = from.max((start - 2.0 * canvas).floor());
                let last = (from + size).min((start + 3.0 * canvas).ceil());
                [first, last - first]
            };
            let [left, width] = cut(left, width, x * scale, across);
            let [top, height] = cut(top, height, y * scale, down);
            if width <= 0.0 || height <= 0.0 {
                return Ok(None);
            }
            [left, width, top, height]
        } else {
            [left, width, top, height]
        };
        let bytes = width * height * 4.0;
        if bytes > self.bytes_left as f64 {
            return Err("the images take too much memory".into());
        }
        self.bytes_left -= bytes as usize;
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

fn is_fill_box(element: &Element) -> bool {
    element.motion("transform-box") == Some("fill-box")
}
