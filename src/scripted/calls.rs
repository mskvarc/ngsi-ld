//! How many calls an expectation answers, and the count of the calls it answered.

use std::sync::atomic::{AtomicU64, Ordering};

/// How many calls an expectation answers, and how many [`Script::verify`](crate::scripted::Script::verify) requires.
///
/// The enum is exhaustive: an expectation is called at least once, a fixed number of times, or any number of times.
///
/// ```
/// use ngsi_ld::scripted::Calls;
///
/// assert_eq!(Calls::default(), Calls::AtLeastOnce);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Calls {
    /// Every matching request, and at least one.
    #[default]
    AtLeastOnce,
    /// The first this many matching requests, and exactly that many: a later one falls through to the next
    /// expectation that matches it.
    Exactly(u32),
    /// Any number of matching requests, none included.
    Any,
}

impl Calls {
    /// Whether `taken` calls are what this asks for.
    pub(crate) fn is_met_by(self, taken: u64) -> bool {
        match self {
            Self::AtLeastOnce => taken > 0,
            Self::Exactly(count) => taken == u64::from(count),
            Self::Any => true,
        }
    }
}

/// The calls an expectation answered, counted atomically, so concurrent requests each take a call of their own.
#[derive(Debug, Default)]
pub(crate) struct CallCount(AtomicU64);

impl CallCount {
    /// Takes a call when `calls` leaves one: its number, the first being 0; `None` when the expectation has answered
    /// every call it answers.
    pub(crate) fn reserve(&self, calls: Calls) -> Option<u64> {
        self.0
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |taken| match calls {
                Calls::Exactly(count) => (taken < u64::from(count)).then_some(taken + 1),
                Calls::AtLeastOnce | Calls::Any => taken.checked_add(1),
            })
            .ok()
    }

    /// The calls taken.
    pub(crate) fn taken(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{Calls, calls::CallCount};
    use pretty_assertions::assert_eq;
    use std::{sync::Arc, thread};

    #[test]
    fn an_exact_count_reserves_that_many_calls_numbered_from_zero() {
        let count = CallCount::default();
        assert_eq!(count.reserve(Calls::Exactly(2)), Some(0));
        assert_eq!(count.reserve(Calls::Exactly(2)), Some(1));
        assert_eq!(count.reserve(Calls::Exactly(2)), None);
        assert_eq!(count.taken(), 2);
    }

    #[test]
    fn an_exact_count_of_zero_reserves_nothing() {
        assert_eq!(CallCount::default().reserve(Calls::Exactly(0)), None);
    }

    #[test]
    fn at_least_once_and_any_never_run_out() {
        for calls in [Calls::AtLeastOnce, Calls::Any] {
            let count = CallCount::default();
            for expected in 0..5 {
                assert_eq!(count.reserve(calls), Some(expected), "{calls:?}");
            }
        }
    }

    #[test]
    fn concurrent_reservations_take_every_call_once() {
        let count = Arc::new(CallCount::default());
        let mut threads = Vec::new();
        for _ in 0..16 {
            let count = Arc::clone(&count);
            threads.push(thread::spawn(move || {
                (0..8).filter_map(|_| count.reserve(Calls::Exactly(100))).collect::<Vec<_>>()
            }));
        }
        let mut taken: Vec<u64> = threads.into_iter().flat_map(|thread| thread.join().unwrap()).collect();
        taken.sort_unstable();
        assert_eq!(taken, (0..100).collect::<Vec<_>>());
        assert_eq!(count.taken(), 100);
    }

    #[test]
    fn each_count_is_met_by_what_it_asks_for() {
        assert!(!Calls::AtLeastOnce.is_met_by(0));
        assert!(Calls::AtLeastOnce.is_met_by(3));
        assert!(Calls::Exactly(2).is_met_by(2));
        assert!(!Calls::Exactly(2).is_met_by(1));
        assert!(Calls::Any.is_met_by(0));
    }
}
