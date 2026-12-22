//! Whether a fullscreen app is on a display, as the original finds out: through SkyLight, the private
//! framework behind window spaces. It is loaded once, on first use, and any failure means "not
//! fullscreen".

use crate::Rect;
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification};
use objc2_core_foundation::{CFRetained, CFString, CGPoint, CGRect, CGSize};
use objc2_foundation::NSNotification;
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::OnceLock;

const SKYLIGHT: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/Versions/A/SkyLight";
/// The kind of space a fullscreen window gets.
const FULLSCREEN_SPACE: i32 = 4;

struct SkyLight {
    main_connection: unsafe extern "C" fn() -> i32,
    active_space: unsafe extern "C" fn(i32) -> u64,
    space_type: unsafe extern "C" fn(i32, u64) -> i32,
    /// The display that holds this place, by name; the caller releases it.
    display_of: unsafe extern "C" fn(i32, CGRect) -> *mut CFString,
    space_of_display: unsafe extern "C" fn(i32, *const CFString) -> u64,
}

static SKY_LIGHT: OnceLock<Option<SkyLight>> = OnceLock::new();

fn load() -> Option<SkyLight> {
    // SAFETY: a system framework, opened by path and never closed. Each symbol is checked
    // before use and has the signature the original declares for it.
    unsafe {
        let library = libc::dlopen(SKYLIGHT.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        if library.is_null() {
            return None;
        }
        let symbol = |name: &CStr| -> Option<*mut c_void> {
            let found = libc::dlsym(library, name.as_ptr());
            (!found.is_null()).then_some(found)
        };
        Some(SkyLight {
            main_connection: std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> i32>(
                symbol(c"SLSMainConnectionID")?,
            ),
            active_space: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32) -> u64>(
                symbol(c"SLSGetActiveSpace")?,
            ),
            space_type: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32, u64) -> i32>(
                symbol(c"SLSSpaceGetType")?,
            ),
            display_of: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(i32, CGRect) -> *mut CFString,
            >(symbol(c"SLSCopyBestManagedDisplayForRect")?),
            space_of_display: std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(i32, *const CFString) -> u64,
            >(symbol(c"SLSManagedDisplayGetCurrentSpace")?),
        })
    }
}

/// The space shown on the display with this place, from the top left of the primary one, belongs
/// to a fullscreen window. Each display has a space of its own, and the active one is only that
/// of the display in use.
pub fn fullscreen_on(place: Rect) -> bool {
    let Some(api) = SKY_LIGHT.get_or_init(load) else {
        return false;
    };
    // SAFETY: the functions were found in SkyLight with these signatures.
    unsafe {
        let connection = (api.main_connection)();
        let place = CGRect::new(
            CGPoint::new(place.x, place.y),
            CGSize::new(place.w, place.h),
        );
        let display = NonNull::new((api.display_of)(connection, place));
        // Released at the end, as the function gives a copy.
        let display = display.map(|name| CFRetained::from_raw(name));
        let space = match display {
            Some(name) => (api.space_of_display)(connection, &*name),
            None => (api.active_space)(connection),
        };
        space != 0 && (api.space_type)(connection, space) == FULLSCREEN_SPACE
    }
}

/// Reports the active space changing, such as an app entering or leaving fullscreen, until
/// dropped.
pub struct SpaceMonitor(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl SpaceMonitor {
    pub fn new(_mtm: MainThreadMarker, on_change: impl Fn() + 'static) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| on_change());
        // SAFETY: the workspace posts this on the main thread, and without a queue the block
        // runs there.
        Self(unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(NSWorkspaceActiveSpaceDidChangeNotification),
                    None,
                    None,
                    &block,
                )
        })
    }
}

impl Drop for SpaceMonitor {
    fn drop(&mut self) {
        // SAFETY: the token came from this notification center.
        unsafe {
            NSWorkspace::sharedWorkspace()
                .notificationCenter()
                .removeObserver((*self.0).as_ref());
        }
    }
}
