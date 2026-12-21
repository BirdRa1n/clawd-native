use crate::MenuItem;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSControlStateValueOn, NSMenu, NSMenuDelegate, NSMenuItem, NSView};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use std::cell::Cell;
use std::rc::Rc;

pub(super) struct Ivars {
    items: Box<dyn Fn() -> Vec<MenuItem>>,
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
            self.fill(menu, (self.ivars().items)(), &mut 0);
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

impl MenuTarget {
    fn fill(&self, menu: &NSMenu, items: Vec<MenuItem>, next_tag: &mut isize) {
        let add = |title: &str, action| {
            // SAFETY: the only action is `choose:`, which the target has.
            unsafe {
                menu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(title),
                    action,
                    &NSString::new(),
                )
            }
        };
        for item in items {
            match item {
                MenuItem::Action { title, checked } => {
                    let item = add(&title, Some(sel!(choose:)));
                    // SAFETY: `choose:` takes the menu item.
                    unsafe { item.setTarget(Some(self)) };
                    item.setTag(*next_tag);
                    *next_tag += 1;
                    if checked {
                        item.setState(NSControlStateValueOn);
                    }
                }
                MenuItem::Submenu { title, items } => {
                    let submenu = NSMenu::new(self.mtm());
                    self.fill(&submenu, items, next_tag);
                    add(&title, None).setSubmenu(Some(&submenu));
                }
                MenuItem::Separator => menu.addItem(&NSMenuItem::separatorItem(self.mtm())),
                MenuItem::Label { title } => add(&title, None).setEnabled(false),
            }
        }
    }
}

/// A menu that asks for its items each time it opens and reports which action was chosen.
/// It only works while the target is alive.
pub(super) fn new_menu(
    mtm: MainThreadMarker,
    items: impl Fn() -> Vec<MenuItem> + 'static,
    on_choose: impl Fn(usize) + 'static,
) -> (Retained<NSMenu>, Retained<MenuTarget>) {
    let target = MenuTarget::alloc(mtm).set_ivars(Ivars {
        items: Box::new(items),
        on_choose: Box::new(on_choose),
    });
    // SAFETY: the designated initializer of NSObject.
    let target: Retained<MenuTarget> = unsafe { msg_send![super(target), init] };
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
    (menu, target)
}

/// Shows a menu at the cursor and waits. Returns which action was chosen.
pub(super) fn popup_menu(view: &NSView, items: Vec<MenuItem>) -> Option<usize> {
    let chosen = Rc::new(Cell::new(None));
    let result = chosen.clone();
    let (menu, _target) = new_menu(
        view.mtm(),
        move || items.clone(),
        move |index| result.set(Some(index)),
    );
    // Opened from the view, the menu takes its window's level. Otherwise it would be behind it.
    let cursor = view.window()?.mouseLocationOutsideOfEventStream();
    let cursor = view.convertPoint_fromView(cursor, None);
    menu.popUpMenuPositioningItem_atLocation_inView(None, cursor, Some(view));
    chosen.get()
}
