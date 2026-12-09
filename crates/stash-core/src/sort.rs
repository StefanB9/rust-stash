//! Ordering the filtered items: by date, rating or resolution, or shuffled
//! from a seed.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::{Item, ItemId, Library};

/// How the grid is ordered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "by")]
pub enum Sort {
    /// Newest first.
    #[default]
    Added,
    /// Most stars first, then newest.
    Rating,
    /// Most pixels first, then newest.
    Resolution,
    /// A shuffle that only changes when the seed does.
    Random {
        /// The shuffle's seed, made by the caller.
        seed: u64,
    },
}

impl Sort {
    /// The next sort in the cycle; entering the shuffle uses `seed`.
    #[must_use]
    pub const fn next(self, seed: u64) -> Self {
        match self {
            Self::Added => Self::Rating,
            Self::Rating => Self::Resolution,
            Self::Resolution => Self::Random { seed },
            Self::Random { .. } => Self::Added,
        }
    }

    /// The sort's name in the status bar.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Added => "newest",
            Self::Rating => "rating",
            Self::Resolution => "resolution",
            Self::Random { .. } => "shuffled",
        }
    }
}

/// `SplitMix64`'s output function: a fast bijective mixer, so neighbouring
/// inputs land far apart.
pub const fn mix64(value: u64) -> u64 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Orders `ids` (dropping any not in the library). Ties fall back to the
/// id, so the order is total and repeatable. A shuffle places each item by a
/// key of its own, so a narrower filter keeps the order of a wider one.
pub fn arrange(library: &Library, ids: Vec<ItemId>, sort: Sort) -> Vec<ItemId> {
    let mut items: Vec<&Item> = ids.into_iter().filter_map(|id| library.get(id)).collect();
    match sort {
        Sort::Added => items.sort_by_key(|item| (Reverse(item.added()), item.id())),
        Sort::Rating => {
            items.sort_by_key(|item| (Reverse(item.rating()), Reverse(item.added()), item.id()));
        }
        Sort::Resolution => items.sort_by_key(|item| {
            let pixels = item.file().dimensions.map_or(0, crate::Dimensions::pixels);
            (Reverse(pixels), Reverse(item.added()), item.id())
        }),
        Sort::Random { seed } => items.sort_by_cached_key(|item| {
            let mut head = [0_u8; 8];
            head.copy_from_slice(&item.id().as_bytes()[..8]);
            (mix64(seed ^ u64::from_le_bytes(head)), item.id())
        }),
    }
    items.into_iter().map(Item::id).collect()
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use proptest::prelude::*;

    use super::*;
    use crate::filter::tests::fixture;

    fn seeds(order: &[ItemId]) -> Vec<u8> {
        order.iter().map(|id| id.as_bytes()[0]).collect()
    }

    #[test]
    fn test_sort_orders_by_each_key() -> Result<()> {
        let (library, _, _) = fixture()?;
        let ids: Vec<ItemId> = library.items().map(Item::id).collect();
        let order = |sort| seeds(&arrange(&library, ids.clone(), sort));
        assert_eq!(order(Sort::Added), [4, 3, 2, 1]);
        // 5★, 4★, 3★, unrated.
        assert_eq!(order(Sort::Rating), [1, 4, 2, 3]);
        // By pixel count, ties by date: 1 and 3 are both 1920×1080.
        assert_eq!(order(Sort::Resolution), [3, 1, 4, 2]);
        Ok(())
    }

    #[test]
    fn test_sort_cycles_through_every_key() {
        let start = Sort::Added;
        let shuffled = Sort::Random { seed: 9 };
        assert_eq!(start.next(9), Sort::Rating);
        assert_eq!(Sort::Rating.next(9), Sort::Resolution);
        assert_eq!(Sort::Resolution.next(9), shuffled);
        assert_eq!(shuffled.next(9), Sort::Added);
        assert_eq!(Sort::default(), Sort::Added);
    }

    #[test]
    fn test_sort_labels() {
        assert_eq!(Sort::Added.label(), "newest");
        assert_eq!(Sort::Rating.label(), "rating");
        assert_eq!(Sort::Resolution.label(), "resolution");
        assert_eq!(Sort::Random { seed: 1 }.label(), "shuffled");
    }

    #[test]
    fn test_mix64_spreads_neighbouring_inputs() {
        assert_ne!(mix64(0), mix64(1));
        assert_eq!(mix64(42), mix64(42));
        assert!(dhash_like_distance(mix64(1), mix64(2)) > 10);
    }

    fn dhash_like_distance(a: u64, b: u64) -> u32 {
        (a ^ b).count_ones()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_shuffle_is_a_deterministic_permutation(seed in any::<u64>()) {
            let (library, _, _) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let ids: Vec<ItemId> = library.items().map(Item::id).collect();
            let once = arrange(&library, ids.clone(), Sort::Random { seed });
            let again = arrange(&library, ids.clone(), Sort::Random { seed });
            prop_assert_eq!(&once, &again);
            let mut sorted = once.clone();
            sorted.sort();
            prop_assert_eq!(sorted, ids);
        }

        #[test]
        fn test_shuffle_of_a_subset_keeps_the_full_order(seed in any::<u64>(), drop in 0_usize..4) {
            let (library, _, _) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let ids: Vec<ItemId> = library.items().map(Item::id).collect();
            let full = arrange(&library, ids.clone(), Sort::Random { seed });
            let mut subset = ids;
            subset.remove(drop);
            let part = arrange(&library, subset, Sort::Random { seed });
            let expected: Vec<ItemId> = full.into_iter().filter(|id| part.contains(id)).collect();
            prop_assert_eq!(part, expected);
        }

        #[test]
        fn test_every_sort_is_a_permutation(pick in 0_usize..3) {
            let (library, _, _) = fixture().map_err(|e| TestCaseError::fail(e.to_string()))?;
            let ids: Vec<ItemId> = library.items().map(Item::id).collect();
            let sort = [Sort::Added, Sort::Rating, Sort::Resolution][pick];
            let mut order = arrange(&library, ids.clone(), sort);
            order.sort();
            prop_assert_eq!(order, ids);
        }
    }
}
