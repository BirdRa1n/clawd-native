/// What a menu shows. Choosing reports the position of the action among all actions, from top to
/// bottom, with those of a submenu in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Action {
        title: String,
        checked: bool,
    },
    Submenu {
        title: String,
        items: Vec<MenuItem>,
    },
    /// A line between groups.
    Separator,
    /// Text that cannot be chosen.
    Label {
        title: String,
    },
}

impl From<&str> for MenuItem {
    fn from(title: &str) -> Self {
        Self::Action {
            title: title.to_string(),
            checked: false,
        }
    }
}
