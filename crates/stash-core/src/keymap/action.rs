//! What keys do, where, and how the help overlay groups them.

/// Where the app is, which decides what a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// Browsing the grid of items.
    Grid,
    /// One item, full size.
    Viewer,
    /// The help overlay.
    Help,
}

impl Scope {
    /// The scope's name in messages.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Viewer => "viewer",
            Self::Help => "help overlay",
        }
    }
}

/// Something a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    /// The item before the selected one.
    Left,
    /// The item after the selected one.
    Right,
    /// The item above, in the row before.
    Up,
    /// The item below, in the row after.
    Down,
    /// A screenful up.
    PageUp,
    /// A screenful down.
    PageDown,
    /// The first item.
    First,
    /// The last item.
    Last,
    /// Opens the selected item in the viewer.
    Open,
    /// Leaves the viewer or the help overlay.
    Back,
    /// Taller grid rows.
    Bigger,
    /// Shorter grid rows.
    Smaller,
    /// The next sort order.
    CycleSort,
    /// A new shuffle.
    Reshuffle,
    /// Shows or hides the help overlay.
    Help,
    /// Opens another library folder.
    ChooseLibrary,
}

impl Action {
    /// Every action, in help order.
    pub const ALL: [Self; 16] = [
        Self::Left,
        Self::Right,
        Self::Up,
        Self::Down,
        Self::PageUp,
        Self::PageDown,
        Self::First,
        Self::Last,
        Self::Open,
        Self::Back,
        Self::Bigger,
        Self::Smaller,
        Self::CycleSort,
        Self::Reshuffle,
        Self::Help,
        Self::ChooseLibrary,
    ];

    /// What the action does, for the help overlay.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Left => "Previous item",
            Self::Right => "Next item",
            Self::Up => "Item above",
            Self::Down => "Item below",
            Self::PageUp => "A screen up",
            Self::PageDown => "A screen down",
            Self::First => "First item",
            Self::Last => "Last item",
            Self::Open => "Open in the viewer",
            Self::Back => "Back to the grid",
            Self::Bigger => "Bigger thumbnails",
            Self::Smaller => "Smaller thumbnails",
            Self::CycleSort => "Next sort: newest, rating, resolution, shuffled",
            Self::Reshuffle => "Shuffle again",
            Self::Help => "Show or hide this help",
            Self::ChooseLibrary => "Choose the library folder",
        }
    }

    /// The help overlay section the action is listed in.
    pub const fn group(self) -> Group {
        match self {
            Self::Left
            | Self::Right
            | Self::Up
            | Self::Down
            | Self::PageUp
            | Self::PageDown
            | Self::First
            | Self::Last => Group::Move,
            Self::Open
            | Self::Back
            | Self::Bigger
            | Self::Smaller
            | Self::CycleSort
            | Self::Reshuffle
            | Self::Help => Group::View,
            Self::ChooseLibrary => Group::Library,
        }
    }
}

/// A section of the help overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Moving the selection.
    Move,
    /// What is shown and how.
    View,
    /// The library itself.
    Library,
}

impl Group {
    /// The section's heading.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::View => "View",
            Self::Library => "Library",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_descriptions_are_not_empty() {
        for action in Action::ALL {
            assert!(!action.description().is_empty(), "{action:?}");
        }
    }

    #[test]
    fn test_group_labels_are_not_empty() {
        for group in [Group::Move, Group::View, Group::Library] {
            assert_ne!(group.label(), "");
        }
    }
}
