//! The justified grid: thumbnails keep their aspect ratio and every row but
//! the last fills the width exactly, as in a photo gallery. Pure geometry,
//! so it is tested without a window.

/// Aspect ratios outside this range are clamped, so one panorama or sliver
/// cannot take over a row or vanish.
const MIN_ASPECT: f32 = 0.25;
const MAX_ASPECT: f32 = 4.0;

/// The narrowest width laid out, so a minimised window still has rows.
const MIN_WIDTH: f32 = 50.0;

/// A run of items shown side by side at one height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    /// The first item's index.
    pub start: usize,
    /// One past the last item's index.
    pub end: usize,
    /// The row's height in pixels.
    pub height: f32,
}

/// Where an item sits inside its row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Distance from the row's left edge.
    pub x: f32,
    /// The thumbnail's width; its height is the row's.
    pub width: f32,
}

/// The laid-out grid.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grid {
    rows: Vec<Row>,
    tiles: Vec<Tile>,
    row_of: Vec<usize>,
}

/// Lays items with the given aspect ratios (width / height) into rows of
/// `width` pixels, aiming for `target` pixel high rows, `gap` pixels apart.
///
/// Items are added to a row until it would be wider than `width` at the
/// target height; the row is then scaled down to fit exactly. The last row
/// keeps the target height.
pub fn justify(aspects: &[f32], width: f32, target: f32, gap: f32) -> Grid {
    let width = width.max(MIN_WIDTH);
    let mut grid = Grid {
        rows: Vec::new(),
        tiles: Vec::with_capacity(aspects.len()),
        row_of: Vec::with_capacity(aspects.len()),
    };
    let clamped = |aspect: f32| {
        if aspect.is_finite() {
            aspect.clamp(MIN_ASPECT, MAX_ASPECT)
        } else {
            1.0
        }
    };
    let mut start = 0;
    let mut sum = 0.0;
    for (index, &aspect) in aspects.iter().enumerate() {
        sum += clamped(aspect);
        let gaps = gap * gap_count(start, index + 1);
        if sum * target + gaps >= width {
            grid.push_row(
                aspects,
                start,
                index + 1,
                (width - gaps) / sum,
                gap,
                clamped,
            );
            start = index + 1;
            sum = 0.0;
        }
    }
    if start < aspects.len() {
        grid.push_row(aspects, start, aspects.len(), target, gap, clamped);
    }
    grid
}

/// The gaps between the items `start..end`.
#[allow(clippy::cast_precision_loss)] // SAFETY: a row has far fewer than 2^24 items
fn gap_count(start: usize, end: usize) -> f32 {
    end.saturating_sub(start).saturating_sub(1) as f32
}

impl Grid {
    fn push_row(
        &mut self,
        aspects: &[f32],
        start: usize,
        end: usize,
        height: f32,
        gap: f32,
        clamped: impl Fn(f32) -> f32,
    ) {
        let row = self.rows.len();
        let mut x = 0.0;
        for &aspect in &aspects[start..end] {
            let width = clamped(aspect) * height;
            self.tiles.push(Tile { x, width });
            self.row_of.push(row);
            x += width + gap;
        }
        self.rows.push(Row { start, end, height });
    }

    /// The rows, top to bottom.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// How many items are laid out.
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// Where item `index` sits in its row.
    pub fn tile(&self, index: usize) -> Option<Tile> {
        self.tiles.get(index).copied()
    }

    /// The row item `index` is in.
    pub fn row_of(&self, index: usize) -> Option<usize> {
        self.row_of.get(index).copied()
    }

    /// The item in the row below whose centre is nearest; `index` itself in
    /// the last row.
    pub fn below(&self, index: usize) -> usize {
        self.vertical(index, |row| row + 1)
    }

    /// The item in the row above whose centre is nearest; `index` itself in
    /// the first row.
    pub fn above(&self, index: usize) -> usize {
        self.vertical(index, |row| row.wrapping_sub(1))
    }

