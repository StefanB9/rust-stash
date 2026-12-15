//! What the window shows, without the window: the ordered items, the
//! selection, grid or viewer, the sort and the thumbnail size. Keys arrive as
//! [`Action`]s; the view only draws this state.

use stash_core::{
    Action, Filter, ItemId, Library, Scope, Sort,
    sort::{arrange, mix64},
};

use crate::{copy::CopyAs, layout::Grid};

/// The thumbnail row heights `Ctrl+=` and `Ctrl+-` step through, in pixels.
const ROW_HEIGHTS: [f32; 7] = [100.0, 140.0, 180.0, 240.0, 320.0, 420.0, 560.0];

/// The row height a new window starts with: an index into [`ROW_HEIGHTS`].
const DEFAULT_ROW_HEIGHT: usize = 2;

/// Whether the grid or one item fills the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The thumbnail grid.
    Grid,
    /// The selected item, full size.
    Viewer,
}

/// What an action changed, so the view knows what to redo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing.
    Unchanged,
    /// The selection, mode or overlay: redraw and keep the selection in view.
    Moved,
    /// The order of the items: lay the grid out again.
    Reordered,
    /// The row height: lay the grid out again.
    Resized,
    /// The app should ask for a library folder.
    ChooseLibrary,
    /// The app should put `item` on the clipboard; `moved` says the
    /// selection went on to the next item afterwards.
    Copy {
        /// The item to copy, chosen before any move.
        item: ItemId,
        /// What of it to copy.
        how: CopyAs,
        /// Whether the selection moved on.
        moved: bool,
    },
}

/// The browsing state of one window.
#[derive(Debug, Clone)]
pub struct Browser {
    filter: Filter,
    sort: Sort,
    seed: u64,
    order: Vec<ItemId>,
    cursor: usize,
    row_height: usize,
    mode: Mode,
    help: bool,
}

impl Browser {
    /// Shows every item of `library`, newest first. `seed` starts the
    /// shuffles; the app takes it from the clock.
    pub fn new(library: &Library, seed: u64) -> Self {
        let mut browser = Self {
            filter: Filter::default(),
            sort: Sort::default(),
            seed,
            order: Vec::new(),
            cursor: 0,
            row_height: DEFAULT_ROW_HEIGHT,
            mode: Mode::Grid,
            help: false,
        };
        browser.refresh(library);
        browser
    }

    /// The items shown, in order.
    pub fn order(&self) -> &[ItemId] {
        &self.order
    }

    /// The selected position in [`Self::order`]; 0 when there are no items.
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selected item.
    pub fn selected(&self) -> Option<ItemId> {
        self.order.get(self.cursor).copied()
    }

    /// Grid or viewer.
    pub const fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether the help overlay is shown.
    pub const fn help_open(&self) -> bool {
        self.help
    }

    /// The current sort.
    pub const fn sort(&self) -> Sort {
        self.sort
    }

    /// The grid's target row height in pixels.
    pub fn row_height(&self) -> f32 {
        ROW_HEIGHTS[self.row_height]
    }

    /// Which key bindings apply now.
    pub const fn scope(&self) -> Scope {
        match (self.help, self.mode) {
            (true, _) => Scope::Help,
            (false, Mode::Grid) => Scope::Grid,
            (false, Mode::Viewer) => Scope::Viewer,
        }
    }

    /// Each shown item's width / height, for [`crate::layout::justify`];
    /// square when unknown.
    pub fn aspects(&self, library: &Library) -> Vec<f32> {
        self.order
            .iter()
            .map(|&id| {
                library
                    .get(id)
                    .and_then(|item| item.file().dimensions)
                    .map_or(1.0, stash_core::Dimensions::aspect)
            })
            .collect()
    }

    /// Selects position `index`, as a click does.
    pub fn select(&mut self, index: usize) {
        self.cursor = index.min(self.order.len().saturating_sub(1));
    }

