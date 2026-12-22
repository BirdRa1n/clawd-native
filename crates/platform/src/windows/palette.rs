//! The colours of the screens, for light and dark windows.

use super::canvas::Colour;
use super::system::system_is_dark;
use crate::garden::{Paint, garden};
use clawd_core::hud::Badge;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Palette {
    pub dark: bool,
    /// Behind everything, behind the list at the side, and behind a group of rows.
    pub window: Colour,
    pub side: Colour,
    pub card: Colour,
    pub line: Colour,
    pub text: Colour,
    pub muted: Colour,
    pub faint: Colour,
    pub warning: Colour,
    pub accent: Colour,
    pub on_accent: Colour,
    pub button: Colour,
    pub button_over: Colour,
    pub button_down: Colour,
    /// Behind the one picked of a few, and a switch that is off.
    pub picked: Colour,
    pub off: Colour,
    pub field: Colour,
    pub field_line: Colour,
}

impl Palette {
    pub fn now() -> Self {
        Self::of(system_is_dark())
    }

    fn of(dark: bool) -> Self {
        let garden = garden(dark);
        let solid = |[r, g, b]: Paint| Colour(r, g, b, 1.0);
        // The part of `top` is out of 100.
        let mix = |top: Paint, under: Paint, part: u32| {
            let one = |at: usize| {
                let sum = u32::from(top[at]) * part + u32::from(under[at]) * (100 - part);
                (sum / 100) as u8
            };
            solid([one(0), one(1), one(2)])
        };
        Self {
            dark,
            window: solid(garden.ground),
            side: solid(garden.sky),
            card: solid(garden.panel),
            line: solid(garden.soft),
            text: solid(garden.ink),
            muted: solid(garden.muted),
            faint: mix(garden.muted, garden.panel, 70),
            warning: solid(garden.danger),
            accent: solid(garden.accent),
            on_accent: solid(garden.on_accent),
            button: solid(garden.soft),
            button_over: mix(garden.ink, garden.soft, 7),
            button_down: mix(garden.ink, garden.soft, 14),
            picked: if dark {
                mix(garden.muted, garden.soft, 25)
            } else {
                solid(garden.panel)
            },
            off: if dark {
                mix(garden.muted, garden.panel, 40)
            } else {
                mix(garden.near_hill, garden.panel, 42)
            },
            field: solid(garden.panel),
            field_line: mix(garden.muted, garden.panel, 60),
        }
    }

    /// One colour on light, another on dark.
    pub fn pick(self, on_light: Colour, on_dark: Colour) -> Colour {
        if self.dark { on_dark } else { on_light }
    }

    pub fn dot(self, badge: Badge) -> Colour {
        match badge {
            Badge::Running => Colour(22, 163, 74, 1.0),
            Badge::Done => self.pick(Colour(37, 99, 235, 1.0), Colour(96, 165, 250, 1.0)),
            Badge::Interrupted => Colour(217, 119, 6, 1.0),
            Badge::Idle => self.pick(Colour(156, 163, 175, 1.0), Colour(113, 113, 122, 1.0)),
        }
    }
}
