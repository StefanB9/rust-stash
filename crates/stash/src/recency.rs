//! Least-recently-used bookkeeping for the image caches: which keys to keep
//! and which to evict, without the images themselves.

use std::collections::VecDeque;

/// Remembers up to `capacity` keys, most recently used first.
#[derive(Debug, Clone)]
pub struct Recency<K> {
    capacity: usize,
    order: VecDeque<K>,
}

impl<K: PartialEq> Recency<K> {
    /// Keeps at most `capacity` keys (at least one).
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            capacity,
            order: VecDeque::with_capacity(capacity),
        }
    }

    /// Whether `key` is kept.
    #[cfg(test)]
    pub fn contains(&self, key: &K) -> bool {
        self.order.contains(key)
    }

    /// How many keys are kept.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Marks `key` as just used, adding it if new; returns the key evicted
    /// to make room, if any.
    pub fn touch(&mut self, key: K) -> Option<K> {
        if let Some(at) = self.order.iter().position(|kept| *kept == key) {
            self.order.remove(at);
            self.order.push_front(key);
            return None;
        }
        let evicted = (self.order.len() == self.capacity)
            .then(|| self.order.pop_back())
            .flatten();
        self.order.push_front(key);
        evicted
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn test_recency_keeps_up_to_capacity() {
        let mut recency = Recency::new(2);
        assert_eq!(recency.touch(1), None);
        assert_eq!(recency.touch(2), None);
        assert_eq!(recency.touch(3), Some(1));
        assert_eq!(recency.len(), 2);
        assert!(!recency.contains(&1));
    }

    #[test]
    fn test_recency_touch_protects_from_eviction() {
        let mut recency = Recency::new(2);
        recency.touch(1);
        recency.touch(2);
        assert_eq!(recency.touch(1), None);
        assert_eq!(recency.touch(3), Some(2));
        assert!(recency.contains(&1));
    }

    #[test]
    fn test_recency_zero_capacity_keeps_one() {
        let mut recency = Recency::new(0);
        assert_eq!(recency.touch(1), None);
        assert_eq!(recency.touch(2), Some(1));
        assert_eq!(recency.len(), 1);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn test_recency_never_exceeds_capacity_and_keeps_the_latest(
            capacity in 1_usize..8,
            keys in proptest::collection::vec(0_u8..12, 1..60),
        ) {
            let mut recency = Recency::new(capacity);
            for &key in &keys {
                let evicted = recency.touch(key);
                prop_assert!(recency.len() <= capacity);
                prop_assert!(recency.contains(&key));
                prop_assert_ne!(evicted, Some(key));
            }
        }
    }
}
