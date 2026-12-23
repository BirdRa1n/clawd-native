//! Windows of Windows, drawn by the program itself.
//!
//! The pet and the panels are layered windows: the picture is made here and handed to the
//! system, which keeps it. The other screens are made of the system's own controls, painted
//! here, so that the keyboard and screen readers work as everywhere.

mod area_picker;
mod bubble;
mod bundle;
mod canvas;
mod caption;
mod dashboard;
mod dialogs;
mod displays;
mod focus;
mod form;
mod gallery;
mod hit_panel;
mod hot_keys;
mod hud;
mod installed;
mod job;
mod kit;
mod main_loop;
mod menu;
mod motion;
mod outside;
mod palette;
mod panel;
mod picture;
mod player;
mod popup;
mod power;
mod process;
mod quota_ring;
mod registry;
mod rich_text;
mod scale;
mod scenery;
mod screen;
mod settings_window;
mod setup_window;
mod shell;
mod squares;
mod status_item;
mod system;
mod text;
mod tooltip;
mod window;

pub use crate::review::{Review, review};
pub use crate::run_command::run_command;
pub use crate::screens::*;
pub use area_picker::AreaPicker;
pub use bubble::Bubble;
pub use bundle::{
    LeaveMonitor, ReopenMonitor, bundle_resources, opens_at_login, set_opens_at_login, show_in_dock,
};
pub use dashboard::Dashboard;
pub use dialogs::{
    choose_file, choose_folder, choose_program, choose_where_to_save, confirm, move_to_trash,
    show_alert,
};
pub use displays::{DisplayMonitor, cursor_position, move_cursor, screens, work_areas};
pub use focus::{focus, superset_homes, tmux_clients, tmux_program};
pub use form::Form;
pub use hit_panel::HitPanel;
use hot_keys::accelerator_of;
pub use hot_keys::{HotKeys, key_code};
pub use hud::{AttentionBadge, Hud};
pub use installed::{Installed, Places, Shortcut, UNINSTALL, close_copies, free_space, same_place};
pub(crate) use job::Job;
pub use main_loop::{
    FrameClock, MainThreadBound, MainThreadMarker, Timer, on_main, pool, prepare, quit, run,
    run_for, tell_running_copy,
};
pub use menu::written_menu;
pub use outside::{
    PLAYER, be_player, offset_minutes, open_folder, open_terminal, play_sound, show_notification,
    started_at, system_program,
};
pub use panel::{PetPanel, low_power_mode, reduce_motion};
pub use power::{KeepAwake, PowerMonitor, WakeMonitor, on_ac_power};
pub use process::{ExitMonitor, all_processes, read_process};
pub use quota_ring::QuotaRing;
pub(crate) use registry::machine_text;
pub use scale::set_text_scale;
pub use settings_window::SettingsWindow;
pub use setup_window::{SetupBody, SetupEvent, SetupFolder, SetupOption, SetupPage, SetupWindow};
pub use status_item::StatusItem;
pub(crate) use system::total_memory;
pub use system::{
    AppearanceMonitor, CursorMonitor, SpaceMonitor, command_is_held, copy_text, edit_menu,
    fullscreen_on, mouse_is_pressed, prefers_portuguese, refresh_rate, system_is_dark,
};
pub use window::is_topmost;

use std::sync::Once;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

/// Once, before the first window: real pixels on every display, and menus that follow the
/// owner's dark mode.
fn prepare_process() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: a plain call, before any window. It fails when the manifest said so already.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        // SAFETY: a library of the system, which stays loaded. The function has no name, but
        // this number and signature since Windows 10 1903; an older one has neither.
        unsafe {
            const SET_PREFERRED_APP_MODE: usize = 135;
            const ALLOW_DARK: i32 = 1;
            let name = window::wide("uxtheme.dll");
            let library = LoadLibraryExW(
                name.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if !library.is_null()
                && let Some(set) = GetProcAddress(library, SET_PREFERRED_APP_MODE as *const u8)
            {
                let set = std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    unsafe extern "system" fn(i32) -> i32,
                >(set);
                set(ALLOW_DARK);
            }
        }
    });
}
