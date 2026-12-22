//! The words that show when the pointer rests on something.

use super::window::wide;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, SetWindowTheme, TTF_IDISHWND,
    TTF_SUBCLASS, TTM_ADDTOOLW, TTM_DELTOOLW, TTM_SETMAXTIPWIDTH, TTS_ALWAYSTIP, TTS_NOPREFIX,
    TTTOOLINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SendMessageW, WS_EX_TOPMOST, WS_POPUP,
};

/// The hints of one window.
pub(super) struct Hints {
    window: HWND,
    owner: HWND,
    /// How many places of the window itself have one.
    places: Cell<usize>,
}

/// The structure as every version of the controls takes it.
const SIZE: u32 = std::mem::offset_of!(TTTOOLINFOW, lParam) as u32;

impl Hints {
    pub fn new(owner: HWND) -> Self {
        // SAFETY: plain structures with their size, and a class of the system.
        let window = unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            });
            CreateWindowExW(
                WS_EX_TOPMOST,
                wide("tooltips_class32").as_ptr(),
                null(),
                WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        let hints = Self {
            window,
            owner,
            places: Cell::new(0),
        };
        hints.follow_colours();
        // Lines break here, and where the words say so.
        // SAFETY: a message without pointers to our own window.
        unsafe { SendMessageW(window, TTM_SETMAXTIPWIDTH, 0, 520) };
        hints
    }

    pub fn follow_colours(&self) {
        let theme = if super::system_is_dark() {
            wide("DarkMode_Explorer")
        } else {
            wide("Explorer")
        };
        // SAFETY: our own window, and a text that lives through the call.
        unsafe { SetWindowTheme(self.window, theme.as_ptr(), null()) };
    }

    fn send(&self, message: u32, info: &TTTOOLINFOW) {
        // SAFETY: the structure lives through the call, which copies its text.
        unsafe { SendMessageW(self.window, message, 0, std::ptr::from_ref(info) as isize) };
    }

    fn info(&self) -> TTTOOLINFOW {
        // SAFETY: zeros are a valid value for each field left out.
        let mut info: TTTOOLINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = SIZE;
        info.hwnd = self.owner;
        info
    }

    /// For a whole control. Replaces the one it had; empty takes it away.
    pub fn set(&self, control: HWND, words: &str) {
        let mut info = self.info();
        info.uFlags = TTF_IDISHWND | TTF_SUBCLASS;
        info.uId = control as usize;
        self.send(TTM_DELTOOLW, &info);
        if !words.is_empty() {
            let mut words = wide(words);
            info.lpszText = words.as_mut_ptr();
            self.send(TTM_ADDTOOLW, &info);
        }
    }

    /// For a place in the window, as left, top, right and bottom in pixels.
    pub fn add_place(&self, [left, top, right, bottom]: [i32; 4], words: &str) {
        if words.is_empty() {
            return;
        }
        self.places.set(self.places.get() + 1);
        let mut info = self.info();
        info.uFlags = TTF_SUBCLASS;
        info.uId = self.places.get();
        info.rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        let mut words = wide(words);
        info.lpszText = words.as_mut_ptr();
        self.send(TTM_ADDTOOLW, &info);
    }

    pub fn clear_places(&self) {
        for id in 1..=self.places.replace(0) {
            let mut info = self.info();
            info.uId = id;
            self.send(TTM_DELTOOLW, &info);
        }
    }
}

impl Drop for Hints {
    fn drop(&mut self) {
        // SAFETY: ours; gone already when its owner went first, which only fails.
        unsafe { DestroyWindow(self.window) };
    }
}
