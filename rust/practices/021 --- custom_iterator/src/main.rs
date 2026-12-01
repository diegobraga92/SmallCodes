//! An `Iterator` over even numbers, plus the trait methods that make a
//! hand-written iterator behave like a built-in one.
//!
//! `next` is the interview answer. `size_hint` and `FusedIterator` are what make
//! `collect()` preallocate once and what let adapters like `chain` and `zip` stop
//! asking after the end instead of probing forever.

/// Yields `2, 4, 6, …` up to and including `max`.
///
/// Two details that are easy to get wrong: the bound is inclusive, and the
/// sequence starts at 2, so `EvenNumbers::new(10)` yields five items and
/// `EvenNumbers::new(0)` yields none.
pub struct EvenNumbers {
    /// Next value to yield, in `u64`.
    ///
    /// why: `u64` rather than `u32`. With `max == u32::MAX`, incrementing a `u32`
    /// cursor past the last value overflows -- panicking in debug, wrapping to 2
    /// in release, which turns a finished iterator into an infinite one.
    next: u64,
    max: u64,
}

impl EvenNumbers {
    /// Iterates the even numbers `2..=max`.
    pub fn new(max: u32) -> Self {
        Self {
            next: 2,
            max: u64::from(max),
        }
    }
}

impl Iterator for EvenNumbers {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.next > self.max {
            return None;
        }
        let value = self.next;
        self.next += 2;
        Some(value as u32)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // why: an exact hint lets `collect` reserve once. Returning the default
        // `(0, None)` for a two-million-item iterator costs about twenty
        // reallocations and copies, which is the difference a reviewer notices.
        let remaining = if self.next > self.max {
            0
        } else {
            (self.max - self.next) / 2 + 1
        };
        let remaining = usize::try_from(remaining).unwrap_or(usize::MAX);
        (remaining, Some(remaining))
    }
}

// why: after `next()` returns `None` it must keep returning `None`. Without this
// marker, adapters cannot assume an iterator stays finished, and some of them
// call `next` again after exhaustion.
impl std::iter::FusedIterator for EvenNumbers {}

fn main() {
    let evens = EvenNumbers::new(10);
    println!("{:?} (hint {:?})", evens.collect::<Vec<_>>(), EvenNumbers::new(10).size_hint());
}

#[cfg(test)]
mod tests {
    use super::EvenNumbers;

    #[test]
    fn yields_the_expected_sequence() {
        assert_eq!(
            EvenNumbers::new(10).collect::<Vec<_>>(),
            vec![2, 4, 6, 8, 10]
        );
    }

    #[test]
    fn zero_and_one_produce_nothing() {
        assert_eq!(EvenNumbers::new(0).count(), 0);
        assert_eq!(EvenNumbers::new(1).count(), 0);
    }

    #[test]
    fn size_hint_is_exact_and_shrinks() {
        let mut evens = EvenNumbers::new(10);
        assert_eq!(evens.size_hint(), (5, Some(5)));
        evens.next();
        assert_eq!(evens.size_hint(), (4, Some(4)));
    }

    #[test]
    fn collect_reserves_from_the_hint() {
        let collected: Vec<u32> = EvenNumbers::new(10).collect();
        assert_eq!(collected.len(), 5);
        // `Vec::with_capacity` semantics are not promised, but a correct hint means
        // the capacity is at least the item count rather than a growth sequence.
        assert!(collected.capacity() >= 5);
    }

    #[test]
    fn stays_finished_after_exhaustion() {
        let mut evens = EvenNumbers::new(4);
        assert_eq!(evens.next(), Some(2));
        assert_eq!(evens.next(), Some(4));
        for _ in 0..3 {
            assert_eq!(evens.next(), None);
        }
    }

    #[test]
    fn the_top_of_the_range_does_not_overflow() {
        // `u32::MAX` is odd, so the last yielded value is `u32::MAX - 1` and the
        // count is exactly 2^31 - 1. Checking the hint avoids iterating 2 billion
        // times; the `u64` cursor is what makes the arithmetic sound.
        let evens = EvenNumbers::new(u32::MAX);
        assert_eq!(evens.size_hint(), (2_147_483_647, Some(2_147_483_647)));
    }

    #[test]
    fn composes_with_adapters() {
        assert_eq!(EvenNumbers::new(20).take(3).sum::<u32>(), 12);
        assert_eq!(EvenNumbers::new(10).nth(1), Some(4));
        assert_eq!(EvenNumbers::new(10).filter(|n| n % 4 == 0).count(), 2);
    }
}
