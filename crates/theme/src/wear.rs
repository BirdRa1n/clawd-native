// Adapted from src/pet-customization-catalog.js, src/pet-accessory-descriptor.js,
// src/theme-schema.js and src/holiday-accessory.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! What the pet wears. A theme says where each of its drawings holds a hat and something in the
//! mouth; the accessories themselves are the app's own drawings.

use crate::Theme;
use anim::{Clip, Layer, Pose};
use clawd_core::Surprise;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Farther than this from the drawing's zero, or wider, is a mistake.
const FARTHEST: f64 = 8192.0;
const WIDEST: f64 = 4096.0;
/// More of them would only make the conversion slower.
const MOST_TARGETS: usize = 32;
const MOST_LETTERS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessory {
    CowboyHat,
    WesternCowboyHat,
    PartyHat,
    WizardHat,
    TopHat,
    SantaHat,
    PumpkinHat,
    Halo,
    Cigarette,
}

impl Accessory {
    pub const ALL: [Self; 9] = [
        Self::CowboyHat,
        Self::WesternCowboyHat,
        Self::PartyHat,
        Self::WizardHat,
        Self::TopHat,
        Self::SantaHat,
        Self::PumpkinHat,
        Self::Halo,
        Self::Cigarette,
    ];

    /// As the settings and the themes write it.
    pub fn id(self) -> &'static str {
        match self {
            Self::CowboyHat => "cowboy-hat",
            Self::WesternCowboyHat => "western-cowboy-hat",
            Self::PartyHat => "party-hat",
            Self::WizardHat => "wizard-hat",
            Self::TopHat => "top-hat",
            Self::SantaHat => "santa-hat",
            Self::PumpkinHat => "pumpkin-hat",
            Self::Halo => "halo",
            Self::Cigarette => "cigarette",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|accessory| accessory.id() == id)
    }

    /// On the head. The others go in the mouth.
    pub fn is_hat(self) -> bool {
        self != Self::Cigarette
    }

    /// Its width, as a share of the width the theme gives, and how much lower it sits.
    fn fit(self) -> [f64; 2] {
        match self {
            Self::CowboyHat | Self::Cigarette => [1.0, 0.0],
            Self::WesternCowboyHat => [1.0625, -0.5],
            Self::PartyHat => [0.7, 0.3],
            Self::WizardHat => [0.95, 0.3],
            Self::TopHat => [0.88, 0.2],
            Self::SantaHat => [1.0, 0.2],
            Self::PumpkinHat => [0.85, 0.4],
            Self::Halo => [1.15, -1.4],
        }
    }
}

/// What the pet has on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Worn {
    pub head: Option<Accessory>,
    pub mouth: Option<Accessory>,
}

impl Worn {
    /// In the order they are drawn.
    pub fn all(self) -> impl Iterator<Item = Accessory> {
        self.mouth.into_iter().chain(self.head)
    }
}

/// The hat of a holiday, by the local month and day.
pub fn holiday(month: u32, day: u32) -> Option<Accessory> {
    match (month, day) {
        (10, 28..=31) | (11, 1) => Some(Accessory::PumpkinHat),
        (12, 22..=27) => Some(Accessory::SantaHat),
        (12, 31) | (1, 1..=2) => Some(Accessory::PartyHat),
        _ => None,
    }
}

/// The accessory stands on `base_y`, with `cx` in its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Frame {
    cx: f64,
    base_y: f64,
    width: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Follow {
    id: String,
    /// In the units of the element it follows.
    frame: Frame,
    /// Where the element is drawn the other way around, the accessory is not.
    unreflected: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Place {
    Hidden,
    Seen {
        still: Frame,
        follow: Option<Follow>,
        behind: bool,
    },
}

/// Where a theme's drawings hold one kind of accessory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attachments {
    default: Option<Place>,
    /// For the drawings of mini mode.
    mini: Option<Place>,
    files: BTreeMap<String, Place>,
    /// By the accessory's ID, before `files`.
    items: BTreeMap<String, BTreeMap<String, Place>>,
}

