use super::display_link::FrameClock;
use super::player::{Fade, Player};
use super::to_appkit;
use crate::Rect;
use crate::{Pace, motion};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSNormalWindowLevel, NSPanel, NSScreenSaverWindowLevel, NSView,
    NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification, NSWorkspaceDidWakeNotification,
    NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGColor;
use objc2_foundation::{NSNotification, NSNotificationName, NSProcessInfo, NSSize};
use objc2_quartz_core::{CALayer, CATransaction};
use std::cell::{Cell, RefCell};
use std::io;
use std::path::Path;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

/// Borderless, transparent, always on top, and never the active window.
pub(super) fn floating_panel(mtm: MainThreadMarker, frame: Rect) -> Retained<NSPanel> {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        to_appkit(frame, mtm),
        FLOATING_STYLE,
        NSBackingStoreType::Buffered,
        false,
    );
    make_floating(&panel);
    panel
}

pub(super) const FLOATING_STYLE: NSWindowStyleMask =
    NSWindowStyleMask(NSWindowStyleMask::Borderless.0 | NSWindowStyleMask::NonactivatingPanel.0);

/// As [`floating_panel`] sets up the panels it makes.
pub(super) fn make_floating(panel: &NSPanel) {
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
}

/// Above every window, fullscreen apps included, or among the other apps' windows.
pub(super) fn set_on_top(panel: &NSPanel, on_top: bool) {
    panel.setLevel(if on_top {
        NSScreenSaverWindowLevel
    } else {
        NSNormalWindowLevel
    });
}

/// Why the animation is standing still. Any one is enough.
mod reason {
    pub const CALLER: u8 = 1;
    pub const HIDDEN: u8 = 2;
    pub const SYSTEM_ASLEEP: u8 = 4;
    pub const DISPLAY_ASLEEP: u8 = 8;
    pub const REDUCED_MOTION: u8 = 16;
    pub const RESTING: u8 = 32;
}

struct Inner {
    panel: Retained<NSPanel>,
    host: Retained<CALayer>,
    player: RefCell<Player>,
    paused: Cell<u8>,
}

impl Inner {
    fn pause(&self, why: u8, on: bool) {
        let paused = if on {
            self.paused.get() | why
        } else {
            self.paused.get() & !why
        };
        self.paused.set(paused);
        let mut player = self.player.borrow_mut();
        if paused == 0 {
            player.play();
        } else if paused & reason::REDUCED_MOTION != 0 {
            player.hold(0.0);
        } else {
            player.stop();
        }
    }
}

type Observer = Retained<ProtocolObject<dyn NSObjectProtocol>>;

/// The window that draws the pet. Clicks pass through it.
pub struct PetPanel {
    mtm: MainThreadMarker,
    inner: Rc<Inner>,
    observers: Vec<Observer>,
}

impl PetPanel {
    /// Starts hidden.
    pub fn new(mtm: MainThreadMarker, frame: Rect) -> Self {
        let panel = floating_panel(mtm, frame);
        panel.setIgnoresMouseEvents(true);
        let host = CALayer::new();
        let view = NSView::new(mtm);
        // The order makes this a layer-hosting view: AppKit leaves the tree to us.
        view.setLayer(Some(&host));
        view.setWantsLayer(true);
        panel.setContentView(Some(&view));
        let inner = Rc::new(Inner {
            panel,
            host: host.clone(),
            player: RefCell::new(Player::new(&host)),
            paused: Cell::new(reason::HIDDEN),
        });
        let observers = observe(&inner);
        Self {
            mtm,
            inner,
            observers,
        }
    }

    pub fn show(&self) {
        self.inner.panel.orderFrontRegardless();
        self.inner.pause(reason::HIDDEN, false);
    }

    pub fn hide(&self) {
        self.inner.panel.orderOut(None);
        self.inner.pause(reason::HIDDEN, true);
    }

    /// Above every window or among them; it can change at any time.
    pub fn set_on_top(&self, on_top: bool) {
        set_on_top(&self.inner.panel, on_top);
    }

    /// Stops or resumes the animation from the same frame.
    pub fn set_paused(&self, paused: bool) {
        self.inner.pause(reason::CALLER, paused);
    }

    /// Holds this moment of the clip, in milliseconds, to save power.
    pub fn rest(&self, at_ms: f64) {
        self.inner.pause(reason::RESTING, true);
        if self.inner.paused.get() & reason::REDUCED_MOTION == 0 {
            self.inner.player.borrow_mut().hold(at_ms);
        }
    }

    pub fn end_rest(&self) {
        if self.inner.paused.get() & reason::RESTING != 0 {
            self.inner.pause(reason::RESTING, false);
        }
    }

    pub fn set_frame(&self, frame: Rect) {
        let panel = &self.inner.panel;
        let before = (panel.frame().size, panel.backingScaleFactor());
        panel.setFrame_display(to_appkit(frame, self.mtm), false);
        let scale = panel.backingScaleFactor();
        if before != (NSSize::new(frame.w, frame.h), scale) {
            self.inner
                .player
                .borrow_mut()
                .fit(panel.frame().size, scale);
        }
    }

    /// Shows the clip written by `svg2anim` to `dir`, from its first frame. `area` is the place
    /// of its canvas, relative to the window.
    pub fn load(&self, clip: &anim::Clip, dir: &Path, area: Rect, fade_ms: Fade) -> io::Result<()> {
        let panel = &self.inner.panel;
        let mut player = self.inner.player.borrow_mut();
        player.load(
            clip,
            dir,
            area,
            panel.frame().size,
            panel.backingScaleFactor(),
            fade_ms,
        )
    }