    /// Filters and sorts `library` again after it changed, keeping the
    /// selected item selected if it is still shown.
    pub fn refresh(&mut self, library: &Library) {
        let selected = self.selected();
        self.order = arrange(library, self.filter.apply(library), self.sort);
        self.cursor = selected
            .and_then(|id| self.order.iter().position(|&shown| shown == id))
            .unwrap_or(0);
        if self.order.is_empty() {
            self.mode = Mode::Grid;
        }
    }

    /// Does what a key asked. `grid` is the current layout, for moving up
    /// and down; `page_rows` is how many rows fit on screen.
    pub fn apply(
        &mut self,
        action: Action,
        library: &Library,
        grid: &Grid,
        page_rows: usize,
    ) -> Outcome {
        match action {
            Action::Left => self.move_to(self.cursor.saturating_sub(1)),
            Action::Right => self.move_to(self.cursor + 1),
            Action::Up => self.move_to(grid.above(self.cursor)),
            Action::Down => self.move_to(grid.below(self.cursor)),
            Action::PageUp => {
                let target = (0..page_rows.max(1)).fold(self.cursor, |at, _| grid.above(at));
                self.move_to(target)
            }
            Action::PageDown => {
                let target = (0..page_rows.max(1)).fold(self.cursor, |at, _| grid.below(at));
                self.move_to(target)
            }
            Action::First => self.move_to(0),
            Action::Last => self.move_to(self.order.len().saturating_sub(1)),
            Action::Open => self.show(Mode::Viewer),
            Action::Back if self.help => {
                self.help = false;
                Outcome::Moved
            }
            Action::Back => self.show(Mode::Grid),
            Action::Help => {
                self.help = !self.help;
                Outcome::Moved
            }
            Action::Bigger => self.resize(self.row_height + 1),
            Action::Smaller => match self.row_height.checked_sub(1) {
                Some(smaller) => self.resize(smaller),
                None => Outcome::Unchanged,
            },
            Action::CycleSort => {
                self.sort = self.sort.next(self.seed);
                self.refresh(library);
                Outcome::Reordered
            }
            Action::Reshuffle => {
                self.seed = mix64(self.seed);
                self.sort = Sort::Random { seed: self.seed };
                self.cursor = 0;
                self.order = arrange(library, self.filter.apply(library), self.sort);
                Outcome::Reordered
            }
            Action::ChooseLibrary => Outcome::ChooseLibrary,
            Action::CopyFile => self.copy(CopyAs::File, false),
            Action::CopyPicture => self.copy(CopyAs::Picture, false),
            Action::CopyPath => self.copy(CopyAs::Path, false),
            Action::CopyNext => self.copy(CopyAs::File, true),
        }
    }

    fn move_to(&mut self, index: usize) -> Outcome {
        let index = index.min(self.order.len().saturating_sub(1));
        if index == self.cursor {
            return Outcome::Unchanged;
        }
        self.cursor = index;
        Outcome::Moved
    }

    /// Copies the selection, then moves on if `next` and there is a next.
    fn copy(&mut self, how: CopyAs, next: bool) -> Outcome {
        let Some(item) = self.selected() else {
            return Outcome::Unchanged;
        };
        let moved = next && self.move_to(self.cursor + 1) == Outcome::Moved;
        Outcome::Copy { item, how, moved }
    }

    fn show(&mut self, mode: Mode) -> Outcome {
        if self.mode == mode || (mode == Mode::Viewer && self.order.is_empty()) {
            return Outcome::Unchanged;
        }
        self.mode = mode;
        Outcome::Moved
    }

    fn resize(&mut self, step: usize) -> Outcome {
        if step >= ROW_HEIGHTS.len() || step == self.row_height {
            return Outcome::Unchanged;
        }
        self.row_height = step;
        Outcome::Resized
    }
}

#[cfg(test)]
mod tests;
