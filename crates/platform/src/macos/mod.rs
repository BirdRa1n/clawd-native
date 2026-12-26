//! macOS windows, drawn by Core Animation.

mod alert;
mod app;
mod appearance;
mod area_picker;
mod bubble;
mod bundle;
mod choose_file;
mod clipboard;
mod cursor;
mod dashboard;
mod display_link;
mod displays;
mod edit_menu;
mod focus;
mod form;
mod fullscreen;
mod gallery;
mod garden;
mod hit_panel;
mod hot_keys;
mod hud;
mod keyframes;
mod main_loop;
mod menu;
mod motion;
mod outside;
mod panel;
mod player;
mod power;
mod process;
mod quota_ring;
mod rich_text;
mod settings_window;
mod squares;
mod status_item;
mod text_scale;

pub use crate::review::{Review, review};
pub use crate::run_command::run_command;
pub use alert::{Confirm, confirm, show_alert};
pub use app::{pool, prepare, quit, run};
pub use appearance::{AppearanceMonitor, system_is_dark};
pub use area_picker::{AreaPicker, PickerText, prefers_portuguese};
pub use bubble::{Bubble, BubbleChoice, BubbleText};
pub use bundle::{
    ReopenMonitor, bundle_resources, opens_at_login, set_opens_at_login, show_in_dock,
};
pub use choose_file::{choose_file, choose_program, choose_where_to_save, move_to_trash};
pub use clipboard::copy_text;
pub use cursor::{CursorMonitor, command_is_held, cursor_position, mouse_is_pressed, move_cursor};
pub use dashboard::{
    Board, Card, CardAction, CardButton, CardWords, Dashboard, DashboardEvent, Picker,
};
pub use dispatch2::MainThreadBound;
pub use display_link::FrameClock;
pub use displays::{DisplayMonitor, refresh_rate, screens, work_areas};
pub use edit_menu::edit_menu;
pub use focus::{all_processes, cmux_panel, focus, superset_homes, tmux_clients, tmux_program};
pub use form::{Form, FormAction, FormButton, FormItem, FormNeeds, FormPage, FormResult};
pub use fullscreen::{SpaceMonitor, fullscreen_on};
pub use hit_panel::HitPanel;
pub use hot_keys::{HotKeys, key_code};
pub use hud::{AttentionBadge, Hud, HudClick};
pub use keyframes::{KeyframeSpec, to_smooth_specs, to_specs};
pub use main_loop::{Timer, on_main};
pub use objc2::MainThreadMarker;
pub use outside::{
    offset_minutes, open_folder, play_sound, run_script, show_notification, started_at,
};
pub use panel::{PetPanel, low_power_mode, reduce_motion};
pub use player::Fade;
pub use power::{KeepAwake, PowerMonitor, WakeMonitor, on_ac_power};
pub(crate) use process::system_value;
pub use process::{ExitMonitor, read_process};
pub use quota_ring::{QuotaRing, RingArc, RingCoin, RingPaint};
pub use settings_window::{
    Change, Fold, Input, Page, PageRow, PageSection, SettingsEvent, SettingsWindow,
};
pub use squares::{Square, Squares};
pub use status_item::StatusItem;
pub use text_scale::set_text_scale;

use crate::Rect;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Height of the display that holds the coordinate origin.
fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .firstObject()
        .map_or(0.0, |screen| screen.frame().size.height)
}

fn to_appkit(rect: Rect, mtm: MainThreadMarker) -> NSRect {
    let flipped = crate::flip_y(rect, primary_height(mtm));
    NSRect::new(
        NSPoint::new(flipped.x, flipped.y),
        NSSize::new(flipped.w, flipped.h),
    )
}

fn from_appkit(rect: NSRect, mtm: MainThreadMarker) -> Rect {
    let rect = Rect {
        x: rect.origin.x,
        y: rect.origin.y,
        w: rect.size.width,
        h: rect.size.height,
    };
    crate::flip_y(rect, primary_height(mtm))
}
