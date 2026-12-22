//! Global shortcuts, which see the combination before the app in front does.

use super::main_loop::MainThreadMarker;
use super::window::Window;
use clawd_core::shortcuts::Accelerator;
use std::cell::RefCell;
use std::collections::HashMap;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::WM_HOTKEY;

const NAMED: [(&str, u16); 15] = [
    ("Space", VK_SPACE),
    ("Tab", VK_TAB),
    ("Enter", VK_RETURN),
    ("Escape", VK_ESCAPE),
    ("Up", VK_UP),
    ("Down", VK_DOWN),
    ("Left", VK_LEFT),
    ("Right", VK_RIGHT),
    ("Backspace", VK_BACK),
    ("Delete", VK_DELETE),
    ("Insert", VK_INSERT),
    ("Home", VK_HOME),
    ("End", VK_END),
    ("PageUp", VK_PRIOR),
    ("PageDown", VK_NEXT),
];

/// The key's virtual code; `None` for a key Windows lacks.
pub fn key_code(key: &str) -> Option<u32> {
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return (c.is_ascii_uppercase() || c.is_ascii_digit()).then_some(c as u32);
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then(|| u32::from(VK_F1) + n - 1);
    }
    let named = NAMED.iter().find(|(name, _)| *name == key);
    named.map(|(_, code)| u32::from(*code))
}

fn key_name(code: u32) -> Option<String> {
    let c = char::from_u32(code)?;
    let first = u32::from(VK_F1);
    if (first..first + 24).contains(&code) {
        return Some(format!("F{}", code - first + 1));
    }
    if c.is_ascii_uppercase() || c.is_ascii_digit() {
        return Some(c.to_string());
    }
    let named = NAMED.iter().find(|(_, own)| u32::from(*own) == code);
    named.map(|(name, _)| (*name).to_owned())
}

/// The combination a key press makes, as the original writes it: `CommandOrControl+Shift+Y`.
/// `None` without a modifier, or for a key no shortcut can have.
pub(super) fn accelerator_of(code: u32) -> Option<String> {
    // SAFETY: plain questions about the keys at the time of this message.
    let down = |key: u16| unsafe { GetKeyState(i32::from(key)) } < 0;
    let accelerator = Accelerator {
        command: down(VK_CONTROL),
        control: false,
        shift: down(VK_SHIFT),
        alt: down(VK_MENU),
        key: key_name(code)?,
    };
    let written = accelerator.to_string();
    Accelerator::parse(&written).map(|_| written)
}

/// *CommandOrControl* and *Control* are the same key here.
fn modifiers(accelerator: &Accelerator) -> u32 {
    let mut out = MOD_NOREPEAT;
    for (on, bit) in [
        (accelerator.command || accelerator.control, MOD_CONTROL),
        (accelerator.shift, MOD_SHIFT),
        (accelerator.alt, MOD_ALT),
    ] {
        if on {
            out |= bit;
        }
    }
    out
}

/// Combinations held for the app, each under a number of the caller's. Let go when dropped.
pub struct HotKeys {
    window: Window,
    held: RefCell<HashMap<u32, Accelerator>>,
}

impl HotKeys {
    /// `on_press` gets the number a combination was held under, on the main thread.
    pub fn new(_mtm: MainThreadMarker, on_press: impl Fn(u32) + 'static) -> Self {
        let window = Window::hidden("ClawdNativeKeys", move |_, message, w, _| {
            (message == WM_HOTKEY).then(|| {
                on_press(w as u32);
                0
            })
        });
        Self {
            window,
            held: RefCell::default(),
        }
    }

    /// Holds the combination under `number` (at most 49151), letting go of what that number
    /// held before. `false` when another app or set holds it, or Windows has no such key.
    pub fn register(&self, number: u32, accelerator: &Accelerator) -> bool {
        if self.held.borrow().get(&number) == Some(accelerator) {
            return true;
        }
        self.unregister(number);
        let Some(code) = key_code(&accelerator.key) else {
            return false;
        };
        let (window, modifiers) = (self.window.hwnd(), modifiers(accelerator));
        // SAFETY: our own window and plain values.
        let held = unsafe { RegisterHotKey(window, number as i32, modifiers, code) } != 0;
        if held {
            (self.held.borrow_mut()).insert(number, accelerator.clone());
        }
        held
    }

    pub fn unregister(&self, number: u32) {
        if self.held.borrow_mut().remove(&number).is_some() {
            // SAFETY: held by this window under this number.
            unsafe { UnregisterHotKey(self.window.hwnd(), number as i32) };
        }
    }

    /// What `number` holds now.
    pub fn held(&self, number: u32) -> Option<Accelerator> {
        self.held.borrow().get(&number).cloned()
    }
}

impl Drop for HotKeys {
    fn drop(&mut self) {
        let numbers: Vec<u32> = self.held.borrow().keys().copied().collect();
        for number in numbers {
            self.unregister(number);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_a_code_and_the_code_its_name() {
        for key in [
            "A", "Z", "0", "9", "F1", "F24", "Space", "PageDown", "Insert",
        ] {
            let code = key_code(key).unwrap();
            assert_eq!(key_name(code).as_deref(), Some(key));
        }
        for key in ["a", "F0", "F25", "Plus", ""] {
            assert_eq!(key_code(key), None, "{key}");
        }
    }

    #[test]
    fn both_names_of_ctrl_are_ctrl() {
        for written in ["CommandOrControl+Shift+Y", "Control+Shift+Y"] {
            let accelerator = Accelerator::parse(written).unwrap();
            assert_eq!(
                modifiers(&accelerator),
                MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT
            );
        }
    }
}
