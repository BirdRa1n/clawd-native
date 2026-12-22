//! Sleep and wake: keeping the computer awake, and hearing that it woke.

use super::main_loop::{Listener, MainThreadMarker, Told, listen};
use super::window::wide;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Power::{
    GetSystemPowerStatus, PowerClearRequest, PowerCreateRequest, PowerRequestSystemRequired,
    PowerSetRequest, SYSTEM_POWER_STATUS,
};
use windows_sys::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
use windows_sys::Win32::System::Threading::{
    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
};

/// Keeps the computer from sleeping on its own while held, as Electron's
/// `prevent-app-suspension` does. The display may still turn off. Released when dropped.
#[derive(Debug)]
pub struct KeepAwake(HANDLE);

impl KeepAwake {
    /// `reason` shows in `powercfg /requests`. `None` if Windows refused.
    pub fn new(reason: &str) -> Option<Self> {
        let mut reason = wide(reason);
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: reason.as_mut_ptr(),
            },
        };
        // SAFETY: the structure and its text live through the call, which copies them.
        let request = unsafe { PowerCreateRequest(&context) };
        if request.is_null() || request == INVALID_HANDLE_VALUE {
            return None;
        }
        let held = Self(request);
        // SAFETY: the request was just made.
        let set = unsafe { PowerSetRequest(request, PowerRequestSystemRequired) };
        (set != 0).then_some(held)
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        // SAFETY: made by `new` and given back once.
        unsafe {
            PowerClearRequest(self.0, PowerRequestSystemRequired);
            CloseHandle(self.0);
        }
    }
}

/// Whether the computer draws from the wall. A desktop computer always does.
pub fn on_ac_power() -> bool {
    // SAFETY: zeros are a valid value, and a place for the result.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut status) == 0 || status.ACLineStatus != 0
    }
}

/// Calls back when the computer goes to or from battery power, until dropped.
pub struct PowerMonitor {
    _listener: Listener,
}

impl PowerMonitor {
    pub fn new(mtm: MainThreadMarker, on_change: impl Fn() + 'static) -> Option<Self> {
        let hear = move |told: &Told| {
            if *told == Told::Power {
                on_change();
            }
        };
        Some(Self {
            _listener: listen(mtm, hear),
        })
    }
}

/// Calls back each time the computer wakes from sleep, until dropped.
pub struct WakeMonitor {
    _listener: Listener,
}

impl WakeMonitor {
    pub fn new(mtm: MainThreadMarker, on_wake: impl Fn() + 'static) -> Self {
        let hear = move |told: &Told| {
            if *told == Told::Wake {
                on_wake();
            }
        };
        Self {
            _listener: listen(mtm, hear),
        }
    }
}
