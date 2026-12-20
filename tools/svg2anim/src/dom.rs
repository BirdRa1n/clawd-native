//! A small owned SVG tree: parsed, cleaned and ready to cut into fragments.

use crate::css::{Declarations, Stylesheet, Subject};
use crate::{Limits, pictures};
use std::collections::HashMap;
use std::path::Path;

const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";

#[derive(Clone, Default)]
pub struct Element {
    pub tag: String,
    pub attributes: Vec<(String, String)>,
    /// CSS that is not a drawing attribute: animation, transform origin and CSS transform.
    pub motion: Declarations,
    pub children: Vec<Node>,
}

#[derive(Clone)]
pub enum Node {
    Element(Element),
    Text(String),
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(own, _)| own == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn set(&mut self, name: &str, value: String) {
        self.remove(name);
        self.attributes.push((name.to_string(), value));
    }

    pub fn remove(&mut self, name: &str) {
        self.attributes.retain(|(own, _)| own != name);
    }

    pub fn motion(&self, name: &str) -> Option<&str> {
        self.motion
            .iter()
            .rfind(|(own, _)| own == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|node| match node {
            Node::Element(element) => Some(element),
            Node::Text(_) => None,
        })
    }

    pub fn write(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.tag);
        for (name, value) in &self.attributes {
            out.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }
        out.push('>');
        for node in &self.children {
            match node {
                Node::Element(element) => element.write(out),
                Node::Text(text) => out.push_str(&escape(text)),
            }
        }
        out.push_str(&format!("</{}>", self.tag));
    }
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn load(
    source: &str,
    folder: Option<&Path>,
    limits: &Limits,
    warnings: &mut Vec<String>,
) -> Result<(Element, Stylesheet), String> {
    let source = without_document_type(source);
    let document = roxmltree::Document::parse(&source).map_err(|error| error.to_string())?;
    let root = document.root_element();
    check_size(root, limits)?;
    if root.tag_name().name() != "svg" {
        return Err("the root element is not <svg>".into());
    }
    let style: String = root
        .descendants()
        .filter(|node| node.tag_name().name() == "style")
        .flat_map(|node| node.children().filter_map(|child| child.text()))
        .collect();
    let sheet = Stylesheet::parse(&style, warnings);
    let mut element = read(root, &sheet, folder, warnings);

    let mut targets = HashMap::new();
    collect_targets(&element, &mut targets);
    // `<use>` chains can multiply.
    let mut left = *limits;
    expand_uses(&mut element, &targets, &mut Vec::new(), &mut left)
        .map_err(|error| error.unwrap_or_else(|| too_deep(limits)))?;
    Ok((element, sheet))
}

/// Drawing programs write a document type. The parser refuses them all, because of entities, so
/// the harmless kind is removed.
fn without_document_type(source: &str) -> String {
    let found = source.find("<!DOCTYPE").and_then(|start| {
        let end = start + source[start..].find('>')?;
        (!source[start..end].contains('[')).then_some((start, end))
    });
    match found {
        Some((start, end)) => format!("{}{}", &source[..start], &source[end + 1..]),
        None => source.to_string(),
    }
}

fn too_deep(limits: &Limits) -> String {
    format!("more than {} nested elements", limits.depth)
}

/// Without recursion, unlike everything after it.
fn check_size(root: roxmltree::Node, limits: &Limits) -> Result<(), String> {
    let mut depths = HashMap::new();
    for node in root.descendants().filter(|node| node.is_element()) {
        let around = node.parent().and_then(|parent| depths.get(&parent.id()));
        let depth = around.copied().unwrap_or(0) + 1;
        if depth > limits.depth {
            return Err(too_deep(limits));
        }
        depths.insert(node.id(), depth);
    }
    if depths.len() > limits.elements {
        return Err("too many elements".into());
    }
    Ok(())
}

