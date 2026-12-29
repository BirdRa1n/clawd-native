//! What the pet shows and when. Takes events and the current time in milliseconds; does no I/O
//! and reads no clock.
//!
//! Follows `src/state.js` of clawd-on-desk.

pub mod automation;
pub mod bubble_stack;
pub mod codex;
mod crossing;
pub mod dashboard;
mod display;
mod event;
mod fence;
pub mod focus;
mod fullscreen;
mod gravity;
pub mod hud;
mod machine;
pub mod markdown;
pub mod meeting;
mod mini;
mod movement;
pub mod permission;
mod reactions;
pub mod reminder;
pub mod review;
mod roam;
mod sessions;
pub mod shortcuts;
mod state;
mod temper;
pub mod turn_ask;
mod turns;

pub use crossing::Room;
pub use display::{Display, Rules};
pub use event::{ContextUsage, Event, Hint};
pub use fence::{
    Area, EDGE, Fence, FenceRead, FenceStatus, Grip, MAX_AREA_FILE, drag_selection, fits_area,
    hit_test, parse_area, selection_to_area,
};
pub use fullscreen::FullscreenHide;
pub use gravity::{
    DragSamples, Fall, FallStep, Motion, Wall, Walls, advance_throw, measure_release_velocity,
    spin_rotation, spin_turn_ms, throw_velocity,
};
pub use machine::{CODEX_QUESTION, HelperPhase, Machine, SessionView, Snapshot};
pub use mini::{
    Edge, Entry, Mini, MiniRules, MiniState, Peek, PeekMove, Saved as MiniSaved, Screen, Walk,
};
pub use movement::{JUMP_HEIGHT, JUMP_MS, Mover, Path};
pub use reactions::{Drag, Pace, Reaction, ReactionRules, Reactions, Side, Spin, Surprise};
pub use roam::{
    Hold, POINTS_PER_S as ROAM_POINTS_PER_S, Roam, SHORTEST_WALK_MS, Way, roam_target, walk_to,
};
pub use sessions::{Limits, Plan};
pub use state::{Shown, State};
pub use temper::{Annoyance, Outburst, Patience, Temper};
