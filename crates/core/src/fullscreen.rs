//! Whether the pet hides because a fullscreen app is in front.

/// The options and what the last look found. The look itself is the caller's probe, asked only
/// while the options call for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullscreenHide {
    hide: bool,
    on_top: bool,
    hidden: bool,
}

impl FullscreenHide {
    pub fn new(hide: bool, on_top: bool) -> Self {
        Self {
            hide,
            on_top,
            hidden: false,
        }
    }

    /// A pet that is not on top hides as well, as in the original.
    pub fn watches(&self) -> bool {
        self.hide || !self.on_top
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// After the active space changed. `Some` when the pet should now hide or show.
    pub fn space_changed(&mut self, fullscreen: impl FnOnce() -> bool) -> Option<bool> {
        let hidden = self.watches() && fullscreen();
        self.become_hidden(hidden)
    }

    /// Looks again at once, unless the options no longer call for it.
    pub fn set_options(
        &mut self,
        hide: bool,
        on_top: bool,
        fullscreen: impl FnOnce() -> bool,
    ) -> Option<bool> {
        self.hide = hide;
        self.on_top = on_top;
        self.space_changed(fullscreen)
    }

    fn become_hidden(&mut self, hidden: bool) -> Option<bool> {
        (self.hidden != hidden).then(|| {
            self.hidden = hidden;
            hidden
        })
    }
}
