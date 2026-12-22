//! What moves, and how often, as the owner chose. The system's own wish for less motion comes
//! first: nothing here turns back on what it turned off.

use std::cell::Cell;

/// How often something that moves on and on is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Still,
    PerSecond(u32),
    /// As often as the display shows it.
    Display,
}

impl Pace {
    /// The clock of a drawing's loops, in changes a second.
    pub fn ticks(self) -> f64 {
        match self {
            Self::Still => anim::TICKS_PER_SECOND,
            Self::PerSecond(times) => f64::from(times.clamp(1, 60)),
            Self::Display => 60.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    /// The pet on the desktop.
    pub pet: Pace,
    /// Everything on the screens.
    pub screens: Pace,
    /// Screens, pages and bubbles come in as they open.
    pub entrances: bool,
    /// Clouds, stars and the glow of the sun.
    pub landscape: bool,
    /// The pet on the screens and the bubbles.
    pub screen_pet: bool,
    /// One pose turns into the next.
    pub fades: bool,
    /// Confetti and the wobble, for the agent's tests.
    pub reactions: bool,
    /// The squash of a landing.
    pub landing: bool,
    /// The quota rings that breathe.
    pub rings: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            pet: Pace::PerSecond(anim::TICKS_PER_SECOND as u32),
            screens: Pace::Display,
            entrances: true,
            landscape: true,
            screen_pet: true,
            fades: true,
            reactions: true,
            landing: true,
            rings: true,
        }
    }
}

thread_local! {
    /// Of the main thread, where everything is drawn.
    static MOTION: Cell<Option<Motion>> = const { Cell::new(None) };
}

/// What is drawn from now on follows it; see `PetPanel::follow_motion` for a pet already there.
pub fn set_motion(motion: Motion) {
    MOTION.set(Some(motion));
}

pub fn motion() -> Motion {
    MOTION.get().unwrap_or_default()
}
