//! A diagnosis lab: the lints that change code without changing behaviour, and the
//! `unsafe` bugs only Miri can see.
//!
//! This item is deliberately different from its neighbours: the artefact is *how you find
//! out something is wrong*, not an algorithm. Two halves, both runnable:
//!
//! * [`lints`] -- five clippy findings, each with the diagnostic quoted on the
//!   corrected function. The wrong version is gone; the tests pin that the correction is
//!   behaviour-preserving (which is the part reviewers usually do not check).
//! * [`miri`] -- one `unsafe` block that Miri **accepts** (with a real `// SAFETY:`
//!   argument) and four that it rejects. The broken ones are `#[ignore]`d tests, so plain
//!   `cargo test` stays green while `cargo +nightly miri test -- --ignored` reproduces
//!   each bug with its exact diagnostic.
//!
//! Why the split? Clippy is a static, whole-crate opinion; Miri is a dynamic interpreter
//! for the abstract machine. They find disjoint classes of bug, and this item exists so
//! that neither is mistaken for the other.

/// Clippy findings, corrected. Each function documents the lint it used to trigger.
pub mod lints {
    use std::num::ParseIntError;

    /// Sums the even values.
    ///
    /// Used to be `for i in 0..values.len() { if values[i] % 2 == 0 { ... } }`:
    ///
    /// ```text
    /// warning: the loop variable `i` is only used to index `values`
    ///   = note: `#[warn(clippy::needless_range_loop)]`
    /// ```
    pub fn sum_even(values: &[i64]) -> i64 {
        // why: the index form hides the fact that only the *element* is used. Iterating
        // elements removes the bounds check and makes the intent sound like the code.
        values.iter().filter(|v| *v % 2 == 0).sum()
    }

    /// Returns the first whitespace-delimited word.
    ///
    /// Used to take `s: &String`:
    ///
    /// ```text
    /// warning: writing `&String` instead of `&str` involves a new object where a slice
    ///          will do, and the reference is used as `&str` anyway
    ///   = note: `#[warn(clippy::ptr_arg)]`
    /// ```
    pub fn first_word(s: &str) -> &str {
        s.split_whitespace().next().unwrap_or("")
    }

    /// Parses a comma-separated list, reporting the first failure.
    ///
    /// Used to be a `for` loop with `match` and `push`:
    ///
    /// ```text
    /// warning: this looks like you are trying to use `?` to accumulate a `Vec`
    ///   = note: `#[warn(clippy::manual_try_fold)]`
    /// ```
    pub fn parse_numbers(input: &str) -> Result<Vec<i64>, ParseIntError> {
        // why: `collect` into `Result<Vec<_>, _>` is the accumulating form of `?`: it
        // stops at the first error with exactly the same semantics as the manual loop,
        // and it cannot forget the early `return`.
        input
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::parse)
            .collect()
    }

    /// Drains every element, leaving the vector empty.
    ///
    /// Used to be `std::mem::replace(v, Vec::new())`:
    ///
    /// ```text
    /// warning: replacing with the default value
    ///   = note: `#[warn(clippy::mem_replace_with_default)]`
    /// ```
    pub fn drain_all(v: &mut Vec<String>) -> Vec<String> {
        // why: `take` *is* `replace` with the default, spelled once. It also states the
        // post-condition ("left empty") that the hand-rolled version leaves implicit.
        std::mem::take(v)
    }

    /// Builds `count` copies of `value`, pre-allocating the exact capacity.
    ///
    /// Used to be `Vec::new()` plus a `push` loop, which reallocates `log2(count)` times:
    ///
    /// ```text
    /// warning: slow zero-filling initialisation; consider `vec![0; len]`
    ///   = note: `#[warn(clippy::slow_vector_initialization)]`
    /// ```
    pub fn vec_of(value: u8, count: usize) -> Vec<u8> {
        // why: capacity is reserved once, so the returned buffer's `capacity()` is a
        // property the test can assert -- with `Vec::new()` it would depend on the
        // growth schedule rather than on the requested size.
        if count == 0 {
            return Vec::new();
        }
        vec![value; count]
    }
}

