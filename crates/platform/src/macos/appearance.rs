use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{
    NSDistributedNotificationCenter, NSNotification, NSOperationQueue, NSString, NSUserDefaults,
};
use std::ptr::NonNull;

const CHANGED: &str = "AppleInterfaceThemeChangedNotification";

/// Whether the system shows dark windows now. Read from the setting itself, which changes before
/// the notification that says so arrives; the app's own appearance can lag behind it.
pub fn system_is_dark() -> bool {
    let style = NSUserDefaults::standardUserDefaults()
        .stringForKey(&NSString::from_str("AppleInterfaceStyle"));
    style.is_some_and(|style| style.to_string().eq_ignore_ascii_case("dark"))
}

/// Calls back on the main thread when the system switches between light and dark.
pub struct AppearanceMonitor(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl AppearanceMonitor {
    pub fn new(on_change: impl Fn() + 'static) -> Self {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| on_change());
        let name = NSString::from_str(CHANGED);
        // SAFETY: with the main queue the block runs on the main thread only.
        Self(unsafe {
            NSDistributedNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(&name),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
        })
    }
}

impl Drop for AppearanceMonitor {
    fn drop(&mut self) {
        // SAFETY: the token came from this notification center.
        unsafe {
            NSDistributedNotificationCenter::defaultCenter().removeObserver((*self.0).as_ref());
        }
    }
}
