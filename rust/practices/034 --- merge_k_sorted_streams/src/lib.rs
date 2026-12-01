//! Merge `k` sorted iterators into one sorted iterator, one heap entry per live stream.
//!
//! * **A heap of heads, not a heap of everything.** The merge holds at most one buffered item per source,
//!   so memory is O(k) regardless of how long the streams are. That is the whole reason to do this
//!   incrementally instead of concatenating and sorting: `merge` of two 1 GB files needs 2 items of
//!   memory, `sort` needs 2 GB.
//! * **The cost of that is one element of lookahead per stream.** When the merge yields an item it must
//!   immediately pull the stream's next item to know what competes for the next slot. A source therefore
//!   observes `produced + k` reads, never more — a property this file measures with a counting wrapper
//!   rather than asserting in prose, because "it's streaming" is exactly the claim that quietly stops being
//!   true after a refactor.
//! * **`(value, index)` and not `value`.** Two streams can hold equal values, and a heap of bare values has
//!   no tie-break: the order would depend on `BinaryHeap`'s internal sift, which is not a contract. Carrying
//!   the stream index makes ties resolve to the *lower stream first*, which is stable in the only sense that
//!   can be tested — the same input always produces the same output, and equal items appear in stream order.
//! * **An exhausted stream is dropped, not kept as a tombstone.** `refill` sets the slot to `None` the first
//!   time a source returns `None`, so a merge of 1000 short streams shrinks its heap as they die instead of
//!   calling `next()` on exhausted iterators forever.
//! * **`size_hint` is honest.** One item per source is already buffered and visible, and each source's own
//!   upper bound is added on top; if any source has no bound, the merge has none.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A lazy merge of `k` sorted iterators.
pub struct MergeK<T, I: Iterator<Item = T>> {
    /// `Reverse` so `pop` yields the *smallest* head: a `BinaryHeap` is a max-heap.
    heap: BinaryHeap<Reverse<(T, usize)>>,
    /// One slot per source; `None` once that source is exhausted (the iterator is dropped).
    sources: Vec<Option<I>>,
    produced: usize,
    pulled: usize,
}

impl<T: Ord, I: Iterator<Item = T>> MergeK<T, I> {
    /// Pulls one item from every source, so construction costs `k` reads and no output.
    pub fn new(sources: Vec<I>) -> Self {
        let mut merge = Self {
            heap: BinaryHeap::with_capacity(sources.len()),
            sources: sources.into_iter().map(Some).collect(),
            produced: 0,
            pulled: 0,
        };
        for index in 0..merge.sources.len() {
            merge.refill(index);
        }
        merge
    }

    /// Number of sources still holding items.
    pub fn live_streams(&self) -> usize {
        self.sources.iter().filter(|slot| slot.is_some()).count()
    }

    /// Items yielded so far.
    pub fn produced(&self) -> usize {
        self.produced
    }

    /// Successful reads from the sources so far. Never exceeds `produced + k`.
    pub fn pulled(&self) -> usize {
        self.pulled
    }

    /// Yield the smallest item together with the index of the stream it came from.
    pub fn next_with_source(&mut self) -> Option<(T, usize)> {
        let Reverse((value, index)) = self.heap.pop()?;
        self.refill(index);
        self.produced += 1;
        Some((value, index))
    }

    /// Pull the next item from `index`, or retire the source if it is finished.
    ///
    /// The `and_then` keeps the borrow of `self.sources[index]` inside one expression: assigning `None`
    /// while a `&mut I` into the same `Vec` is alive would not compile, and working around that with an
    /// index dance is how people end up re-reading a slot that has been cleared.
    fn refill(&mut self, index: usize) {
        let next = self.sources[index].as_mut().and_then(Iterator::next);
        match next {
            Some(value) => {
                self.pulled += 1;
                self.heap.push(Reverse((value, index)));
            }
            None => self.sources[index] = None,
        }
    }
}

impl<T: Ord, I: Iterator<Item = T>> Iterator for MergeK<T, I> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.next_with_source().map(|(value, _)| value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // The buffered heads are an exact lower bound; each remaining source adds its own upper bound.
        let buffered = self.heap.len();
        let mut upper = Some(buffered);
        for source in self.sources.iter().flatten() {
            upper = match (upper, source.size_hint().1) {
                (Some(total), Some(rest)) => Some(total.saturating_add(rest)),
                _ => None,
            };
        }
        (buffered, upper)
    }
}

/// `MergeK::new` with the turbofish taken care of.
pub fn merge_k<T: Ord, I: Iterator<Item = T>>(sources: Vec<I>) -> MergeK<T, I> {
    MergeK::new(sources)
}

