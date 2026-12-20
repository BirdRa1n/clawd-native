//! Themes: which drawing a state shows, for how long and where. The format is clawd-on-desk's
//! `theme.json`, version 1.

mod cache;
mod check;
mod layout;
mod look;
mod pictures;
mod schema;
mod visual;
pub use look::{ColorMatrix, CssFilter, Tint, apply_steps, parse_filters};
pub use visual::Facing;

pub use cache::{Listed, WINDOW, cached, convert_all, find_sound, list, open, prepare, read};
pub use pictures::{Picture, convert_picture};
pub use schema::{
    Binding, Eyes, Layout, MAX_JSON_BYTES, MiniMode, ObjectScale, PeekMotion, Theme, Tier, Timings,
    parse,
};
