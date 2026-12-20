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
    /// After the cursor went around it.
    Dizzy,
}

impl State {
    pub const ALL: [Self; 16] = [
        Self::Error,
        Self::Notification,
        Self::Sweeping,
        Self::Attention,
        Self::Carrying,
        Self::Juggling,
        Self::Executing,
        Self::Working,
        Self::Thinking,
        Self::Idle,
        Self::Yawning,
        Self::Dozing,
        Self::Collapsing,
        Self::Sleeping,
        Self::Waking,
        Self::Dizzy,
    ];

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
            Self::Yawning
            | Self::Dozing
            | Self::Collapsing
            | Self::Sleeping
            | Self::Waking
            | Self::Dizzy => 0,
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

    /// As the original writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Notification => "notification",
            Self::Sweeping => "sweeping",
            Self::Attention => "attention",
            Self::Carrying => "carrying",
            Self::Juggling => "juggling",
            Self::Executing => "executing",
            Self::Working => "working",
            Self::Thinking => "thinking",
            Self::Idle => "idle",
            Self::Yawning => "yawning",
            Self::Dozing => "dozing",
            Self::Collapsing => "collapsing",
            Self::Sleeping => "sleeping",
            Self::Waking => "waking",
            Self::Dizzy => "dizzy",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.name() == name)
    }
}

/// What is on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub state: State,
    /// Which variant of the state: the number of sessions or subagents it starts at, 1 if it has
    /// no variants.
    pub tier: usize,
    /// The kind of work, as a position in [`Rules::hints`](crate::Rules::hints).
    pub hint: Option<usize>,
}

impl From<State> for Shown {
    fn from(state: State) -> Self {
        Self {
            state,
            tier: 1,
            hint: None,
        }
    }
}
