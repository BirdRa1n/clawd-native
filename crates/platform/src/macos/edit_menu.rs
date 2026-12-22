//! The app has no menu bar of its own, but ⌘C, ⌘V and ⌘W in its windows come from one.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

/// Gives the app its editing keys. Made again for another language.
pub fn edit_menu(mtm: MainThreadMarker, portuguese: bool) {
    let t = |en: &'static str, pt: &'static str| if portuguese { pt } else { en };
    let bar = NSMenu::new(mtm);
    let add = |title: &str, items: &[(&str, Sel, &str)]| {
        let menu = NSMenu::new(mtm);
        menu.setTitle(&NSString::from_str(title));
        for (title, action, key) in items {
            let item: Retained<NSMenuItem> = NSMenuItem::new(mtm);
            item.setTitle(&NSString::from_str(title));
            item.setKeyEquivalent(&NSString::from_str(key));
            // SAFETY: the system's own actions, sent to whatever has the keyboard.
            unsafe { item.setAction(Some(*action)) };
            menu.addItem(&item);
        }
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        bar.addItem(&holder);
    };
    // macOS shows the first one under the app's name.
    add("Clawd Native", &[]);
    add(
        t("Edit", "Editar"),
        &[
            (t("Undo", "Desfazer"), sel!(undo:), "z"),
            (t("Redo", "Refazer"), sel!(redo:), "Z"),
            (t("Cut", "Recortar"), sel!(cut:), "x"),
            (t("Copy", "Copiar"), sel!(copy:), "c"),
            (t("Paste", "Colar"), sel!(paste:), "v"),
            (t("Select All", "Selecionar tudo"), sel!(selectAll:), "a"),
        ],
    );
    add(
        t("Window", "Janela"),
        &[(t("Close", "Fechar"), sel!(performClose:), "w")],
    );
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}