fn read(
    node: roxmltree::Node,
    sheet: &Stylesheet,
    folder: Option<&Path>,
    warnings: &mut Vec<String>,
) -> Element {
    let mut element = Element {
        tag: node.tag_name().name().to_string(),
        ..Element::default()
    };
    for attribute in node.attributes() {
        let name = attribute.name();
        let value = attribute.value();
        match attribute.namespace() {
            None => {}
            Some(XLINK) if name == "href" => {}
            Some(_) => continue,
        }
        if name.to_ascii_lowercase().starts_with("on") {
            warnings.push(format!("dropped event attribute `{name}`"));
        } else if name == "href"
            && !value.starts_with('#')
            && !(element.tag == "image" && pictures::is_allowed(value, folder))
        {
            warnings.push("dropped external reference".to_string());
        } else if name == "transform-origin" {
            // Weaker than any CSS, so it goes first.
            element.motion.push((name.to_string(), value.to_string()));
        } else if name != "style" && name != "class" {
            element.set(name, local_references(value));
        }
    }

    let lineage: Vec<_> = node.ancestors().filter(|n| n.is_element()).collect();
    let path: Vec<Subject> = lineage
        .iter()
        .rev()
        .map(|n| Subject {
            tag: n.tag_name().name(),
            id: n.attribute("id"),
            class: n.attribute("class").unwrap_or(""),
        })
        .collect();
    let own = node.attribute("style").unwrap_or("");
    for (name, value) in sheet.declarations_for(&path, own) {
        let value = local_references(&value);
        if value.replace("url(#", "").contains("url(") {
            warnings.push("dropped external reference".to_string());
        } else if value.contains("var(") {
            warnings.push(format!("unsupported `var()` in `{name}`"));
        } else if name.starts_with("animation") || name.starts_with("transform") {
            element.motion.push((name, value));
        } else if !name.starts_with("--") {
            element.set(&name, value);
        }
    }

    for child in node.children() {
        if child.is_text() {
            element
                .children
                .push(Node::Text(child.text().unwrap_or("").to_string()));
            continue;
        }
        if !child.is_element() || child.tag_name().namespace() != Some(SVG) {
            continue;
        }
        match child.tag_name().name() {
            "style" | "title" | "desc" | "metadata" => {}
            name @ ("script" | "foreignObject") => warnings.push(format!("dropped <{name}>")),
            name @ ("animate" | "animateTransform" | "animateMotion" | "set") => {
                warnings.push(format!("unsupported SMIL <{name}>"));
            }
            _ => element
                .children
                .push(Node::Element(read(child, sheet, folder, warnings))),
        }
    }
    element
}

/// `url('#id')` as `url(#id)`, the only form the renderer reads.
fn local_references(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("url(") {
        let (before, after) = rest.split_at(start + 4);
        out.push_str(before);
        let end = after.find(')').unwrap_or(after.len());
        let target = after[..end].trim().trim_matches(['"', '\'']);
        out.push_str(target);
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn collect_targets(element: &Element, targets: &mut HashMap<String, Element>) {
    if let Some(id) = element.get("id") {
        targets
            .entry(id.to_string())
            .or_insert_with(|| element.clone());
    }
    for child in element.elements() {
        collect_targets(child, targets);
    }
}

/// Replaces `<use>` with a copy, so animations inside the target become visible to the converter.
/// Symbols stay as they are: they carry their own viewport. The error is `None` when too deep.
fn expand_uses(
    element: &mut Element,
    targets: &HashMap<String, Element>,
    open: &mut Vec<String>,
    left: &mut Limits,
) -> Result<(), Option<String>> {
    left.elements = (left.elements.checked_sub(1)).ok_or(Some("too many elements".into()))?;
    let target = (element.tag == "use")
        .then(|| element.get("href")?.strip_prefix('#').map(str::to_string))
        .flatten();
    if let Some(id) = target
        && let Some(target) = targets
            .get(&id)
            .filter(|t| t.tag != "symbol" && t.tag != "svg")
    {
        if open.contains(&id) {
            return Err(Some(format!("`{id}` uses itself")));
        }
        let position = |name| {
            element
                .get(name)
                .unwrap_or("0")
                .trim_end_matches("px")
                .to_string()
        };
        let shift = format!("translate({} {})", position("x"), position("y"));
        let mut copy = target.clone();
        copy.remove("id");
        let mut moved = Element {
            tag: "g".into(),
            children: vec![Node::Element(copy)],
            ..Element::default()
        };
        moved.set("transform", shift);
        element.tag = "g".into();
        for name in ["href", "x", "y", "width", "height"] {
            element.remove(name);
        }
        element.children = vec![Node::Element(moved)];
        open.push(id);
        expand_children(element, targets, open, left)?;
        open.pop();
        return Ok(());
    }
    expand_children(element, targets, open, left)
}

fn expand_children(
    element: &mut Element,
    targets: &HashMap<String, Element>,
    open: &mut Vec<String>,
    left: &mut Limits,
) -> Result<(), Option<String>> {
    left.depth = left.depth.checked_sub(1).ok_or(None)?;
    for node in &mut element.children {
        if let Node::Element(child) = node {
            expand_uses(child, targets, open, left)?;
        }
    }
    left.depth += 1;
    Ok(())
}