/// Miri: the `unsafe` it accepts, and four bugs it catches.
pub mod miri {
    /// Splits one mutable slice into two disjoint mutable halves.
    ///
    /// The standard library does this internally; doing it here is the smallest example
    /// where `unsafe` is *justified* -- the borrow checker cannot express "these two
    /// sub-slices are disjoint", but the caller's guarantee makes it true.
    ///
    /// # Safety
    /// No requirement beyond the assertion: panics if `mid > slice.len()`.
    pub fn split_at_mut_pair<T>(slice: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
        assert!(mid <= slice.len(), "mid {mid} > len {}", slice.len());
        let length = slice.len();
        let base = slice.as_mut_ptr();

        // SAFETY: `base` comes from a live `&mut [T]` of `length` elements, and
        // `mid <= length` was just asserted, so both ranges are in bounds. They are
        // disjoint (`0..mid` and `mid..length`), so the two `&mut` never alias. The
        // original `slice` borrow is not used again, so no third reference exists.
        unsafe {
            (
                std::slice::from_raw_parts_mut(base, mid),
                std::slice::from_raw_parts_mut(base.add(mid), length - mid),
            )
        }
    }
}

fn main() {
    let mut data = [1, 2, 3, 4, 5];
    let (left, right) = miri::split_at_mut_pair(&mut data, 2);
    left[0] = 10;
    println!("left={left:?} right={right:?}");

    println!("{:?}", lints::parse_numbers(" 1, 2,3 , "));
    println!("{:?}", lints::first_word("  hello world"));
    println!("{:?}", lints::sum_even(&[1, 2, 3, 4]));
    println!("capacity {}", lints::vec_of(0, 8).capacity());
}

#[cfg(test)]
mod tests {
    use super::{lints, miri};

    #[test]
    fn sum_even_keeps_evens_and_skips_odds() {
        assert_eq!(lints::sum_even(&[1, 2, 3, 4]), 6);
        // The index form was easy to get wrong for negatives: `%` keeps the sign, so
        // `-4` is even and `-3` is not.
        assert_eq!(lints::sum_even(&[-4, -3, 7]), -4);
        assert_eq!(lints::sum_even(&[]), 0);
    }

    #[test]
    fn first_word_returns_the_first_token_or_empty() {
        assert_eq!(lints::first_word("  hello world"), "hello");
        assert_eq!(lints::first_word("solo"), "solo");
        // `&str` accepts both, which is exactly why it replaces `&String`.
        assert_eq!(lints::first_word(&String::from("owned text")), "owned");
        assert_eq!(lints::first_word("   "), "");
    }

    #[test]
    fn parse_numbers_stops_at_the_first_bad_field() {
        assert_eq!(lints::parse_numbers("1, 2,3").unwrap(), vec![1, 2, 3]);
        // Empty fields are skipped rather than treated as errors -- the behaviour the
        // manual loop had, now pinned instead of assumed.
        assert_eq!(lints::parse_numbers("4,,5,").unwrap(), vec![4, 5]);
        assert!(lints::parse_numbers("6,x,8").is_err());
        assert_eq!(lints::parse_numbers("").unwrap(), Vec::<i64>::new());
    }

    #[test]
    fn drain_all_moves_every_element_out() {
        let mut owned = vec![String::from("a"), String::from("b")];
        let drained = lints::drain_all(&mut owned);
        assert_eq!(drained, vec!["a".to_owned(), "b".to_owned()]);
        // The post-condition `mem::take` states for free: the source is empty.
        assert!(owned.is_empty());
        assert_eq!(owned.capacity(), 0);
    }

    #[test]
    fn vec_of_has_the_requested_length_and_capacity() {
        let buffer = lints::vec_of(7, 32);
        assert_eq!(buffer.len(), 32);
        assert!(buffer.capacity() >= 32, "capacity {} < 32", buffer.capacity());
        assert!(buffer.iter().all(|v| *v == 7));
        assert_eq!(lints::vec_of(1, 0).capacity(), 0);
    }

