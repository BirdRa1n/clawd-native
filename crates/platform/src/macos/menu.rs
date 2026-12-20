use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSMenu, NSMenuDelegate, NSMenuItem, NSView};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use std::cell::Cell;
use std::rc::Rc;

pub(super) struct Ivars {
    titles: Box<dyn Fn() -> Vec<String>>,
    on_choose: Box<dyn Fn(usize)>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdMenuTarget"]
    #[ivars = Ivars]
    pub(super) struct MenuTarget;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for MenuTarget {}

    // SAFETY: the method has the signature that the protocol asks for.
    unsafe impl NSMenuDelegate for MenuTarget {
        // Called each time the menu is about to open.
        #[unsafe(method(menuNeedsUpdate:))]
        fn menu_needs_update(&self, menu: &NSMenu) {
            menu.removeAllItems();
            for (tag, title) in (0..).zip((self.ivars().titles)()) {
                // SAFETY: `choose:` exists on the target and takes the menu item.
                unsafe {
                    let item = menu.addItemWithTitle_action_keyEquivalent(
                        &NSString::from_str(&title),
                        Some(sel!(choose:)),
                        &NSString::new(),
                    );
                    item.setTarget(Some(self));
                    item.setTag(tag);
                }
            }
        }
    }

    impl MenuTarget {
        #[unsafe(method(choose:))]
        fn choose(&self, item: &NSMenuItem) {
            if let Ok(index) = usize::try_from(item.tag()) {
                (self.ivars().on_choose)(index);
            }
        }
    }
);

/// A menu that asks for its titles each time it opens and reports the index of the chosen one.
/// It only works while the target is alive.
pub(super) fn new_menu(
    mtm: MainThreadMarker,
    titles: impl Fn() -> Vec<String> + 'static,
    on_choose: impl Fn(usize) + 'static,
) -> (Retained<NSMenu>, Retained<MenuTarget>) {
    let target = MenuTarget::alloc(mtm).set_ivars(Ivars {
        titles: Box::new(titles),
        on_choose: Box::new(on_choose),
    });
    // SAFETY: the designated initializer of NSObject.
    let target: Retained<MenuTarget> = unsafe { msg_send![super(target), init] };
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    (menu, target)
}

/// Shows a menu at the cursor and waits. Returns the index of the chosen title.
pub(super) fn popup_menu(view: &NSView, titles: Vec<String>) -> Option<usize> {
    let chosen = Rc::new(Cell::new(None));
    let result = chosen.clone();
    let (menu, _target) = new_menu(
        view.mtm(),
        move || titles.clone(),
        move |index| result.set(Some(index)),
    );
    // Opened from the view, the menu takes its window's level. Otherwise it would be behind it.
    let cursor = view.window()?.mouseLocationOutsideOfEventStream();
    let cursor = view.convertPoint_fromView(cursor, None);
    menu.popUpMenuPositioningItem_atLocation_inView(None, cursor, Some(view));
    chosen.get()
}
