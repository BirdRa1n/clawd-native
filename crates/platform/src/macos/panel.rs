use super::player::Player;
use super::to_appkit;
use crate::Rect;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSPanel, NSScreenSaverWindowLevel, NSView,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_quartz_core::CALayer;
use std::cell::RefCell;
use std::io;
use std::path::Path;

/// Borderless, transparent, always on top, and never the active window.
pub(super) fn floating_panel(mtm: MainThreadMarker, frame: Rect) -> Retained<NSPanel> {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        to_appkit(frame, mtm),
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: the panel is owned by `Retained`, so AppKit must not release it on close.
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    panel.setHidesOnDeactivate(false);
    panel.setLevel(NSScreenSaverWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel
}

/// The window that draws the pet. Clicks pass through it.
pub struct PetPanel {
    mtm: MainThreadMarker,
    panel: Retained<NSPanel>,
    player: RefCell<Player>,
}

impl PetPanel {
    pub fn new(mtm: MainThreadMarker, frame: Rect) -> Self {
        let panel = floating_panel(mtm, frame);
        panel.setIgnoresMouseEvents(true);
        let host = CALayer::new();
        let view = NSView::new(mtm);
        // The order makes this a layer-hosting view: AppKit leaves the tree to us.
        view.setLayer(Some(&host));
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        Self {
            mtm,
            panel,
            player: RefCell::new(Player::new(&host)),
        }
    }

    pub fn show(&self) {
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    pub fn set_frame(&self, frame: Rect) {
        self.panel
            .setFrame_display(to_appkit(frame, self.mtm), false);
        self.player.borrow().fit(frame.w, frame.h);
    }

    /// Shows the clip written by `svg2anim` to `dir`.
    pub fn load(&self, clip: &anim::Clip, dir: &Path) -> io::Result<()> {
        self.player.borrow_mut().load(clip, dir)?;
        let size = self.panel.frame().size;
        self.player.borrow().fit(size.width, size.height);
        Ok(())
    }
}
