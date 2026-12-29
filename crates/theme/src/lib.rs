//! Themes: which drawing a state shows, for how long and where. The format is clawd-on-desk's
//! `theme.json`, version 1.

mod cache;
mod check;
mod import;
mod layout;
mod look;
pub mod overrides;
mod pictures;
mod schema;
mod variants;
mod visual;
mod wear;
pub use import::{Imported, ZipFile, import_zip, zip_files, zip_read};
pub use look::{Appearance, ColorMatrix, CssFilter, Tint, apply_steps, parse_filters};
pub use overrides::{Card, Change, Section, Slot, apply_overrides, slots};
pub use variants::{Variant, apply_variant, list_variants};
pub use visual::Facing;
pub use wear::{Accessory, Attachments, Worn, holiday};

pub use cache::{
    Listed, WINDOW, adopt, cached, convert_all, convert_drawing, convert_look, convert_only,
    dark_assets, drawings, find_sound, list, open, prepare, prepare_more, read, read_look,
    read_variant,
};
pub use pictures::{Picture, convert_picture};
pub use schema::{
    Binding, Eyes, Layout, MAX_JSON_BYTES, MiniMode, ObjectScale, PeekMotion, Theme, Tier, Timings,
    parse, parse_look, parse_variant,
};