/// Eager convenience for tests, demos and small inputs.
pub fn merged_into_vec<T: Ord, I: Iterator<Item = T>>(sources: Vec<I>) -> Vec<T> {
    MergeK::new(sources).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// Counts calls to `next()`, including the one that returns `None`: the claim under test is about
    /// how far ahead the merge reads, and an exhausted call still costs a virtual call.
    struct Counting<I> {
        inner: I,
        calls: Rc<Cell<usize>>,
    }

    impl<I: Iterator> Iterator for Counting<I> {
        type Item = I::Item;

        fn next(&mut self) -> Option<I::Item> {
            self.calls.set(self.calls.get() + 1);
            self.inner.next()
        }
    }

    #[test]
    fn three_streams_merge_in_order() {
        let streams = vec![
            vec![1, 4, 7].into_iter(),
            vec![2, 5].into_iter(),
            vec![3, 6, 8, 9].into_iter(),
        ];
        assert_eq!(merged_into_vec(streams), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn equal_values_keep_stream_order() {
        // Every value ties, so the index in the key decides: stream 0, then 1, then 2.
        let streams = vec![
            vec![5, 5].into_iter(),
            vec![5].into_iter(),
            vec![5, 5].into_iter(),
        ];
        let mut merge = merge_k(streams);
        let mut ids = Vec::new();
        while let Some((value, index)) = merge.next_with_source() {
            assert_eq!(value, 5);
            ids.push(index);
        }
        assert_eq!(
            ids,
            [0, 0, 1, 2, 2],
            "ties resolve to the lower stream index"
        );
    }

    #[test]
    fn empty_streams_are_skipped_not_stalled_on() {
        let streams = vec![
            vec![].into_iter(),
            vec![1, 2].into_iter(),
            vec![].into_iter(),
            vec![3].into_iter(),
            vec![].into_iter(),
        ];
        assert_eq!(merged_into_vec(streams), [1, 2, 3]);
    }

    #[test]
    fn all_streams_empty_yields_nothing() {
        let streams: Vec<std::vec::IntoIter<i32>> =
            vec![Vec::new().into_iter(), Vec::new().into_iter()];
        let mut merge = merge_k(streams);
        assert_eq!(merge.next(), None);
        assert_eq!(
            merge.live_streams(),
            0,
            "both sources retired on construction"
        );
        assert_eq!(merge.produced(), 0);
        assert_eq!(merge.pulled(), 0);
    }

    #[test]
    fn no_stream_is_read_more_than_one_item_ahead() {
        // Five streams of 200 values each, interleaved so every step pops a different source.
        let calls = Rc::new(Cell::new(0));
        let streams: Vec<Counting<std::vec::IntoIter<i32>>> = (0..5)
            .map(|stream| Counting {
                inner: (0..200)
                    .map(|i| i * 5 + stream)
                    .collect::<Vec<_>>()
                    .into_iter(),
                calls: Rc::clone(&calls),
            })
            .collect();
        let k = streams.len();

        let mut merge = merge_k(streams);
        let mut seen = 0;
        for value in merge.by_ref() {
            seen += 1;
            assert_eq!(
                calls.get(),
                result_reads(seen, k),
                "after {seen} items each source has been read at most once ahead"
            );
            assert!(value >= 0);
        }
        assert_eq!(seen, 1000);
        assert_eq!(calls.get(), result_reads(1000, k));
    }

    /// Reads observed for `produced` items: `k` at construction, then exactly one per produced item.
    /// The identity is what makes the claim checkable at every step rather than only at the end.
    fn result_reads(produced: usize, k: usize) -> usize {
        produced + k
    }

    #[test]
    fn duplicates_across_streams_are_all_preserved() {
        let streams = vec![
            vec![1, 1].into_iter(),
            vec![1, 1].into_iter(),
            vec![1].into_iter(),
        ];
        let merged = merged_into_vec(streams);
        assert_eq!(merged, [1, 1, 1, 1, 1], "a merge is not a deduplicator");
    }

    #[test]
    fn a_single_stream_passes_through_unchanged() {
        let stream = vec![1, 2, 2, 3, 100];
        assert_eq!(merged_into_vec(vec![stream.clone().into_iter()]), stream);
    }

    #[test]
    fn agrees_with_a_full_sort_of_the_concatenation() {
        // Seeded LCG: the same six streams on every run, each sorted, so the oracle is `sort` itself.
        let mut state = 0x2026_1201u32;
        let mut streams: Vec<Vec<i32>> = vec![Vec::new(); 6];
        for _ in 0..400 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let stream = (state % 6) as usize;
            let value = (state >> 8) as i32 % 50;
            streams[stream].push(value);
        }
        for stream in &mut streams {
            stream.sort_unstable();
        }
        let oracle: Vec<i32> = {
            let mut all: Vec<i32> = streams.iter().flatten().copied().collect();
            all.sort_unstable();
            all
        };

        let merged = merged_into_vec(
            streams
                .iter()
                .map(|stream| stream.iter().copied())
                .collect(),
        );
        assert_eq!(merged, oracle);
    }

    #[test]
    fn size_hint_brackets_the_remaining_items() {
        let streams = vec![vec![1, 4].into_iter(), vec![2, 3].into_iter()];
        let mut merge = merge_k(streams);
        assert_eq!(
            merge.size_hint(),
            (2, Some(4)),
            "two heads buffered, two more behind them"
        );
        assert_eq!(merge.next(), Some(1));
        assert_eq!(
            merge.size_hint(),
            (2, Some(3)),
            "one more from stream 0, one buffered, one behind"
        );
        let remaining: Vec<i32> = merge.collect();
        assert_eq!(remaining, [2, 3, 4]);
    }
}