/// `None` if the theme has none, or if any of them makes no sense.
pub(crate) fn attachments(raw: Option<&Value>) -> Option<Attachments> {
    let raw = raw?.as_object()?;
    let section = |name| match raw.get(name) {
        None => Some(None),
        Some(place) => read_place(place).map(Some),
    };
    let found = Attachments {
        default: section("default")?,
        mini: section("mini")?,
        files: match raw.get("files") {
            None => BTreeMap::new(),
            Some(files) => read_files(files)?,
        },
        items: match raw.get("itemOverrides") {
            None => BTreeMap::new(),
            Some(items) => (items.as_object()?.iter())
                .map(|(id, item)| Some((id.clone(), read_files(item.get("files")?)?)))
                .collect::<Option<_>>()?,
        },
    };
    let any = found.default.is_some() || !found.files.is_empty();
    (any && found.targets().len() <= MOST_TARGETS).then_some(found)
}

fn read_files(raw: &Value) -> Option<BTreeMap<String, Place>> {
    let files = raw.as_object()?.iter();
    files
        .map(|(file, place)| Some((file.clone(), read_place(place)?)))
        .collect()
}

fn read_place(raw: &Value) -> Option<Place> {
    let raw = raw.as_object()?;
    if let Some(visibility) = raw.get("visibility") {
        return (visibility == "hidden").then_some(Place::Hidden);
    }
    Some(Place::Seen {
        still: read_frame(raw.get("staticFrame")?)?,
        follow: match raw.get("followTarget") {
            None => None,
            Some(follow) => Some(read_follow(follow.as_object()?)?),
        },
        behind: raw.get("behindPet") == Some(&Value::Bool(true)),
    })
}

fn read_follow(raw: &Map<String, Value>) -> Option<Follow> {
    let id = raw.get("id")?.as_str()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "_.:-".contains(c);
    let starts = |c: char| c.is_ascii_alphabetic() || c == '_';
    let safe = id.starts_with(starts) && id.len() <= MOST_LETTERS && id.chars().all(plain);
    let unreflected = match raw.get("normalizeReflection") {
        None => false,
        Some(axis) if axis == "x" => true,
        Some(_) => return None,
    };
    safe.then_some(())?;
    Some(Follow {
        id: id.to_string(),
        frame: read_frame(raw.get("frame")?)?,
        unreflected,
    })
}

fn read_frame(raw: &Value) -> Option<Frame> {
    let side = |name| raw.get(name).and_then(Value::as_f64);
    let frame = Frame {
        cx: side("cx")?,
        base_y: side("baseY")?,
        width: side("width")?,
    };
    let near = frame.cx.abs() <= FARTHEST && frame.base_y.abs() <= FARTHEST;
    (near && frame.width > 0.0 && frame.width <= WIDEST).then_some(frame)
}

impl Attachments {
    /// The elements that accessories follow.
    fn targets(&self) -> BTreeSet<&str> {
        let places = self.files.values();
        let places = places.chain(self.items.values().flat_map(BTreeMap::values));
        places
            .filter_map(|place| match place {
                Place::Seen { follow, .. } => Some(follow.as_ref()?.id.as_str()),
                Place::Hidden => None,
            })
            .collect()
    }

    fn place(&self, accessory: Accessory, file: &str, is_mini: bool) -> Option<&Place> {
        let own = self.items.get(accessory.id());
        let own = own.and_then(|files| files.get(file));
        let shared = if is_mini { &self.mini } else { &self.default };
        own.or_else(|| self.files.get(file)).or(shared.as_ref())
    }
}

impl Theme {
    fn attachments_of(&self, accessory: Accessory) -> Option<&Attachments> {
        if accessory.is_hat() {
            self.accessories.as_ref()
        } else {
            self.mouth_accessories.as_ref()
        }
    }

    fn place_of(&self, accessory: Accessory, file: &str) -> Option<&Place> {
        let mini = self.mini_mode.iter();
        let mut mini = mini.flat_map(|mini| mini.states.values().flatten());
        let is_mini = mini.any(|own| own == file);
        let places = self.attachments_of(accessory)?;
        places.place(accessory, file, is_mini)
    }

    /// The IDs of the elements to keep the motion of, for `Clip::anchors`.
    pub(crate) fn targets(&self) -> Vec<String> {
        let both = [&self.accessories, &self.mouth_accessories];
        let all: BTreeSet<&str> = (both.into_iter().flatten())
            .flat_map(Attachments::targets)
            .collect();
        all.into_iter().map(String::from).collect()
    }

