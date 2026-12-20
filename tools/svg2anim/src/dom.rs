//! A small owned SVG tree: parsed, cleaned and ready to cut into fragments.

use crate::css::{self, Declarations, Stylesheet, Subject};
use std::collections::HashMap;

const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";
/// Guards against `<use>` chains that multiply.
const MAX_ELEMENTS: usize = 50_000;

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

pub fn load(source: &str, warnings: &mut Vec<String>) -> Result<(Element, Stylesheet), String> {
    let document = roxmltree::Document::parse(source).map_err(|error| error.to_string())?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" {
        return Err("the root element is not <svg>".into());
    }
    let style: String = root
        .descendants()
        .filter(|node| node.tag_name().name() == "style")
        .flat_map(|node| node.children().filter_map(|child| child.text()))
        .collect();
    let sheet = Stylesheet::parse(&style, warnings);
    let mut element = read(root, &sheet, warnings);

    let mut targets = HashMap::new();
    collect_targets(&element, &mut targets);
    let mut budget = MAX_ELEMENTS;
    expand_uses(&mut element, &targets, &mut Vec::new(), &mut budget)?;
    Ok((element, sheet))
}

fn read(node: roxmltree::Node, sheet: &Stylesheet, warnings: &mut Vec<String>) -> Element {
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
        } else if name == "href" && !(value.starts_with('#') || value.starts_with("data:")) {
            warnings.push("dropped external reference".to_string());
        } else if name == "transform-origin" {
            // Weaker than any CSS, so it goes first.
            element.motion.push((name.to_string(), value.to_string()));
        } else if name != "style" && name != "class" {
            element.set(name, value.to_string());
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
    let mut styles = sheet.declarations_for(&path);
    styles.extend(css::declarations(node.attribute("style").unwrap_or("")));
    for (name, value) in styles {
        if value.contains("url(") && !value.contains("url(#") && !value.contains("url(\"#") {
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
                .push(Node::Element(read(child, sheet, warnings))),
        }
    }
    element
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
/// Symbols stay as they are: they carry their own viewport.
fn expand_uses(
    element: &mut Element,
    targets: &HashMap<String, Element>,
    open: &mut Vec<String>,
    budget: &mut usize,
) -> Result<(), String> {
    *budget = budget.checked_sub(1).ok_or("too many elements")?;
    let target = (element.tag == "use")
        .then(|| element.get("href")?.strip_prefix('#').map(str::to_string))
        .flatten();
    if let Some(id) = target
        && let Some(target) = targets
            .get(&id)
            .filter(|t| t.tag != "symbol" && t.tag != "svg")
    {
        if open.contains(&id) {
            return Err(format!("`{id}` uses itself"));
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
        expand_children(element, targets, open, budget)?;
        open.pop();
        return Ok(());
    }
    expand_children(element, targets, open, budget)
}

fn expand_children(
    element: &mut Element,
    targets: &HashMap<String, Element>,
    open: &mut Vec<String>,
    budget: &mut usize,
) -> Result<(), String> {
    for node in &mut element.children {
        if let Node::Element(child) = node {
            expand_uses(child, targets, open, budget)?;
        }
    }
    Ok(())
}
