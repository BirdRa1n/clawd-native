use super::canvas::Canvas;
use super::main_loop::{FRAME, FrameClock, Listener, MainThreadMarker, Timer, Told, listen};
use super::player::Player;
use super::window::Panel;
use crate::{Fade, Rect};
use crate::{Pace, motion};
use std::cell::{Cell, OnceCell, RefCell};
use std::io;
use std::path::Path;
use std::rc::{Rc, Weak};
use std::time::Duration;
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};
use windows_sys::core::BOOL;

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
    panel: Panel,
    player: RefCell<Player>,
    paused: Cell<u8>,
    canvas: RefCell<Option<Canvas>>,
    /// Until the picture changes again.
    next: OnceCell<Timer>,
    /// It is part of a screen, which has a pace of its own.
    on_screen: bool,
}

impl Inner {
    fn stands_still(&self) -> bool {
        if self.on_screen {
            reduce_motion() || !motion().screen_pet
        } else {
            stands_still()
        }
    }

    fn pause(&self, why: u8, on: bool) {
        let paused = if on {
            self.paused.get() | why
        } else {
            self.paused.get() & !why
        };
        self.paused.set(paused);
        {
            let mut player = self.player.borrow_mut();
            if paused == 0 {
                player.play();
            } else if paused & reason::REDUCED_MOTION != 0 {
                player.hold(0.0);
            } else {
                player.stop();
            }
        }
        self.changed(true);
    }

    /// Draws soon, once for everything that changes together.
    fn changed(&self, it_did: bool) {
        if it_did && let Some(next) = self.next.get() {
            next.set(Some(Duration::from_millis(1)));
        }
    }

    fn draw(&self) {
        let Some(next) = self.next.get() else { return };
        if !self.panel.is_visible() {
            // Nobody sees it: neither work nor memory.
            self.canvas.take();
            return next.set(None);
        }
        let size = self.panel.pixels();
        let mut canvas = self.canvas.borrow_mut();
        if canvas.as_ref().is_none_or(|canvas| canvas.size() != size) {
            *canvas = Canvas::new(size);
        }
        let Some(canvas) = canvas.as_mut() else {
            return;
        };
        let frame = self.panel.frame();
        let scale = self.panel.scale();
        let held = (self.player.borrow_mut()).draw(canvas, [frame.w, frame.h], scale);
        self.panel.present(canvas);
        // The system's clock is coarse: nothing comes sooner than one tick of it.
        next.set(held.map(|ms| Duration::from_secs_f64(ms / 1000.0).max(FRAME)));
    }
}

/// The window that draws the pet. Clicks pass through it.
pub struct PetPanel {
    inner: Rc<Inner>,
    _listener: Listener,
}

impl PetPanel {
    /// Starts hidden.
    pub fn new(mtm: MainThreadMarker, frame: Rect) -> Self {
        Self::made(mtm, frame, false)
    }

    /// The pet of a screen, which is not the one on the desktop.
    pub(super) fn on_screen(mtm: MainThreadMarker, frame: Rect) -> Self {
        let this = Self::made(mtm, frame, true);
        this.inner.player.borrow_mut().set_on_screen();
        this
    }

    fn made(mtm: MainThreadMarker, frame: Rect, on_screen: bool) -> Self {
        let inner = Rc::new(Inner {
            panel: Panel::new(mtm, frame, true, |_, _, _, _| None),
            player: RefCell::new(Player::new()),
            paused: Cell::new(reason::HIDDEN),
            canvas: RefCell::default(),
            next: OnceCell::new(),
            on_screen,
        });
        let own: Weak<Inner> = Rc::downgrade(&inner);
        let timer = Timer::new(mtm, move || {
            if let Some(inner) = own.upgrade() {
                inner.draw();
            }
        });
        let _ = inner.next.set(timer);
        inner.pause(reason::REDUCED_MOTION, inner.stands_still());
        let own: Weak<Inner> = Rc::downgrade(&inner);
        let listener = listen(mtm, move |told| {
            let Some(inner) = own.upgrade() else { return };
            match told {
                Told::Sleep => inner.pause(reason::SYSTEM_ASLEEP, true),
                Told::Wake => inner.pause(reason::SYSTEM_ASLEEP, false),
                Told::DisplayOff => inner.pause(reason::DISPLAY_ASLEEP, true),
                Told::DisplayOn => inner.pause(reason::DISPLAY_ASLEEP, false),
                Told::Settings => {
                    let reduced = inner.stands_still();
                    if reduced != (inner.paused.get() & reason::REDUCED_MOTION != 0) {
                        inner.pause(reason::REDUCED_MOTION, reduced);
                    }
                }
                _ => {}
            }
        });
        Self {
            inner,
            _listener: listener,
        }
    }

    pub fn show(&self) {
        self.inner.panel.show();
        self.inner.pause(reason::HIDDEN, false);
        self.inner.draw();
    }

    pub fn hide(&self) {
        self.inner.panel.hide();
        self.inner.pause(reason::HIDDEN, true);
    }

    /// Above every window or among them; it can change at any time.
    pub fn set_on_top(&self, on_top: bool) {
        self.inner.panel.set_on_top(on_top);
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
        let resized = self.inner.panel.set_frame(frame);
        if resized {
            let scale = self.inner.panel.scale();
            self.inner.player.borrow_mut().fit(scale);
            self.inner.changed(true);
        }
    }

    /// Shows the clip written by `svg2anim` to `dir`, from its first frame. `area` is the place
    /// of its canvas, relative to the window.
    pub fn load(&self, clip: &anim::Clip, dir: &Path, area: Rect, fade: Fade) -> io::Result<()> {
        let scale = self.inner.panel.scale();
        (self.inner.player.borrow_mut()).load(clip, dir, area, scale, fade)?;
        self.inner.changed(true);
        Ok(())
    }

