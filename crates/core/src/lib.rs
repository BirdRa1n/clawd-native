//! What the pet shows and when. Takes events and the current time in milliseconds; does no I/O
//! and reads no clock.

mod display;
mod state;

pub use display::{Display, Rules};
pub use state::{Shown, State};
