//! Meeting mode, as `src/meeting-mode.js` of the original: for a fixed time the pet hides and
//! Do Not Disturb is on, and when it ends only what it turned on itself is undone. Nothing is
//! saved: neither the hide nor Do Not Disturb outlives a restart either.

/// The choices in the menu, in minutes.
pub const DURATIONS_MIN: [u32; 3] = [30, 60, 120];
/// While the pet is busy (entering or leaving mini mode), the end waits this long and tries again.
const BUSY_RETRY_MS: u64 = 250;

/// What is true around meeting mode when it acts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct World {
    pub pet_hidden: bool,
    /// Do Not Disturb.
    pub asleep: bool,
    /// The pet is entering or leaving mini mode.
    pub busy: bool,
}

/// What to do now, in this order: sleep, hide the pet, wake, show the pet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub sleep: bool,
    pub hide_pet: bool,
    pub wake: bool,
    pub show_pet: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Meeting {
    ends_at: Option<u64>,
    /// When to call [`Meeting::check`].
    check_at: Option<u64>,
    hid_pet: bool,
    slept: bool,
}

impl Meeting {
    pub fn is_on(&self) -> bool {
        self.ends_at.is_some()
    }

    /// When it ends on its own.
    pub fn ends_at(&self) -> Option<u64> {
        self.ends_at
    }

    /// When to look again. A timer does not run while the Mac sleeps, so also look on waking.
    pub fn wake_at(&self) -> Option<u64> {
        self.check_at
    }

    /// Starts, or moves the end of a meeting already on. `None` when it cannot start now.
    pub fn start(&mut self, minutes: u32, now_ms: u64, world: World) -> Option<Effects> {
        if minutes == 0 || world.busy {
            return None;
        }
        let ends_at = now_ms + u64::from(minutes) * 60_000;
        self.check_at = Some(ends_at);
        if self.ends_at.replace(ends_at).is_some() {
            return Some(Effects::default());
        }
        self.hid_pet = !world.pet_hidden;
        self.slept = !world.asleep;
        Some(Effects {
            sleep: self.slept,
            hide_pet: self.hid_pet,
            ..Effects::default()
        })
    }

    /// Ends it now: from the menu, or because the owner showed the pet or woke it. `None` when
    /// it was not on.
    pub fn end(&mut self, world: World) -> Option<Effects> {
        self.ends_at.take()?;
        self.check_at = None;
        let effects = Effects {
            wake: self.slept && world.asleep,
            show_pet: self.hid_pet && world.pet_hidden,
            ..Effects::default()
        };
        (self.hid_pet, self.slept) = (false, false);
        Some(effects)
    }

    /// Ends it if its time has come. `Some` when it ended.
    pub fn check(&mut self, now_ms: u64, world: World) -> Option<Effects> {
        let ends_at = self.ends_at?;
        if now_ms < ends_at {
            self.check_at = Some(ends_at);
            return None;
        }
        if world.busy {
            self.check_at = Some(now_ms + BUSY_RETRY_MS);
            return None;
        }
        self.end(world)
    }
}
