use super::displays::cursor_pixels;
use super::main_loop::MainThreadMarker;
use super::window::{Window, wide};
use crate::MenuItem;
use std::ptr::null;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Fills a menu. Each action gets the next number, from one: zero says that nothing was chosen.
fn fill(menu: HMENU, items: &[MenuItem], next: &mut usize) {
    // A single `&` would underline the letter after it.
    let written = |title: &str| wide(&title.replace('&', "&&"));
    for item in items {
        // SAFETY: the menu is ours, and it copies the text. A submenu goes with its parent.
        unsafe {
            match item {
                MenuItem::Action { title, checked } => {
                    *next += 1;
                    let check = if *checked { MF_CHECKED } else { 0 };
                    AppendMenuW(menu, MF_STRING | check, *next, written(title).as_ptr());
                }
                MenuItem::Submenu { title, items } => {
                    let submenu = CreatePopupMenu();
                    fill(submenu, items, next);
                    AppendMenuW(menu, MF_POPUP, submenu as usize, written(title).as_ptr());
                }
                MenuItem::Separator => {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                }
                MenuItem::Label { title } => {
                    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, written(title).as_ptr());
                }
            }
        }
    }
}

/// Shows a menu at the cursor and waits. Returns which action was chosen.
pub(super) fn popup_menu(mtm: MainThreadMarker, items: &[MenuItem]) -> Option<usize> {
    let owner = Window::hidden("ClawdNativeMenu", |_, _, _, _| None);
    popup_menu_at(mtm, items, cursor_pixels(), owner.hwnd())
}

/// The same with its corner at this pixel of the screen, for this window of ours.
pub(super) fn popup_menu_at(
    _mtm: MainThreadMarker,
    items: &[MenuItem],
    [x, y]: [i32; 2],
    owner: HWND,
) -> Option<usize> {
    // SAFETY: our own window and menu, which is destroyed after it was used.
    unsafe {
        let before = GetForegroundWindow();
        let menu = CreatePopupMenu();
        fill(menu, items, &mut 0);
        // Otherwise a click elsewhere does not close it.
        SetForegroundWindow(owner);
        let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(menu, how, x, y, 0, owner, null());
        DestroyMenu(menu);
        PostMessageW(owner, WM_NULL, 0, 0);
        // The app that had the keyboard gets it back, unless the owner went elsewhere.
        if GetForegroundWindow() == owner && !before.is_null() {
            SetForegroundWindow(before);
        }
        usize::try_from(chosen).ok()?.checked_sub(1)
    }
}

/// The titles a menu made of these items has and which are checked, with those of a submenu in
/// their place, for tests.
pub fn written_menu(items: &[MenuItem]) -> Vec<(u32, String, bool)> {
    fn read(menu: HMENU, out: &mut Vec<(u32, String, bool)>) {
        // SAFETY: a menu of this program, with buffers of the size given.
        unsafe {
            for at in 0..GetMenuItemCount(menu) {
                let mut title = [0_u16; 256];
                let length =
                    GetMenuStringW(menu, at as u32, title.as_mut_ptr(), 256, MF_BYPOSITION);
                let submenu = GetSubMenu(menu, at);
                let id = if submenu.is_null() {
                    GetMenuItemID(menu, at)
                } else {
                    0
                };
                let state = GetMenuState(menu, at as u32, MF_BYPOSITION);
                let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
                out.push((id, title, submenu.is_null() && state & MF_CHECKED != 0));
                if !submenu.is_null() {
                    read(submenu, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    // SAFETY: made, read and destroyed here.
    unsafe {
        let menu = CreatePopupMenu();
        fill(menu, items, &mut 0);
        read(menu, &mut out);
        DestroyMenu(menu);
    }
    out
}