    fn vertical(&self, index: usize, step: impl Fn(usize) -> usize) -> usize {
        let index = index.min(self.len().saturating_sub(1));
        let (Some(tile), Some(row)) = (self.tile(index), self.row_of(index)) else {
            return index;
        };
        let Some(target) = self.rows.get(step(row)) else {
            return index;
        };
        let centre = tile.x + tile.width / 2.0;
        let distance = |candidate: usize| {
            self.tile(candidate)
                .map_or(f32::INFINITY, |t| (t.x + t.width / 2.0 - centre).abs())
        };
        (target.start..target.end)
            .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
            .unwrap_or(index)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use proptest::prelude::*;

    use super::*;

    const GAP: f32 = 4.0;

    #[test]
    fn test_justify_empty_has_no_rows() {
        let grid = justify(&[], 1000.0, 200.0, GAP);
        assert_eq!(grid.rows().len(), 0);
        assert_eq!(grid.len(), 0);
    }

    #[test]
    fn test_justify_fills_full_rows_exactly() -> Result<()> {
        // Five squares at 200 px need 1016 px: the first four fill 800.
        let grid = justify(&[1.0; 5], 800.0, 200.0, GAP);
        let first = grid.rows().first().context("no rows")?;
        assert_eq!((first.start, first.end), (0, 4));
        let right = grid.tile(3).context("no tile")?;
        assert!((right.x + right.width - 800.0).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn test_justify_shrinks_full_rows_below_target() -> Result<()> {
        let grid = justify(&[1.0; 5], 800.0, 200.0, GAP);
        let first = grid.rows().first().context("no rows")?;
        assert!(first.height <= 200.0);
        assert!(first.height > 150.0);
        Ok(())
    }

    #[test]
    fn test_justify_last_row_keeps_target_height() -> Result<()> {
        let grid = justify(&[1.0; 5], 800.0, 200.0, GAP);
        let last = grid.rows().last().context("no rows")?;
        assert_eq!((last.start, last.end), (4, 5));
        assert!((last.height - 200.0).abs() < f32::EPSILON);
        Ok(())
    }

    #[test]
    fn test_justify_clamps_extreme_aspects() -> Result<()> {
        let grid = justify(&[100.0, 0.001], 800.0, 200.0, GAP);
        for index in 0..2 {
            let tile = grid.tile(index).context("no tile")?;
            assert!(tile.width.is_finite() && tile.width > 0.0);
        }
        Ok(())
    }

    #[test]
    fn test_justify_survives_a_zero_width_window() {
        let grid = justify(&[1.0, 2.0], 0.0, 200.0, GAP);
        assert_eq!(grid.len(), 2);
    }

    #[test]
    fn test_grid_row_of_finds_the_row() {
        let grid = justify(&[1.0; 5], 800.0, 200.0, GAP);
        assert_eq!(grid.row_of(0), Some(0));
        assert_eq!(grid.row_of(4), Some(1));
        assert_eq!(grid.row_of(5), None);
    }

    #[test]
    fn test_grid_down_picks_nearest_centre() {
        // Row 0: four squares; row 1: one wide tile under the left half.
        let grid = justify(&[1.0, 1.0, 1.0, 1.0, 2.0], 800.0, 200.0, GAP);
        assert_eq!(grid.below(0), 4);
        assert_eq!(grid.below(3), 4);
    }

    #[test]
    fn test_grid_up_picks_nearest_centre() {
        let grid = justify(&[1.0, 1.0, 1.0, 1.0, 1.0], 800.0, 200.0, GAP);
        assert_eq!(grid.above(4), 0);
    }

    #[test]
    fn test_grid_up_and_down_stop_at_the_edges() {
        let grid = justify(&[1.0; 5], 800.0, 200.0, GAP);
        assert_eq!(grid.above(2), 2);
        assert_eq!(grid.below(4), 4);
    }

    #[test]
    fn test_grid_steps_past_the_end_are_clamped() {
        let grid = justify(&[1.0; 5], 800.0, 200.0, GAP);
        assert_eq!(grid.below(99), 4);
        let empty = justify(&[], 800.0, 200.0, GAP);
        assert_eq!(empty.below(0), 0);
        assert_eq!(empty.above(0), 0);
    }

    fn aspects() -> impl Strategy<Value = Vec<f32>> {
        proptest::collection::vec(0.05_f32..20.0, 0..80)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_justify_rows_cover_every_item_in_order(
            aspects in aspects(),
            width in 100.0_f32..3000.0,
            target in 60.0_f32..600.0,
        ) {
            let grid = justify(&aspects, width, target, GAP);
            let mut next = 0;
            for row in grid.rows() {
                prop_assert_eq!(row.start, next);
                prop_assert!(row.end > row.start);
                next = row.end;
            }
            prop_assert_eq!(next, aspects.len());
            prop_assert_eq!(grid.len(), aspects.len());
        }

        #[test]
        fn test_justify_full_rows_end_at_the_width(
            aspects in aspects(),
            width in 100.0_f32..3000.0,
            target in 60.0_f32..600.0,
        ) {
            let grid = justify(&aspects, width, target, GAP);
            let full = grid.rows().len().saturating_sub(1);
            for row in &grid.rows()[..full] {
                let last = grid.tile(row.end - 1).ok_or_else(|| {
                    TestCaseError::fail("row without tiles")
                })?;
                prop_assert!((last.x + last.width - width).abs() < 0.5);
                prop_assert!(row.height > 0.0 && row.height <= target + 0.01);
            }
        }

        #[test]
        fn test_justify_tiles_never_overlap(
            aspects in aspects(),
            width in 100.0_f32..3000.0,
            target in 60.0_f32..600.0,
        ) {
            let grid = justify(&aspects, width, target, GAP);
            for row in grid.rows() {
                for index in row.start + 1..row.end {
                    let (Some(left), Some(right)) = (grid.tile(index - 1), grid.tile(index)) else {
                        return Err(TestCaseError::fail("missing tile"));
                    };
                    prop_assert!(right.x >= left.x + left.width);
                }
            }
        }

        #[test]
        fn test_grid_vertical_steps_move_one_row(
            aspects in aspects(),
            width in 100.0_f32..3000.0,
            pick in any::<proptest::sample::Index>(),
        ) {
            let grid = justify(&aspects, width, 200.0, GAP);
            if grid.len() == 0 {
                return Ok(());
            }
            let index = pick.index(grid.len());
            let row = grid.row_of(index);
            let down = grid.row_of(grid.below(index));
            let up = grid.row_of(grid.above(index));
            let last_row = grid.rows().len() - 1;
            prop_assert_eq!(down, row.map(|r| (r + 1).min(last_row)));
            prop_assert_eq!(up, row.map(|r| r.saturating_sub(1)));
        }
    }
}
