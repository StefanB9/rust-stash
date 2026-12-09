//! What the window shows, without the window: the ordered items, the
//! selection, grid or viewer, the sort and the thumbnail size. Keys arrive as
//! [`Action`]s; the view only draws this state.

use stash_core::{
    Action, Filter, ItemId, Library, Scope, Sort,
    sort::{arrange, mix64},
};

use crate::layout::Grid;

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
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;
    use stash_core::{Dimensions, Item, ItemFile, MediaKind, Rating, RelPath, Timestamp};

    use super::*;
    use crate::layout::justify;

    /// Items 1..=count, added in that order, all square; item `n` has
    /// `n % 6` stars.
    fn library(count: u8) -> Result<Library> {
        let mut library = Library::default();
        for n in 1..=count {
            let file = ItemFile {
                path: RelPath::new(&format!("_unfiled/{n}.jpg"))?,
                original_name: format!("{n}.jpg"),
                kind: MediaKind::Still,
                dimensions: Some(Dimensions::new(100, 100)),
                duration_ms: None,
                bytes: 1,
                dhash: None,
            };
            let id = ItemId::from_bytes([n; 32]);
            library.insert(Item::new(id, file, Timestamp(i64::from(n))))?;
            library.set_rating(id, Rating::new(n % 6)?)?;
        }
        Ok(library)
    }

    fn id(n: u8) -> ItemId {
        ItemId::from_bytes([n; 32])
    }

    /// Four squares per row at 800 px.
    fn grid(browser: &Browser, library: &Library) -> Grid {
        justify(&browser.aspects(library), 800.0, 200.0, 4.0)
    }

    fn act(browser: &mut Browser, library: &Library, action: Action) -> Outcome {
        let grid = grid(browser, library);
        browser.apply(action, library, &grid, 2)
    }

    #[test]
    fn test_browser_new_orders_newest_first() -> Result<()> {
        let library = library(3)?;
        let browser = Browser::new(&library, 7);
        assert_eq!(browser.order(), [id(3), id(2), id(1)]);
        assert_eq!(browser.selected(), Some(id(3)));
        assert_eq!(browser.mode(), Mode::Grid);
        Ok(())
    }

    #[test]
    fn test_browser_right_and_left_move_and_stop() -> Result<()> {
        let library = library(3)?;
        let mut browser = Browser::new(&library, 7);
        assert_eq!(
            act(&mut browser, &library, Action::Left),
            Outcome::Unchanged
        );
        assert_eq!(act(&mut browser, &library, Action::Right), Outcome::Moved);
        assert_eq!(browser.cursor(), 1);
        act(&mut browser, &library, Action::Right);
        assert_eq!(
            act(&mut browser, &library, Action::Right),
            Outcome::Unchanged
        );
        assert_eq!(browser.cursor(), 2);
        Ok(())
    }

    #[test]
    fn test_browser_first_and_last() -> Result<()> {
        let library = library(5)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::Last);
        assert_eq!(browser.cursor(), 4);
        act(&mut browser, &library, Action::First);
        assert_eq!(browser.cursor(), 0);
        Ok(())
    }

    #[test]
    fn test_browser_down_and_up_follow_the_grid() -> Result<()> {
        let library = library(9)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::Right);
        act(&mut browser, &library, Action::Down);
        assert_eq!(browser.cursor(), 5);
        act(&mut browser, &library, Action::Up);
        assert_eq!(browser.cursor(), 1);
        Ok(())
    }

    #[test]
    fn test_browser_page_down_moves_page_rows() -> Result<()> {
        let library = library(12)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::PageDown);
        assert_eq!(browser.cursor(), 8);
        act(&mut browser, &library, Action::PageUp);
        assert_eq!(browser.cursor(), 0);
        Ok(())
    }

    #[test]
    fn test_browser_open_and_back() -> Result<()> {
        let library = library(2)?;
        let mut browser = Browser::new(&library, 7);
        assert_eq!(browser.scope(), Scope::Grid);
        act(&mut browser, &library, Action::Open);
        assert_eq!(browser.mode(), Mode::Viewer);
        assert_eq!(browser.scope(), Scope::Viewer);
        act(&mut browser, &library, Action::Back);
        assert_eq!(browser.mode(), Mode::Grid);
        Ok(())
    }

    #[test]
    fn test_browser_open_needs_an_item() {
        let library = Library::default();
        let mut browser = Browser::new(&library, 7);
        assert_eq!(
            act(&mut browser, &library, Action::Open),
            Outcome::Unchanged
        );
        assert_eq!(browser.mode(), Mode::Grid);
    }

    #[test]
    fn test_browser_help_toggles_and_back_closes_it_first() -> Result<()> {
        let library = library(2)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::Open);
        act(&mut browser, &library, Action::Help);
        assert!(browser.help_open());
        assert_eq!(browser.scope(), Scope::Help);
        act(&mut browser, &library, Action::Back);
        assert!(!browser.help_open());
        assert_eq!(browser.mode(), Mode::Viewer);
        act(&mut browser, &library, Action::Help);
        act(&mut browser, &library, Action::Help);
        assert!(!browser.help_open());
        Ok(())
    }

    #[test]
    fn test_browser_row_height_steps_and_stops() -> Result<()> {
        let library = library(1)?;
        let mut browser = Browser::new(&library, 7);
        let start = browser.row_height();
        assert_eq!(
            act(&mut browser, &library, Action::Bigger),
            Outcome::Resized
        );
        assert!(browser.row_height() > start);
        for _ in 0..20 {
            act(&mut browser, &library, Action::Bigger);
        }
        assert_eq!(
            act(&mut browser, &library, Action::Bigger),
            Outcome::Unchanged
        );
        for _ in 0..20 {
            act(&mut browser, &library, Action::Smaller);
        }
        assert!(browser.row_height() < start);
        assert_eq!(
            act(&mut browser, &library, Action::Smaller),
            Outcome::Unchanged
        );
        Ok(())
    }

    #[test]
    fn test_browser_cycle_sort_keeps_the_selection() -> Result<()> {
        let library = library(5)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::Right);
        let selected = browser.selected();
        assert_eq!(
            act(&mut browser, &library, Action::CycleSort),
            Outcome::Reordered
        );
        assert_eq!(browser.sort(), Sort::Rating);
        assert_eq!(browser.selected(), selected);
        // Item 5 has five stars.
        assert_eq!(browser.order().first(), Some(&id(5)));
        Ok(())
    }

    #[test]
    fn test_browser_reshuffle_starts_at_the_top_with_a_new_seed() -> Result<()> {
        let library = library(8)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::Last);
        act(&mut browser, &library, Action::Reshuffle);
        let Sort::Random { seed: first } = browser.sort() else {
            anyhow::bail!("reshuffle did not shuffle");
        };
        assert_eq!(browser.cursor(), 0);
        act(&mut browser, &library, Action::Reshuffle);
        let Sort::Random { seed: second } = browser.sort() else {
            anyhow::bail!("reshuffle did not shuffle");
        };
        assert_ne!(first, second);
        Ok(())
    }

    #[test]
    fn test_browser_reshuffle_is_deterministic() -> Result<()> {
        let library = library(8)?;
        let mut a = Browser::new(&library, 42);
        let mut b = Browser::new(&library, 42);
        act(&mut a, &library, Action::Reshuffle);
        act(&mut b, &library, Action::Reshuffle);
        assert_eq!(a.order(), b.order());
        Ok(())
    }

    #[test]
    fn test_browser_choose_library_is_left_to_the_app() -> Result<()> {
        let library = library(1)?;
        let mut browser = Browser::new(&library, 7);
        assert_eq!(
            act(&mut browser, &library, Action::ChooseLibrary),
            Outcome::ChooseLibrary
        );
        Ok(())
    }

    #[test]
    fn test_browser_select_clamps() -> Result<()> {
        let library = library(3)?;
        let mut browser = Browser::new(&library, 7);
        browser.select(1);
        assert_eq!(browser.cursor(), 1);
        browser.select(99);
        assert_eq!(browser.cursor(), 2);
        Ok(())
    }

    #[test]
    fn test_browser_refresh_keeps_the_selected_item() -> Result<()> {
        let mut library = library(3)?;
        let mut browser = Browser::new(&library, 7);
        browser.select(1);
        library.remove(id(3)).context("remove")?;
        browser.refresh(&library);
        assert_eq!(browser.selected(), Some(id(2)));
        assert_eq!(browser.cursor(), 0);
        Ok(())
    }

    #[test]
    fn test_browser_refresh_of_an_emptied_library_leaves_the_viewer() -> Result<()> {
        let mut library = library(1)?;
        let mut browser = Browser::new(&library, 7);
        act(&mut browser, &library, Action::Open);
        library.remove(id(1)).context("remove")?;
        browser.refresh(&library);
        assert_eq!(browser.selected(), None);
        assert_eq!(browser.mode(), Mode::Grid);
        Ok(())
    }

    #[test]
    fn test_browser_aspects_default_to_square() -> Result<()> {
        let mut library = Library::default();
        let file = ItemFile {
            path: RelPath::new("_unfiled/a.mp4")?,
            original_name: "a.mp4".to_owned(),
            kind: MediaKind::Video,
            dimensions: None,
            duration_ms: None,
            bytes: 1,
            dhash: None,
        };
        library.insert(Item::new(id(1), file, Timestamp(1)))?;
        let browser = Browser::new(&library, 7);
        assert_eq!(browser.aspects(&library), [1.0]);
        Ok(())
    }

    fn any_action() -> impl Strategy<Value = Action> {
        proptest::sample::select(Action::ALL.to_vec())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_browser_cursor_stays_on_an_item(
            count in 0_u8..20,
            actions in proptest::collection::vec(any_action(), 0..40),
        ) {
            let library = library(count).map_err(|e| TestCaseError::fail(e.to_string()))?;
            let mut browser = Browser::new(&library, 7);
            for action in actions {
                act(&mut browser, &library, action);
                prop_assert!(browser.cursor() < browser.order().len().max(1));
                prop_assert_eq!(browser.selected().is_some(), count > 0);
                if count == 0 {
                    prop_assert_eq!(browser.mode(), Mode::Grid);
                }
            }
        }
    }
}
