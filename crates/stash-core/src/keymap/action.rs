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
    /// Copies the selected file, to paste into an upload field or a folder.
    CopyFile,
    /// Copies the selected still as a picture.
    CopyPicture,
    /// Copies the selected file's full path as text.
    CopyPath,
    /// Copies the selected file, then selects the next item.
    CopyNext,
    /// Opens another library folder.
    ChooseLibrary,
}

impl Action {
    /// Every action, in help order.
    pub const ALL: [Self; 20] = [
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
        Self::CopyFile,
        Self::CopyPicture,
        Self::CopyPath,
        Self::CopyNext,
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
            Self::CopyFile => "Copy the file, to paste anywhere",
            Self::CopyPicture => "Copy the picture (stills only)",
            Self::CopyPath => "Copy the file's path",
            Self::CopyNext => "Copy the file, then go to the next",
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
            Self::CopyFile | Self::CopyPicture | Self::CopyPath | Self::CopyNext => Group::Copy,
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
    /// Putting the selected item on the clipboard.
    Copy,
    /// The library itself.
    Library,
}

impl Group {
    /// Every group, in help order.
    pub const ALL: [Self; 4] = [Self::Move, Self::View, Self::Copy, Self::Library];

    /// The section's heading.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::View => "View",
            Self::Copy => "Copy",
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
        for group in Group::ALL {
            assert_ne!(group.label(), "");
        }
    }

    #[test]
    fn test_group_all_is_in_order_and_covers_every_action() {
        let mut sorted = Group::ALL;
        sorted.sort();
        assert_eq!(sorted, Group::ALL);
        for action in Action::ALL {
            assert!(Group::ALL.contains(&action.group()), "{action:?}");
        }
    }

    #[test]
    fn test_copy_actions_are_in_the_copy_group() {
        for action in [
            Action::CopyFile,
            Action::CopyPicture,
            Action::CopyPath,
            Action::CopyNext,
        ] {
            assert_eq!(action.group(), Group::Copy);
        }
    }
}