    #[test]
    fn split_at_mut_pair_covers_the_whole_slice() {
        let mut data = [1, 2, 3, 4, 5];
        let (left, right) = miri::split_at_mut_pair(&mut data, 2);
        assert_eq!(left, &mut [1, 2]);
        assert_eq!(right, &mut [3, 4, 5]);
    }

    #[test]
    fn split_at_mut_pair_halves_do_not_alias() {
        // The reason the `unsafe` is sound: writing one half cannot be observed through
        // the other. Under Miri this is the test that proves the aliasing claim.
        let mut data = [0u8; 4];
        let (left, right) = miri::split_at_mut_pair(&mut data, 1);
        left[0] = 9;
        right[0] = 1;
        assert_eq!(*left, [9]);
        assert_eq!(*right, [1, 0, 0]);
    }

    #[test]
    fn split_at_mut_pair_accepts_the_edges() {
        let mut data = [1, 2];
        {
            let (left, right) = miri::split_at_mut_pair(&mut data, 0);
            assert!(left.is_empty());
            assert_eq!(right.len(), 2);
        }
        let (left, right) = miri::split_at_mut_pair(&mut data, 2);
        assert_eq!(left.len(), 2);
        assert!(right.is_empty());
    }

    #[test]
    #[should_panic(expected = "mid 6 > len 5")]
    fn split_at_mut_pair_past_the_end_panics() {
        // The assertion is what makes the `unsafe` block sound; without it this would be
        // an out-of-bounds `from_raw_parts_mut`, which Miri reports as UB.
        let mut data = [0u8; 5];
        let _ = miri::split_at_mut_pair(&mut data, 6);
    }

    /// Each test here is a *reproduction*, not a regression test: it stays `#[ignore]`d so
    /// that UB only ever executes during an explicit `--ignored` run under Miri.
    mod ub {
        use std::hint::black_box;

        #[test]
        #[ignore = "UB: reproduce with `cargo +nightly miri test -- --ignored`"]
        fn reads_past_the_end_of_an_allocation() {
            let buffer = vec![1u8, 2];
            let base = buffer.as_ptr();

            // SAFETY: deliberately violated. The length claims one element past the end
            // of the allocation -- the bug under study. Miri: "out-of-bounds".
            let aliased = unsafe { std::slice::from_raw_parts(base, buffer.len() + 1) };
            black_box(aliased);
        }

        #[test]
        #[ignore = "UB: reproduce with `cargo +nightly miri test -- --ignored`"]
        fn reads_after_free() {
            let raw = Box::into_raw(Box::new(7u32));

            // SAFETY: deliberately violated -- this reclaims and frees the allocation, so
            // the next block reads through a dangling pointer. Miri: "use after free".
            unsafe { drop(Box::from_raw(raw)) };
            // SAFETY: deliberately violated, as above.
            let value = unsafe { std::ptr::read(raw) };
            black_box(value);
        }

        #[test]
        #[ignore = "UB: reproduce with `cargo +nightly miri test -- --ignored`"]
        fn reads_uninitialised_memory() {
            let layout = std::alloc::Layout::new::<u8>();
            // SAFETY: `alloc` itself is fine; the memory is simply uninitialised.
            let raw = unsafe { std::alloc::alloc(layout) };
            assert!(!raw.is_null());

            // SAFETY: deliberately violated -- `ptr::read` of uninitialised memory.
            // Miri: "reading uninitialised memory".
            let value = unsafe { std::ptr::read(raw) };

            // SAFETY: `raw` came from `alloc` with this layout and is not used again.
            unsafe { std::alloc::dealloc(raw, layout) };
            black_box(value);
        }

        #[test]
        #[ignore = "UB: reproduce with `cargo +nightly miri test -- --ignored`"]
        fn transmutes_an_invalid_bool() {
            // SAFETY: deliberately violated -- `2` is not a valid `bool`, so this
            // constructs an invalid value. Miri: "encountered 0x02, but expected a
            // boolean". The compiler cannot see it: `u8` and `bool` are both one byte.
            let flag: bool = unsafe { std::mem::transmute::<u8, bool>(2) };
            black_box(flag);
        }
    }
}
