//! The colours of the screens, for light and dark windows.

use super::canvas::Colour;
use super::system::{accent, system_is_dark};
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
    pub button_line: Colour,
    pub field: Colour,
    pub field_line: Colour,
}

impl Palette {
    pub fn now() -> Self {
        Self::of(system_is_dark(), accent())
    }

    fn of(dark: bool, [r, g, b]: [u8; 3]) -> Self {
        let grey = |n: u8| Colour(n, n, n, 1.0);
        let mut accent = Colour(r, g, b, 1.0);
        if dark {
            // As the system does: lighter, to be seen on dark.
            accent = Colour::WHITE.alpha(0.3).over(accent);
        }
        let light =
            0.299 * f64::from(accent.0) + 0.587 * f64::from(accent.1) + 0.114 * f64::from(accent.2);
        let on_accent = if light > 150.0 { grey(0) } else { grey(255) };
        if dark {
            Self {
                dark,
                window: Colour(32, 32, 34, 1.0),
                side: Colour(26, 26, 28, 1.0),
                card: Colour(43, 43, 46, 1.0),
                line: Colour(60, 60, 64, 1.0),
                text: Colour(244, 244, 245, 1.0),
                muted: Colour(166, 166, 174, 1.0),
                faint: Colour(113, 113, 122, 1.0),
                warning: Colour(251, 171, 68, 1.0),
                accent,
                on_accent,
                button: Colour(58, 58, 62, 1.0),
                button_over: Colour(68, 68, 73, 1.0),
                button_down: Colour(50, 50, 54, 1.0),
                button_line: Colour(76, 76, 82, 1.0),
                field: Colour(30, 30, 32, 1.0),
                field_line: Colour(84, 84, 90, 1.0),
            }
        } else {
            Self {
                dark,
                window: grey(243),
                side: grey(234),
                card: grey(255),
                line: grey(229),
                text: Colour(27, 27, 30, 1.0),
                muted: Colour(96, 96, 103, 1.0),
                faint: Colour(150, 150, 158, 1.0),
                warning: Colour(180, 83, 9, 1.0),
                accent,
                on_accent,
                button: grey(251),
                button_over: grey(244),
                button_down: grey(236),
                button_line: grey(208),
                field: grey(255),
                field_line: grey(196),
            }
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
