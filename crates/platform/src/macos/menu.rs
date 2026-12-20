use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSMenu, NSMenuItem, NSView};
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
pub(super) fn popup_menu(view: &NSView, titles: &[&str]) -> Option<usize> {
    let mtm = view.mtm();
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
    // Opened from the view, the menu takes its window's level. Otherwise it would be behind it.
    let cursor = view.window()?.mouseLocationOutsideOfEventStream();
    let cursor = view.convertPoint_fromView(cursor, None);
    menu.popUpMenuPositioningItem_atLocation_inView(None, cursor, Some(view));
    target.ivars().get()
}
