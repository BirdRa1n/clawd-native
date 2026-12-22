use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::NSWindow;
use objc2_foundation::{NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSTimer};
use objc2_quartz_core::{CADisplayLink, CAFrameRateRange};

/// Frames per second while the pet moves.
const FPS: f32 = 60.0;
use std::cell::Cell;

pub(super) struct Ivars {
    on_frame: Box<dyn Fn()>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdFrameTarget"]
    #[ivars = Ivars]
    pub(super) struct FrameTarget;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for FrameTarget {}

    impl FrameTarget {
        #[unsafe(method(tick:))]
        fn tick(&self, _sender: &NSObject) {
            (self.ivars().on_frame)();
        }
    }
);

enum Source {
    /// Follows the refresh of the display the window is on.
    Link(Retained<CADisplayLink>),
    /// Before macOS 14: a timer at the same rate, made when started.
    Timer(Cell<Option<Retained<NSTimer>>>),
}

/// Calls back once per frame of the display while running. Costs nothing while stopped.
pub struct FrameClock {
    target: Retained<FrameTarget>,
    source: Source,
    running: Cell<bool>,
}

impl FrameClock {
    pub(super) fn new(window: &NSWindow, on_frame: impl Fn() + 'static) -> Self {
        let target = FrameTarget::alloc(window.mtm()).set_ivars(Ivars {
            on_frame: Box::new(on_frame),
        });
        // SAFETY: NSObject's `init` on a freshly allocated object.
        let target: Retained<FrameTarget> = unsafe { msg_send![super(target), init] };
        let has_link = window.respondsToSelector(sel!(displayLinkWithTarget:selector:));
        let source = if has_link {
            // SAFETY: the target has `tick:`, which takes the link.
            let link = unsafe { window.displayLinkWithTarget_selector(&target, sel!(tick:)) };
            link.setPaused(true);
            // Moving a window costs the window server much more than drawing in it.
            link.setPreferredFrameRateRange(CAFrameRateRange {
                minimum: FPS / 2.0,
                maximum: FPS,
                preferred: FPS,
            });
            // SAFETY: the main run loop, on the main thread.
            unsafe { link.addToRunLoop_forMode(&NSRunLoop::mainRunLoop(), NSRunLoopCommonModes) };
            Source::Link(link)
        } else {
            Source::Timer(Cell::new(None))
        };
        Self {
            target,
            source,
            running: Cell::new(false),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.get()
    }

    pub fn start(&self) {
        if self.running.replace(true) {
            return;
        }
        match &self.source {
            Source::Link(link) => link.setPaused(false),
            Source::Timer(timer) => {
                // SAFETY: the target has `tick:`, and the timer only runs on the main run loop.
                let new = unsafe {
                    let new = NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                        1.0 / f64::from(FPS),
                        &self.target,
                        sel!(tick:),
                        None,
                        true,
                    );
                    NSRunLoop::mainRunLoop().addTimer_forMode(&new, NSRunLoopCommonModes);
                    new
                };
                timer.set(Some(new));
            }
        }
    }

    pub fn stop(&self) {
        if !self.running.replace(false) {
            return;
        }
        match &self.source {
            Source::Link(link) => link.setPaused(true),
            Source::Timer(timer) => {
                if let Some(old) = timer.take() {
                    old.invalidate();
                }
            }
        }
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        self.stop();
        // The link keeps its target alive until it is invalidated.
        if let Source::Link(link) = &self.source {
            link.invalidate();
        }
    }
}
