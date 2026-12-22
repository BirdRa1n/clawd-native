//! Global shortcuts through Carbon's hot keys, which need no Accessibility permission and see
//! the combination before the app in front does.

use clawd_core::shortcuts::Accelerator;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSEventModifierFlags};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

type OsStatus = i32;
type Ref = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

type Handler = extern "C" fn(call: Ref, event: Ref, data: *mut c_void) -> OsStatus;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> Ref;
    fn InstallEventHandler(
        target: Ref,
        handler: Handler,
        count: usize,
        types: *const EventTypeSpec,
        data: *mut c_void,
        out: *mut Ref,
    ) -> OsStatus;
    fn RemoveEventHandler(handler: Ref) -> OsStatus;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: Ref,
        options: u32,
        out: *mut Ref,
    ) -> OsStatus;
    fn UnregisterEventHotKey(hot_key: Ref) -> OsStatus;
    fn GetEventParameter(
        event: Ref,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        out: *mut c_void,
    ) -> OsStatus;
}

const fn four(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

const SIGNATURE: u32 = four(b"clwd");
const KEYBOARD: u32 = four(b"keyb");
const HOT_KEY_PRESSED: u32 = 5;
const DIRECT_OBJECT: u32 = four(b"----");
const HOT_KEY_ID: u32 = four(b"hkid");
const NOT_HANDLED: OsStatus = -9874;

const COMMAND: u32 = 1 << 8;
const SHIFT: u32 = 1 << 9;
const OPTION: u32 = 1 << 11;
const CONTROL: u32 = 1 << 12;

/// The key's virtual code on an ANSI keyboard, as Electron uses; `None` for a key macOS lacks.
pub fn key_code(key: &str) -> Option<u32> {
    const LETTERS: [u32; 26] = [
        0x00, 0x0B, 0x08, 0x02, 0x0E, 0x03, 0x05, 0x04, 0x22, 0x26, 0x28, 0x25, 0x2E, 0x2D, 0x1F,
        0x23, 0x0C, 0x0F, 0x01, 0x11, 0x20, 0x09, 0x0D, 0x07, 0x10, 0x06,
    ];
    const DIGITS: [u32; 10] = [0x1D, 0x12, 0x13, 0x14, 0x15, 0x17, 0x16, 0x1A, 0x1C, 0x19];
    const FUNCTIONS: [u32; 20] = [
        0x7A, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6D, 0x67, 0x6F, 0x69, 0x6B, 0x71,
        0x6A, 0x40, 0x4F, 0x50, 0x5A,
    ];
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return match c {
            'A'..='Z' => Some(LETTERS[c as usize - 'A' as usize]),
            '0'..='9' => Some(DIGITS[c as usize - '0' as usize]),
            _ => None,
        };
    }
    if let Some(n) = key.strip_prefix('F').and_then(|n| n.parse::<usize>().ok()) {
        return FUNCTIONS.get(n.checked_sub(1)?).copied();
    }
    Some(match key {
        "Space" => 0x31,
        "Tab" => 0x30,
        "Enter" => 0x24,
        "Escape" => 0x35,
        "Up" => 0x7E,
        "Down" => 0x7D,
        "Left" => 0x7B,
        "Right" => 0x7C,
        "Backspace" => 0x33,
        "Delete" => 0x75,
        // The Help key sits where Insert does.
        "Insert" => 0x72,
        "Home" => 0x73,
        "End" => 0x77,
        "PageUp" => 0x74,
        "PageDown" => 0x79,
        _ => return None,
    })
}

/// Every key a shortcut can have on macOS.
fn key_names() -> impl Iterator<Item = String> {
    const NAMED: [&str; 15] = [
        "Space",
        "Tab",
        "Enter",
        "Escape",
        "Up",
        "Down",
        "Left",
        "Right",
        "Backspace",
        "Delete",
        "Insert",
        "Home",
        "End",
        "PageUp",
        "PageDown",
    ];
    (('A'..='Z').chain('0'..='9').map(String::from))
        .chain((1..=20).map(|n| format!("F{n}")))
        .chain(NAMED.map(str::to_owned))
}

/// The combination a key press makes, as the original writes it: `CommandOrControl+Shift+Y`.
/// `None` without a modifier, or for a key no shortcut can have.
pub(super) fn accelerator_of(event: &NSEvent) -> Option<String> {
    let code = u32::from(event.keyCode());
    let key = key_names().find(|name| key_code(name) == Some(code))?;
    let flags = event.modifierFlags();
    let accelerator = Accelerator {
        command: flags.contains(NSEventModifierFlags::Command),
        control: flags.contains(NSEventModifierFlags::Control),
        shift: flags.contains(NSEventModifierFlags::Shift),
        alt: flags.contains(NSEventModifierFlags::Option),
        key,
    };
    let written = accelerator.to_string();
    Accelerator::parse(&written).map(|_| written)
}

