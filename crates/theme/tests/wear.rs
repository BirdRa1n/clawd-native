//! What the pet wears: which accessories there are, where a theme lets them sit, and the
//! holidays.

use anim::{Clip, ImageRef, Layer, Pose};
use std::collections::BTreeMap;
use std::path::Path;
use theme::{Accessory, Theme, Worn, holiday};

fn layer() -> Layer {
    Layer {
        id: None,
        image: None,
        origin: [0.0, 0.0],
        base: Pose::IDENTITY,
        tracks: Vec::new(),
        children: Vec::new(),
    }
}

fn clip(view_box: [f64; 4]) -> Clip {
    let image = ImageRef {
        file: "0.png".into(),
        rect: view_box,
    };
    let drawn = Layer {
        image: Some(image),
        ..layer()
    };
    Clip {
        version: 1,
        view_box,
        duration_ms: 0.0,
        root: Layer {
            children: vec![drawn],
            ..layer()
        },
        anchors: BTreeMap::new(),
    }
}

const PET: [f64; 4] = [-15.0, -25.0, 45.0, 45.0];
const HAT: [f64; 4] = [0.0, 0.0, 16.0, 8.0];

fn theme(accessories: &str) -> Theme {
    let json = format!(
        r#"{{"schemaVersion": 1, "name": "Pet", "version": "1.0.0",
        "viewBox": {{"x": -15, "y": -25, "width": 45, "height": 45}},
        "states": {{"idle": ["idle.svg"], "working": ["work.svg"], "thinking": ["think.svg"], "sleeping": ["idle.svg"]}},
        "sleepSequence": {{"mode": "direct"}},
        "customization": {{"accessories": {accessories}}}}}"#
    );
    theme::parse("pet", &json).unwrap()
}

fn dressed(theme: &Theme, file: &str, hat: Accessory, pet: &Clip) -> Clip {
    let mut pet = pet.clone();
    theme.dress(&mut pet, file, hat, &clip(HAT), Path::new("/hats/x"));
    pet
}

const STILL: &str =
    r#"{"files": {"idle.svg": {"staticFrame": {"cx": 7.5, "baseY": 6.5, "width": 16}}}}"#;

#[test]
fn a_hat_stands_on_its_base_over_everything() {
    let after = dressed(&theme(STILL), "idle.svg", Accessory::CowboyHat, &clip(PET));
    assert_eq!(after.root.children.len(), 2);
    let hat = &after.root.children[1];
    // 16 wide around 7.5, and 8 high above 6.5.
    assert_eq!(hat.base.translate, [-0.5, -1.5]);
    assert_eq!(hat.base.scale, [1.0, 1.0]);
    let image = hat.children[0].image.as_ref().unwrap();
    assert_eq!(Path::new(&image.file), Path::new("/hats/x/0.png"));
}

#[test]
fn a_hat_can_be_clicked() {
    let theme = theme(STILL);
    let mut pet = clip(PET);
    let hats = Path::new("/hats/x");
    let area = theme.dress(&mut pet, "idle.svg", Accessory::CowboyHat, &clip(HAT), hats);
    assert_eq!(area, Some([-0.5, -1.5, 16.0, 8.0]));
    let state = clawd_core::State::Idle;
    let body = theme.hit_rect(state, "idle.svg", 450.0);
    let both = theme.hit_rect_wearing(state, "idle.svg", 450.0, area);
    assert!(both[1] < body[1], "{both:?} {body:?}");
    assert!((both[1] + both[3] - body[1] - body[3]).abs() < 1e-9);
    assert_eq!(theme.hit_rect_wearing(state, "idle.svg", 450.0, None), body);
}

#[test]
fn each_hat_has_its_own_size_and_height() {
    let after = dressed(&theme(STILL), "idle.svg", Accessory::Halo, &clip(PET));
    let hat = &after.root.children[1];
    let width = 16.0 * 1.15;
    assert!((hat.base.scale[0] - width / 16.0).abs() < 1e-9);
    assert!((hat.base.translate[1] - (6.5 - 1.4 - width / 2.0)).abs() < 1e-9);
}

#[test]
fn a_drawing_without_a_place_shows_no_hat() {
    let places = r#"{"files": {"idle.svg": {"visibility": "hidden"}}}"#;
    for (places, file) in [(places, "idle.svg"), (STILL, "work.svg")] {
        let after = dressed(&theme(places), file, Accessory::TopHat, &clip(PET));
        assert_eq!(after, clip(PET), "{file}");
    }
}

#[test]
fn a_hat_can_have_its_own_place_and_others_share_one() {
    let places = r#"{"default": {"staticFrame": {"cx": 0, "baseY": 0, "width": 16}},
        "itemOverrides": {"top-hat": {"files": {"idle.svg": {"visibility": "hidden"}}}}}"#;
    let theme = theme(places);
    let of = |hat| {
        dressed(&theme, "idle.svg", hat, &clip(PET))
            .root
            .children
            .len()
    };
    assert_eq!([of(Accessory::TopHat), of(Accessory::CowboyHat)], [1, 2]);
}

const FOLLOWS: &str = r#"{"files": {"idle.svg": {
    "staticFrame": {"cx": 0, "baseY": 0, "width": 16},
    "followTarget": {"id": "torso", "normalizeReflection": "x",
        "frame": {"cx": 8, "baseY": 20, "width": 32}}}}}"#;

