//! What only an app bundle has: a place in the login items, and the event macOS sends when
//! the app is opened again.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::path::PathBuf;

/// The bundle's `Resources`, when the program runs from inside one.
pub fn bundle_resources() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    let folder = program.parent()?;
    let contents = folder.parent()?;
    let is_bundle = folder.ends_with("Contents/MacOS")
        && contents.parent()?.extension().is_some_and(|it| it == "app");
    is_bundle.then(|| contents.join("Resources"))
}

/// Whether macOS starts the app when the owner signs in.
pub fn opens_at_login() -> bool {
    // SAFETY: plain calls about this app's own service.
    bundle_resources().is_some()
        && unsafe { SMAppService::mainAppService().status() } == SMAppServiceStatus::Enabled
}

pub fn set_opens_at_login(on: bool) -> Result<(), String> {
    if bundle_resources().is_none() {
        return Err("only the packaged app can be a login item".into());
    }
    // SAFETY: as above.
    let done = unsafe {
        let service = SMAppService::mainAppService();
        if on {
            service.registerAndReturnError()
        } else if service.status() == SMAppServiceStatus::NotRegistered {
            Ok(())
        } else {
            service.unregisterAndReturnError()
        }
    };
    done.map_err(|error| error.localizedDescription().to_string())?;
    if on && !opens_at_login() {
        return Err("macOS wants it allowed in System Settings › General › Login Items".into());
    }
    Ok(())
}

pub fn show_in_dock(mtm: MainThreadMarker, on: bool) {
    let policy = if on {
        NSApplicationActivationPolicy::Regular
    } else {
        NSApplicationActivationPolicy::Accessory
    };
    NSApplication::sharedApplication(mtm).setActivationPolicy(policy);
}

struct Ivars {
    on_reopen: Box<dyn Fn()>,
    on_link: Box<dyn Fn(String)>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdReopen"]
    #[ivars = Ivars]
    struct Handler;

    impl Handler {
        #[unsafe(method(reopen:reply:))]
        fn reopen(&self, _event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            (self.ivars().on_reopen)();
        }

        #[unsafe(method(openLink:reply:))]
        fn open_link(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            // SAFETY: a plain lookup of the event's direct object.
            let link: Option<Retained<NSAppleEventDescriptor>> =
                unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] };
            if let Some(link) = link.and_then(|link| link.stringValue()) {
                (self.ivars().on_link)(link.to_string());
            }
        }
    }
);

const CORE: u32 = u32::from_be_bytes(*b"aevt");
const REOPEN: u32 = u32::from_be_bytes(*b"rapp");
/// The class and the ID of the event of an opened address.
const GET_URL: u32 = u32::from_be_bytes(*b"GURL");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

/// Calls back when the owner opens the running app again, from the Dock or the Finder, and when
/// one of the addresses the bundle names (`clawd://`) is opened.
pub struct ReopenMonitor {
    _handler: Retained<Handler>,
}

impl ReopenMonitor {
    pub fn new(
        mtm: MainThreadMarker,
        on_reopen: impl Fn() + 'static,
        on_link: impl Fn(String) + 'static,
    ) -> Self {
        let handler = Handler::alloc(mtm).set_ivars(Ivars {
            on_reopen: Box::new(on_reopen),
            on_link: Box::new(on_link),
        });
        // SAFETY: NSObject's initializer.
        let handler: Retained<Handler> = unsafe { msg_send![super(handler), init] };
        let target: &AnyObject = &handler;
        // SAFETY: the handler has the method with the two descriptors, and `self` keeps it
        // until the event is given back.
        unsafe {
            let _: () = msg_send![
                &NSAppleEventManager::sharedAppleEventManager(),
                setEventHandler: target,
                andSelector: sel!(reopen:reply:),
                forEventClass: CORE,
                andEventID: REOPEN,
            ];
            let _: () = msg_send![
                &NSAppleEventManager::sharedAppleEventManager(),
                setEventHandler: target,
                andSelector: sel!(openLink:reply:),
                forEventClass: GET_URL,
                andEventID: GET_URL,
            ];
        }
        Self { _handler: handler }
    }
}

impl Drop for ReopenMonitor {
    fn drop(&mut self) {
        // SAFETY: gives back the events taken in `new`.
        unsafe {
            let _: () = msg_send![
                &NSAppleEventManager::sharedAppleEventManager(),
                removeEventHandlerForEventClass: CORE,
                andEventID: REOPEN,
            ];
            let _: () = msg_send![
                &NSAppleEventManager::sharedAppleEventManager(),
                removeEventHandlerForEventClass: GET_URL,
                andEventID: GET_URL,
            ];
        }
    }
}
