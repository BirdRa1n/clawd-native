//! Sleep and wake: keeping the Mac awake, and hearing that it woke.

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};
use objc2_core_foundation::CFString;
use objc2_foundation::{NSNotification, NSObjectProtocol};
use std::ptr::NonNull;

const LEVEL_ON: u32 = 255;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        kind: &CFString,
        level: u32,
        name: &CFString,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

/// Keeps the Mac from sleeping on its own while held, as Electron's `prevent-app-suspension`
/// does on macOS. The display may still sleep. Released when dropped.
#[derive(Debug)]
pub struct KeepAwake(u32);

impl KeepAwake {
    /// `reason` shows in `pmset -g assertions`. `None` if macOS refused.
    pub fn new(reason: &str) -> Option<Self> {
        let kind = CFString::from_str("PreventUserIdleSystemSleep");
        let name = CFString::from_str(reason);
        let mut id = 0;
        // SAFETY: both strings live through the call, and `id` is a place for the result.
        let status = unsafe { IOPMAssertionCreateWithName(&kind, LEVEL_ON, &name, &mut id) };
        (status == 0).then_some(Self(id))
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        // SAFETY: the id came from a successful create and is released once.
        unsafe { IOPMAssertionRelease(self.0) };
    }
}

/// Calls back each time the Mac wakes from sleep, until dropped.
pub struct WakeMonitor(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl WakeMonitor {
    pub fn new(_mtm: MainThreadMarker, on_wake: impl Fn() + 'static) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| on_wake());
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: AppKit posts it on the main thread, and without a queue the block runs there,
        // where it was made.
        let token = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidWakeNotification),
                None,
                None,
                &block,
            )
        };
        Self(token)
    }
}

impl Drop for WakeMonitor {
    fn drop(&mut self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: the token came from this notification center.
        unsafe { center.removeObserver(self.0.as_ref()) };
    }
}
