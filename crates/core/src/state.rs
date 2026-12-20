#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    Error,
    Notification,
    Sweeping,
    Attention,
    Carrying,
    Juggling,
    Executing,
    Working,
    Thinking,
    Idle,
    Yawning,
    Dozing,
    Collapsing,
    Sleeping,
    Waking,
}

impl State {
    /// A higher number wins.
    pub fn priority(self) -> u8 {
        match self {
            Self::Error => 9,
            Self::Notification => 8,
            Self::Sweeping => 7,
            Self::Attention => 6,
            Self::Carrying | Self::Juggling => 5,
            Self::Executing => 4,
            Self::Working => 3,
            Self::Thinking => 2,
            Self::Idle => 1,
            Self::Yawning | Self::Dozing | Self::Collapsing | Self::Sleeping | Self::Waking => 0,
        }
    }

    /// Plays once and gives way to what the sessions are doing.
    pub fn is_one_shot(self) -> bool {
        matches!(
            self,
            Self::Attention | Self::Error | Self::Sweeping | Self::Notification | Self::Carrying
        )
    }

    /// A turn is running.
    pub fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Working | Self::Executing | Self::Juggling | Self::Thinking
        )
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "error" => Self::Error,
            "notification" => Self::Notification,
            "sweeping" => Self::Sweeping,
            "attention" => Self::Attention,
            "carrying" => Self::Carrying,
            "juggling" => Self::Juggling,
            "executing" => Self::Executing,
            "working" => Self::Working,
            "thinking" => Self::Thinking,
            "idle" => Self::Idle,
            "yawning" => Self::Yawning,
            "dozing" => Self::Dozing,
            "collapsing" => Self::Collapsing,
            "sleeping" => Self::Sleeping,
            "waking" => Self::Waking,
            _ => return None,
        })
    }
}

/// What is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub state: State,
    /// Which variant of the state: the number of sessions or subagents it starts at, 1 if it has
    /// no variants.
    pub tier: usize,
}

impl From<State> for Shown {
    fn from(state: State) -> Self {
        Self { state, tier: 1 }
    }
}