    /// Puts an accessory on the pet's drawing `file`: a layer over it, or behind it, that moves
    /// with what the theme tells it to follow. `its` is the accessory's drawing, from `folder`.
    /// A drawing without a place for it stays as it was. Returns where it is at rest, in the
    /// theme's units.
    pub fn dress(
        &self,
        pet: &mut Clip,
        file: &str,
        accessory: Accessory,
        its: &Clip,
        folder: &Path,
    ) -> Option<[f64; 4]> {
        let Some(Place::Seen {
            still,
            follow,
            behind,
        }) = self.place_of(accessory, file)
        else {
            return None;
        };
        let followed = (follow.as_ref())
            .and_then(|follow| Some((follow, pet.anchors.get(&follow.id)?.as_slice())));
        let (pose, chain) = match followed {
            Some((follow, chain)) => {
                let turned: f64 = chain
                    .iter()
                    .map(|l| l.base.scale[0] * l.base.scale[1])
                    .product();
                let turned = follow.unreflected && turned < 0.0;
                (stand(accessory, follow.frame, its.view_box, turned), chain)
            }
            None => {
                let frame = in_units(*still, self.view_box_of(file), pet.view_box);
                // What the units change, changes the accessory's own offset too.
                let unit = frame.width / still.width;
                let mut pose = stand(accessory, frame, its.view_box, false);
                pose.translate[1] += accessory.fit()[1] * (unit - 1.0);
                (pose, &[][..])
            }
        };
        let mut worn = Layer {
            base: pose,
            ..its.root.clone()
        };
        from_folder(&mut worn, folder);
        for around in chain.iter().rev() {
            worn = Layer {
                children: vec![worn],
                ..around.clone()
            };
        }
        let at = if *behind { 0 } else { pet.root.children.len() };
        pet.root.children.insert(at, worn);
        pet.duration_ms = pet.duration_ms.max(its.duration_ms);
        let rest = stand(accessory, *still, its.view_box, false);
        let [x, y, w, h] = its.view_box;
        let [unit, _] = rest.scale;
        let [left, top] = rest.translate;
        Some([left + x * unit, top + y * unit, w * unit, h * unit])
    }

    /// What may play while the pet is idle with these on.
    pub fn surprises(&self, worn: Worn) -> Vec<Surprise> {
        let wears = |asks: &[String; 2]| {
            let has = [worn.head, worn.mouth].map(|own| own.map(Accessory::id));
            has.iter().zip(asks).all(|(own, ask)| *own == Some(ask))
        };
        (self.idle_surprises.iter())
            .filter(|(asks, _)| wears(asks))
            .map(|(_, surprise)| surprise.clone())
            .collect()
    }
}

fn from_folder(layer: &mut Layer, folder: &Path) {
    if let Some(image) = &mut layer.image {
        image.file = folder.join(&image.file).to_string_lossy().into_owned();
    }
    for child in &mut layer.children {
        from_folder(child, folder);
    }
}

fn stand(accessory: Accessory, frame: Frame, [x, y, w, h]: [f64; 4], turned: bool) -> Pose {
    let [share, lower] = accessory.fit();
    let width = frame.width * share;
    let unit = width / w;
    let left = frame.cx - width / 2.0;
    let top = frame.base_y + lower - h * unit;
    let (across, left) = if turned {
        (-unit, left + width + x * unit)
    } else {
        (unit, left - x * unit)
    };
    Pose {
        translate: [left, top - y * unit],
        scale: [across, unit],
        ..Pose::IDENTITY
    }
}

/// A place in the theme's canvas, in the units of a drawing that may have others.
fn in_units(frame: Frame, [x, y, w, h]: [f64; 4], [to_x, to_y, to_w, to_h]: [f64; 4]) -> Frame {
    let unit = (to_w / w).min(to_h / h);
    let left = to_x + (to_w - w * unit) / 2.0;
    let top = to_y + (to_h - h * unit) / 2.0;
    Frame {
        cx: left + (frame.cx - x) * unit,
        base_y: top + (frame.base_y - y) * unit,
        width: frame.width * unit,
    }
}