fn modifiers(accelerator: &Accelerator) -> u32 {
    let mut out = 0;
    for (on, bit) in [
        (accelerator.command, COMMAND),
        (accelerator.control, CONTROL),
        (accelerator.shift, SHIFT),
        (accelerator.alt, OPTION),
    ] {
        if on {
            out |= bit;
        }
    }
    out
}

struct Shared {
    /// Tells this set's presses from another's.
    serial: u32,
    on_press: Box<dyn Fn(u32)>,
}

/// Combinations held for the app, each under a number of the caller's. Let go when dropped.
pub struct HotKeys {
    shared: *mut Shared,
    handler: Ref,
    held: RefCell<HashMap<u32, (Accelerator, Ref)>>,
}

extern "C" fn pressed(_call: Ref, event: Ref, data: *mut c_void) -> OsStatus {
    let mut id = HotKeyId::default();
    // SAFETY: `event` is the hot key event Carbon passes, and `id` has room for its id.
    let status = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            std::ptr::null_mut(),
            size_of::<HotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    // SAFETY: `data` is the `Shared` this handler was installed with, alive until removed.
    let shared = unsafe { &*data.cast::<Shared>() };
    if status != 0 || id.signature != SIGNATURE || id.id >> 16 != shared.serial {
        return NOT_HANDLED;
    }
    (shared.on_press)(id.id & 0xFFFF);
    0
}

impl HotKeys {
    /// `on_press` gets the number a combination was held under, on the main thread.
    pub fn new(_mtm: MainThreadMarker, on_press: impl Fn(u32) + 'static) -> Self {
        static SERIAL: AtomicU32 = AtomicU32::new(1);
        let shared = Box::into_raw(Box::new(Shared {
            serial: SERIAL.fetch_add(1, Ordering::Relaxed) & 0xFFFF,
            on_press: Box::new(on_press),
        }));
        let kinds = [EventTypeSpec {
            class: KEYBOARD,
            kind: HOT_KEY_PRESSED,
        }];
        let mut handler = std::ptr::null_mut();
        // SAFETY: the handler and its data live until `drop` removes it, on this thread.
        unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                pressed,
                kinds.len(),
                kinds.as_ptr(),
                shared.cast(),
                &mut handler,
            );
        }
        Self {
            shared,
            handler,
            held: RefCell::default(),
        }
    }

    /// Holds the combination under `number` (at most 65535), letting go of what that number
    /// held before. `false` when another app or set holds it, or macOS has no such key.
    pub fn register(&self, number: u32, accelerator: &Accelerator) -> bool {
        if (self.held.borrow().get(&number)).is_some_and(|(held, _)| held == accelerator) {
            return true;
        }
        self.unregister(number);
        let Some(code) = key_code(&accelerator.key) else {
            return false;
        };
        // SAFETY: `shared` lives as long as `self`.
        let serial = unsafe { (*self.shared).serial };
        let id = HotKeyId {
            signature: SIGNATURE,
            id: serial << 16 | (number & 0xFFFF),
        };
        let mut hot_key = std::ptr::null_mut();
        // SAFETY: plain values and a place for the result.
        let status = unsafe {
            RegisterEventHotKey(
                code,
                modifiers(accelerator),
                id,
                GetApplicationEventTarget(),
                0,
                &mut hot_key,
            )
        };
        if status != 0 || hot_key.is_null() {
            return false;
        }
        (self.held.borrow_mut()).insert(number, (accelerator.clone(), hot_key));
        true
    }

    pub fn unregister(&self, number: u32) {
        if let Some((_, hot_key)) = self.held.borrow_mut().remove(&number) {
            // SAFETY: it came from a successful register and is let go once.
            unsafe { UnregisterEventHotKey(hot_key) };
        }
    }

    /// What `number` holds now.
    pub fn held(&self, number: u32) -> Option<Accelerator> {
        self.held
            .borrow()
            .get(&number)
            .map(|(held, _)| held.clone())
    }
}

impl Drop for HotKeys {
    fn drop(&mut self) {
        let numbers: Vec<u32> = self.held.borrow().keys().copied().collect();
        for number in numbers {
            self.unregister(number);
        }
        // SAFETY: installed in `new`; after removal nothing calls it, so its data can go.
        unsafe {
            RemoveEventHandler(self.handler);
            drop(Box::from_raw(self.shared));
        }
    }
}
