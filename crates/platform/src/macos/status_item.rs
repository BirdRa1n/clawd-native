use super::menu::{MenuTarget, new_menu};
use crate::MenuItem;
use objc2::rc::Retained;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{NSImage, NSSquareStatusItemLength, NSStatusBar, NSStatusItem};
use objc2_foundation::{NSData, NSString};

/// Icon in the menu bar with a menu. It is removed when dropped.
pub struct StatusItem {
    item: Retained<NSStatusItem>,
    /// The menu only has a weak reference to it.
    _target: Retained<MenuTarget>,
}

impl StatusItem {
    /// `icon` is an image file of at most 18 points, SVG included; only its shape is used.
    /// `items` is asked each time the menu opens. Returns `None` if the icon cannot be read.
    pub fn new(
        mtm: MainThreadMarker,
        icon: &[u8],
        name: &str,
        items: impl Fn() -> Vec<MenuItem> + 'static,
        on_choose: impl Fn(usize) + 'static,
    ) -> Option<Self> {
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(icon))?;
        image.setTemplate(true);
        let name = NSString::from_str(name);
        // Read aloud by VoiceOver.
        image.setAccessibilityDescription(Some(&name));
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&image));
            button.setToolTip(Some(&name));
        }
        let (menu, target) = new_menu(mtm, items, on_choose);
        item.setMenu(Some(&menu));
        Some(Self {
            item,
            _target: target,
        })
    }
}

impl StatusItem {
    /// What shows when the cursor rests on the icon.
    pub fn set_tool_tip(&self, mtm: MainThreadMarker, text: &str) {
        if let Some(button) = self.item.button(mtm) {
            button.setToolTip(Some(&NSString::from_str(text)));
        }
    }
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}