    /// After the owner chose other motion. Load the drawing again to see another pace.
    pub fn follow_motion(&self) {
        let still = self.inner.stands_still();
        self.inner.pause(reason::REDUCED_MOTION, still);
        self.inner.changed(true);
    }

    /// Shows only the part of the window between these x, in points from its left edge. `None`
    /// shows all of it.
    pub fn set_visible_part(&self, part: Option<[f64; 2]>) {
        let changed = self.inner.player.borrow_mut().set_visible_part(part);
        self.inner.changed(changed);
    }

    /// Calls back about 60 times per second, while it runs.
    pub fn frame_clock(&self, on_frame: impl Fn() + 'static) -> FrameClock {
        FrameClock::new(FRAME, on_frame)
    }

    /// Turns the drawing around the middle of the window; see `Player::set_mirrored`.
    pub fn set_mirrored(&self, turn_back: Option<Vec<(String, f64)>>) {
        let changed = self.inner.player.borrow_mut().set_mirrored(turn_back);
        self.inner.changed(changed);
    }

    /// Colours the drawings loaded from now on through these steps; none takes the colour
    /// away. Load the drawing again to see it.
    pub fn set_tint(&self, steps: &[crate::ColorMatrix]) {
        self.inner.player.borrow_mut().set_tint(steps);
    }

    /// Turns the drawing clockwise around `pivot`, in points from the window's top left corner.
    pub fn set_turn(&self, degrees: f64, pivot: [f64; 2]) {
        let changed = self.inner.player.borrow_mut().set_turn(degrees, pivot);
        self.inner.changed(changed);
    }

    /// Squashes the drawing onto `pivot` on landing, `intensity` 0 to 1, for 200 to 360 ms.
    pub fn squash(&self, intensity: f64, pivot: [f64; 2]) {
        if intensity > 0.0 && motion().landing {
            self.inner.player.borrow_mut().squash(intensity, pivot);
            self.inner.changed(true);
        }
    }

    /// Wobbles the drawing around `pivot`; nothing without animations.
    pub fn shake(&self, pivot: [f64; 2]) {
        if !reduce_motion() && motion().reactions {
            self.inner.player.borrow_mut().shake(pivot);
            self.inner.changed(true);
        }
    }

    /// Paper bits over the drawing; nothing without animations.
    pub fn confetti(&self) {
        if !reduce_motion() && motion().reactions {
            self.inner.player.borrow_mut().confetti();
            self.inner.changed(true);
        }
    }

    /// Comes onto its screen onto `feet`, in points of the window.
    pub(super) fn arrive(&self, how: super::motion::Arrival, feet: [f64; 2], delay_ms: f64) {
        if super::motion::enters() {
            (self.inner.player.borrow_mut()).arrive(how, feet, delay_ms);
            self.inner.changed(true);
        }
    }

    pub fn end_squash(&self) {
        self.inner.player.borrow_mut().end_squash();
        self.inner.changed(true);
    }

    /// Moves a named layer by viewBox units without disturbing its animation.
    pub fn set_layer_offset(&self, id: &str, dx: f64, dy: f64) {
        let changed = self.inner.player.borrow_mut().set_offset(id, dx, dy);
        self.inner.changed(changed);
    }

    /// Makes a named layer this many times wider and moves it by `dx` viewBox units.
    pub fn set_layer_stretch(&self, id: &str, width: f64, dx: f64) {
        let changed = self.inner.player.borrow_mut().set_stretch(id, width, dx);
        self.inner.changed(changed);
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.inner.panel.hwnd() as isize
    }

    /// What the player is doing, for tests: whether an old drawing fades out, how long a squash
    /// lasts, whether it shakes and whether there is paper in the air.
    pub fn doing(&self) -> (bool, Option<f64>, bool, bool) {
        let player = self.inner.player.borrow();
        (
            player.is_fading(),
            player.squashing(),
            player.is_shaking(),
            player.is_celebrating(),
        )
    }

    /// Where a point of the window goes when turned, for tests.
    pub fn turned(&self, point: [f64; 2]) -> [f64; 2] {
        let frame = self.inner.panel.frame();
        let player = self.inner.player.borrow();
        player.place_now([frame.w, frame.h]).point(point)
    }

    /// The first pixel of its first picture, for tests.
    pub fn first_pixel(&self) -> Option<[u8; 4]> {
        self.inner.player.borrow().first_pixel()
    }

    /// The colour the window shows at this point, for tests: red, green, blue and alpha.
    pub fn shown(&self, [x, y]: [f64; 2]) -> Option<[u8; 4]> {
        let canvas = self.inner.canvas.borrow();
        let canvas = canvas.as_ref()?;
        let scale = self.inner.panel.scale();
        let (x, y) = ((x * scale) as usize, (y * scale) as usize);
        let at = (y * canvas.size()[0] as usize + x) * 4;
        let [b, g, r, a] = *canvas.bytes().get(at..at + 4)?.as_array()?;
        Some([r, g, b, a])
    }
}

/// The system or the owner wants the pet as a picture.
fn stands_still() -> bool {
    reduce_motion() || motion().pet == Pace::Still
}

/// Whether the owner turned off the system's animation effects.
pub fn reduce_motion() -> bool {
    let mut on: BOOL = 1;
    // SAFETY: a place for the result, of the kind this question has.
    let known = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) != 0
    };
    known && on == 0
}

/// Whether the battery saver is on.
pub fn low_power_mode() -> bool {
    // SAFETY: zeros are a valid value, and a place for the result.
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut status) != 0 && status.SystemStatusFlag == 1
    }
}
