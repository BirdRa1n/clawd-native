//! Sleep and wake: keeping the Mac awake, and hearing that it woke.

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidWakeNotification};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopSource, CFString, CFType, kCFRunLoopCommonModes,
};
use objc2_foundation::{NSNotification, NSObjectProtocol};
use std::ffi::c_void;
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

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> Option<NonNull<c_void>>;
    fn IOPSGetProvidingPowerSourceType(snapshot: NonNull<c_void>) -> Option<NonNull<CFString>>;
    fn IOPSCreateLimitedPowerNotification(
        callback: extern "C-unwind" fn(*mut c_void),
        context: *mut c_void,
    ) -> Option<NonNull<CFRunLoopSource>>;
}

/// Whether the Mac draws from the wall. A desktop Mac always does.
pub fn on_ac_power() -> bool {
    // SAFETY: the snapshot is ours to release, and lives while its type is read.
    unsafe {
        let Some(snapshot) = IOPSCopyPowerSourcesInfo() else {
            return true;
        };
        let snapshot: CFRetained<CFType> = CFRetained::from_raw(snapshot.cast());
        let kind = IOPSGetProvidingPowerSourceType(NonNull::from(&*snapshot).cast());
        kind.is_none_or(|kind| kind.as_ref().to_string() == "AC Power")
    }
}

type OnPower = Box<dyn Fn()>;

/// Calls back when the Mac goes to or from battery power, until dropped.
pub struct PowerMonitor {
    source: CFRetained<CFRunLoopSource>,
    /// What the source points to. Boxed twice, so its address is thin and stays.
    _react: Box<OnPower>,
}

impl PowerMonitor {
    /// `None` if macOS refused.
    pub fn new(_mtm: MainThreadMarker, on_change: impl Fn() + 'static) -> Option<Self> {
        extern "C-unwind" fn changed(context: *mut c_void) {
            // SAFETY: the box lives until the source is invalidated, on this same thread.
            unsafe { (*context.cast::<OnPower>())() }
        }
        let react: Box<OnPower> = Box::new(Box::new(on_change));
        let context = std::ptr::from_ref(&*react).cast_mut().cast();
        // SAFETY: the callback matches, the context outlives the source, which is ours to release.
        let source =
            unsafe { CFRetained::from_raw(IOPSCreateLimitedPowerNotification(changed, context)?) };
        // SAFETY: a constant of Core Foundation.
        let modes = unsafe { kCFRunLoopCommonModes };
        CFRunLoop::main()?.add_source(Some(&source), modes);
        Some(Self {
            source,
            _react: react,
        })
    }
}

impl Drop for PowerMonitor {
    fn drop(&mut self) {
        self.source.invalidate();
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