    /// After the owner chose other motion. Load the drawing again to see another pace.
    pub fn follow_motion(&self) {
        self.inner.pause(reason::REDUCED_MOTION, stands_still());
    }

    /// Shows only the part of the window between these x, in points from its left edge. `None`
    /// shows all of it.
    pub fn set_visible_part(&self, part: Option<[f64; 2]>) {
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let mask = part.map(|[left, right]| {
            let mask = CALayer::new();
            let height = self.inner.panel.frame().size.height;
            let width = (right - left).max(0.0);
            mask.setFrame(CGRect::new(
                CGPoint::new(left, 0.0),
                CGSize::new(width, height),
            ));
            let black = CGColor::new_generic_gray(0.0, 1.0);
            mask.setBackgroundColor(Some(&black));
            mask
        });
        // SAFETY: the mask is a new layer with no superlayer, owned by the host from now on.
        unsafe { self.inner.host.setMask(mask.as_deref()) };
        CATransaction::commit();
    }

    /// Calls back once per frame of the display the pet is on, while it runs.
    pub fn frame_clock(&self, on_frame: impl Fn() + 'static) -> FrameClock {
        FrameClock::new(&self.inner.panel, on_frame)
    }

    /// Turns the drawing around the middle of the window; see `Player::set_mirrored`.
    pub fn set_mirrored(&self, turn_back: Option<Vec<(String, f64)>>) {
        self.inner.player.borrow_mut().set_mirrored(turn_back);
    }

    /// Colours the drawings loaded from now on through these steps; none takes the colour
    /// away. Load the drawing again to see it.
    pub fn set_tint(&self, steps: &[crate::ColorMatrix]) {
        self.inner.player.borrow_mut().set_tint(steps);
    }

    /// Turns the drawing clockwise around `pivot`, in points from the window's top left corner.
    pub fn set_turn(&self, degrees: f64, pivot: [f64; 2]) {
        self.inner.player.borrow().set_turn(degrees, pivot);
    }

    /// Squashes the drawing onto `pivot` on landing, `intensity` 0 to 1, for 200 to 360 ms.
    pub fn squash(&self, intensity: f64, pivot: [f64; 2]) {
        if intensity > 0.0 && motion().landing {
            self.inner.player.borrow().squash(intensity, pivot);
        }
    }

    /// Wobbles the drawing around `pivot`; nothing with Reduce Motion.
    pub fn shake(&self, pivot: [f64; 2]) {
        if !reduce_motion() && motion().reactions {
            self.inner.player.borrow().shake(pivot);
        }
    }

    /// Paper bits over the drawing; nothing with Reduce Motion.
    pub fn confetti(&self) {
        if !reduce_motion() && motion().reactions {
            self.inner.player.borrow().confetti();
        }
    }

    pub fn end_squash(&self) {
        self.inner.player.borrow().end_squash();
    }

    /// Moves a named layer by viewBox units without disturbing its animation.
    pub fn set_layer_offset(&self, id: &str, dx: f64, dy: f64) {
        self.inner.player.borrow().set_offset(id, dx, dy);
    }

    /// Makes a named layer this many times wider and moves it by `dx` viewBox units.
    pub fn set_layer_stretch(&self, id: &str, width: f64, dx: f64) {
        self.inner.player.borrow().set_stretch(id, width, dx);
    }
}

impl Drop for PetPanel {
    fn drop(&mut self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        for observer in &self.observers {
            // SAFETY: the tokens came from this notification center.
            unsafe { center.removeObserver((**observer).as_ref()) };
        }
        self.inner.panel.close();
    }
}

/// Follows sleep and Reduce Motion.
fn observe(inner: &Rc<Inner>) -> Vec<Observer> {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    inner.pause(reason::REDUCED_MOTION, stands_still());

    let on = |name: &NSNotificationName, react: fn(&Inner)| -> Observer {
        let inner: Weak<Inner> = Rc::downgrade(inner);
        let block = RcBlock::new(move |_: NonNull<NSNotification>| {
            if let Some(inner) = inner.upgrade() {
                react(&inner);
            }
        });
        // SAFETY: AppKit posts these on the main thread, and without a queue the block runs
        // there, which is the only thread that touches `inner`.
        unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block) }
    };
    // SAFETY: constants exported by AppKit.
    unsafe {
        vec![
            on(NSWorkspaceWillSleepNotification, |i| {
                i.pause(reason::SYSTEM_ASLEEP, true)
            }),
            on(NSWorkspaceDidWakeNotification, |i| {
                i.pause(reason::SYSTEM_ASLEEP, false)
            }),
            on(NSWorkspaceScreensDidSleepNotification, |i| {
                i.pause(reason::DISPLAY_ASLEEP, true)
            }),
            on(NSWorkspaceScreensDidWakeNotification, |i| {
                i.pause(reason::DISPLAY_ASLEEP, false)
            }),
            on(
                NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                |i| i.pause(reason::REDUCED_MOTION, stands_still()),
            ),
        ]
    }
}

/// The system or the owner wants the pet as a picture.
fn stands_still() -> bool {
    reduce_motion() || motion().pet == Pace::Still
}

/// Whether the user asked macOS to reduce motion.
pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Whether the user turned on macOS's Low Power Mode.
pub fn low_power_mode() -> bool {
    NSProcessInfo::processInfo().isLowPowerModeEnabled()
}
