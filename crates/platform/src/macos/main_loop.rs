use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSTimer};
use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Duration;

/// Runs `work` soon on the main thread, also while a menu is open.
pub fn on_main(work: impl FnOnce(MainThreadMarker) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        let mtm = MainThreadMarker::new().expect("the main queue runs on the main thread");
        // AppKit empties its own pool only after an event, which may be long in coming.
        autoreleasepool(|_| work(mtm));
    });
}

/// Fires once each time it is set. Costs nothing while it waits.
pub struct Timer {
    on_fire: Rc<dyn Fn()>,
    timer: RefCell<Option<Retained<NSTimer>>>,
}

impl Timer {
    pub fn new(_mtm: MainThreadMarker, on_fire: impl Fn() + 'static) -> Self {
        Self {
            on_fire: Rc::new(on_fire),
            timer: RefCell::default(),
        }
    }

    /// Replaces the time it was set to. `None` stops it.
    pub fn set(&self, after: Option<Duration>) {
        let timer = after.map(|after| {
            let on_fire = self.on_fire.clone();
            let block = RcBlock::new(move |_: NonNull<NSTimer>| on_fire());
            let seconds = after.as_secs_f64();
            // SAFETY: the timer is only on the main run loop, so the block stays on this thread.
            unsafe {
                let timer = NSTimer::timerWithTimeInterval_repeats_block(seconds, false, &block);
                // Lets the system group wake-ups.
                timer.setTolerance((seconds * 0.05).min(1.0));
                NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
                timer
            }
        });
        if let Some(old) = self.timer.replace(timer) {
            old.invalidate();
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.set(None);
    }
}
