//! Wall-clock time behind a trait.
//!
//! The core never reads a real clock, so that tests are deterministic: front
//! ends implement [`WallClock`] over their own time source, tests over a fake.

use std::time::Duration;

/// A monotonic wall-clock reading: time elapsed since an arbitrary, fixed
/// origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallInstant(Duration);

impl WallInstant {
    /// The instant `elapsed` after the clock's origin.
    pub const fn from_elapsed(elapsed: Duration) -> Self {
        Self(elapsed)
    }

    /// Time from `earlier` to `self`, or zero if `earlier` is later.
    pub const fn saturating_since(self, earlier: Self) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
}

/// A monotonic source of wall-clock time, implemented by each front end.
pub trait WallClock {
    /// The current reading.
    fn now(&self) -> WallInstant;
}

/// Measures the time since it was started on a [`WallClock`].
#[derive(Debug)]
pub struct Stopwatch<'clock, C: WallClock> {
    clock: &'clock C,
    start: WallInstant,
}

impl<'clock, C: WallClock> Stopwatch<'clock, C> {
    /// A stopwatch started now.
    pub fn start(clock: &'clock C) -> Self {
        Self {
            clock,
            start: clock.now(),
        }
    }

    /// Time since the stopwatch was started.
    pub fn elapsed(&self) -> Duration {
        self.clock.now().saturating_since(self.start)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// A clock that only moves when told to.
    struct FakeClock(Cell<Duration>);

    impl FakeClock {
        fn advance(&self, by: Duration) {
            self.0.set(self.0.get() + by);
        }
    }

    impl WallClock for FakeClock {
        fn now(&self) -> WallInstant {
            WallInstant::from_elapsed(self.0.get())
        }
    }

    #[test]
    fn test_wall_instant_saturating_since_never_negative() {
        let early = WallInstant::from_elapsed(Duration::from_secs(1));
        let late = WallInstant::from_elapsed(Duration::from_secs(3));
        assert_eq!(late.saturating_since(early), Duration::from_secs(2));
        assert_eq!(early.saturating_since(late), Duration::ZERO);
    }

    #[test]
    fn test_stopwatch_elapsed_follows_the_clock() {
        let clock = FakeClock(Cell::new(Duration::from_secs(10)));
        let stopwatch = Stopwatch::start(&clock);
        assert_eq!(stopwatch.elapsed(), Duration::ZERO);
        clock.advance(Duration::from_millis(1500));
        assert_eq!(stopwatch.elapsed(), Duration::from_millis(1500));
    }
}
