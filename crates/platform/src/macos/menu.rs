use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSEvent, NSMenu, NSMenuItem};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use std::cell::Cell;

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdMenuTarget"]
    #[ivars = Cell<Option<usize>>]
    struct MenuTarget;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for MenuTarget {}

    impl MenuTarget {
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSMenuItem) {
            self.ivars().set(usize::try_from(item.tag()).ok());
        }
    }
);

/// Shows a menu at the cursor and waits. Returns the index of the chosen title.
pub fn popup_menu(mtm: MainThreadMarker, titles: &[&str]) -> Option<usize> {
    let target = MenuTarget::alloc(mtm).set_ivars(Cell::new(None));
    // SAFETY: the designated initializer of NSObject.
    let target: Retained<MenuTarget> = unsafe { msg_send![super(target), init] };
    let menu = NSMenu::new(mtm);
    for (tag, title) in (0..).zip(titles) {
        let title = NSString::from_str(title);
        // SAFETY: `choose:` exists on the target and takes the menu item.
        unsafe {
            let item = menu.addItemWithTitle_action_keyEquivalent(
                &title,
                Some(sel!(choose:)),
                &NSString::new(),
            );
            item.setTarget(Some(&target));
            item.setTag(tag);
        }
    }
    menu.popUpMenuPositioningItem_atLocation_inView(None, NSEvent::mouseLocation(), None);
    target.ivars().get()
}