#[test]
fn a_hat_follows_what_it_sits_on() {
    let mut pet = clip(PET);
    let step = |x| Layer {
        base: Pose {
            translate: [x, 0.0],
            ..Pose::IDENTITY
        },
        ..layer()
    };
    pet.anchors
        .insert("torso".into(), vec![step(3.0), step(4.0)]);
    let after = dressed(&theme(FOLLOWS), "idle.svg", Accessory::CowboyHat, &pet);
    let outer = &after.root.children[1];
    let inner = &outer.children[0];
    let hat = &inner.children[0];
    assert_eq!(outer.base.translate, [3.0, 0.0]);
    assert_eq!(inner.base.translate, [4.0, 0.0]);
    assert_eq!(hat.base.scale, [2.0, 2.0]);
    assert_eq!(hat.base.translate, [-8.0, 4.0]);
}

#[test]
fn a_hat_stays_still_when_there_is_nothing_to_follow() {
    let after = dressed(
        &theme(FOLLOWS),
        "idle.svg",
        Accessory::CowboyHat,
        &clip(PET),
    );
    assert_eq!(after.root.children[1].base.scale, [1.0, 1.0]);
}

#[test]
fn a_reflected_place_does_not_turn_the_drawing_around() {
    let mut pet = clip(PET);
    let mut mirror = layer();
    mirror.base.scale = [-1.0, 1.0];
    pet.anchors.insert("torso".into(), vec![mirror]);
    let after = dressed(&theme(FOLLOWS), "idle.svg", Accessory::CowboyHat, &pet);
    let hat = &after.root.children[1].children[0];
    assert_eq!(hat.base.scale, [-2.0, 2.0]);
    // From 24 back to -8: the same place, the other way around.
    assert_eq!(hat.base.translate, [24.0, 4.0]);
}

#[test]
fn a_picture_with_other_units_gets_the_hat_in_the_same_place() {
    let after = dressed(
        &theme(STILL),
        "idle.svg",
        Accessory::CowboyHat,
        &clip([0.0, 0.0, 90.0, 90.0]),
    );
    let hat = &after.root.children[1];
    assert_eq!(hat.base.scale, [2.0, 2.0]);
    assert_eq!(hat.base.translate, [29.0, 47.0]);
}

#[test]
fn places_that_make_no_sense_take_the_accessories_away() {
    for places in [
        "true",
        r#"{"files": {"idle.svg": {"staticFrame": {"cx": 0, "baseY": 0, "width": 0}}}}"#,
        r#"{"files": {"idle.svg": {"staticFrame": {"cx": 0, "baseY": 1e9, "width": 2}}}}"#,
        r#"{"files": {"idle.svg": {}}}"#,
        "{}",
        r#"{"files": {"idle.svg": {"staticFrame": {"cx": 0, "baseY": 0, "width": 2},
            "followTarget": {"id": "a b", "frame": {"cx": 0, "baseY": 0, "width": 2}}}}}"#,
    ] {
        assert!(theme(places).accessories.is_none(), "{places}");
    }
    assert!(theme(STILL).accessories.is_some());
}

#[test]
fn ids_are_the_originals() {
    for accessory in Accessory::ALL {
        assert_eq!(Accessory::from_id(accessory.id()), Some(accessory));
    }
    let heads = Accessory::ALL.iter().filter(|a| a.is_hat()).count();
    assert_eq!([heads, Accessory::ALL.len()], [8, 9]);
    assert_eq!(Accessory::from_id("none"), None);
}

#[test]
fn holidays_bring_their_hat() {
    let days = [
        ((10, 27), None),
        ((10, 28), Some(Accessory::PumpkinHat)),
        ((11, 1), Some(Accessory::PumpkinHat)),
        ((11, 2), None),
        ((12, 21), None),
        ((12, 22), Some(Accessory::SantaHat)),
        ((12, 27), Some(Accessory::SantaHat)),
        ((12, 28), None),
        ((12, 31), Some(Accessory::PartyHat)),
        ((1, 2), Some(Accessory::PartyHat)),
        ((1, 3), None),
    ];
    for ((month, day), hat) in days {
        assert_eq!(holiday(month, day), hat, "{month}-{day}");
    }
}

#[test]
fn a_surprise_needs_all_it_asks_for() {
    let json = r#"{"schemaVersion": 1, "name": "Pet", "version": "1.0.0",
        "viewBox": {"x": 0, "y": 0, "width": 45, "height": 45},
        "states": {"idle": ["idle.svg"], "working": ["work.svg"], "thinking": ["think.svg"], "sleeping": ["idle.svg"]},
        "sleepSequence": {"mode": "direct"},
        "idleEasterEggs": [{"file": "bender.svg", "duration": 15000, "chance": 0.5,
            "cooldownMs": 1800000,
            "requiresAccessories": {"head": "western-cowboy-hat", "mouth": "cigarette"}}]}"#;
    let theme = theme::parse("pet", json).unwrap();
    assert!(theme.files().contains(&"bender.svg"), "it is converted too");
    let both = Worn {
        head: Some(Accessory::WesternCowboyHat),
        mouth: Some(Accessory::Cigarette),
    };
    let found = theme.surprises(both);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].chance, found[0].rest), (0.5, 1_800_000));
    assert_eq!(found[0].drawing.duration, 15_000);
    let hat = Worn {
        mouth: None,
        ..both
    };
    assert!(theme.surprises(hat).is_empty());
}

#[test]
fn only_what_is_worn_keeps_its_own_colours() {
    let hats = std::env::temp_dir();
    let mut pet = clip(PET);
    theme(STILL).dress(&mut pet, "idle.svg", Accessory::TopHat, &clip(HAT), &hats);
    let [body, hat] = &pet.root.children[..] else {
        panic!("a body and a hat");
    };
    assert!(!body.image.as_ref().unwrap().is_added());
    assert!(hat.children[0].image.as_ref().unwrap().is_added());
}
