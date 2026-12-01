//! The nth Fibonacci number: two implementations, one point about where the cost
//! actually is.
//!
//! The original returned `i32` from a memoised recursion, which overflows at
//! `fib(47)` (2 971 215 073 > `i32::MAX`). Returning `u64` moves the wall to
//! `fib(93)`, and documenting the wall is better than discovering it in production.

/// Iterative: O(n) time and O(1) space.
///
/// This is the answer to "return the nth number". The `u64` ceiling is `n == 93`
/// (`fib(93) = 12 200 160 415 121 876 738`); `n == 94` overflows, panicking in a
/// debug build and wrapping in a release build.
pub fn fib(n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    let (mut prev, mut curr) = (0u64, 1u64);
    // why: `1..n`, not `0..n`, and return `curr`. Running `0..n` would compute
    // one extra term -- `fib(n + 1)` -- purely to throw it away, and for `n == 93`
    // that sum is `fib(94)`, which exits `u64` and panics. The bound is exactly
    // the number of additions needed.
    for _ in 1..n {
        let next = prev + curr;
        prev = curr;
        curr = next;
    }
    curr
}

/// The same values from a memoised recursion: O(n) time, O(n) space, and `n`
/// stack frames.
///
/// Kept because it is the answer people reach for first, and because the memo is
/// what turns the textbook O(2ⁿ) recursion into O(n). Compare: without the memo
/// `fib(40)` is a second of work, with it, microseconds -- but `fib` above needs
/// no memory to be just as fast.
pub fn fib_memo(n: usize) -> u64 {
    fn go(n: usize, memo: &mut [Option<u64>]) -> u64 {
        if let Some(value) = memo[n] {
            return value;
        }
        let value = match n {
            0 => 0,
            1 => 1,
            _ => go(n - 1, memo) + go(n - 2, memo),
        };
        // why: storing the result *after* the recursive calls is what makes the
        // memo effective -- the second branch hits it instead of recomputing.
        memo[n] = Some(value);
        value
    }

    let mut memo = vec![None; n + 1];
    go(n, &mut memo)
}

fn main() {
    for n in [0u64, 1, 2, 10, 20, 50, 93] {
        println!("fib({n:>2}) = {}", fib(n));
    }
}

#[cfg(test)]
mod tests {
    use super::{fib, fib_memo};

    #[test]
    fn first_values_match_the_sequence() {
        let expected = [0u64, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55];
        for (n, want) in expected.iter().enumerate() {
            assert_eq!(fib(n as u64), *want, "fib({n})");
        }
    }

    #[test]
    fn known_larger_values() {
        assert_eq!(fib(50), 12_586_269_025);
        // The last value that fits in `u64`, and the reason the signature is not
        // `i32`: `fib(47)` is already out of `i32` range.
        assert_eq!(fib(93), 12_200_160_415_121_876_738);
    }

    #[test]
    fn both_implementations_agree() {
        for n in 0..=90usize {
            assert_eq!(fib(n as u64), fib_memo(n), "n = {n}");
        }
    }

    #[test]
    fn memoised_version_is_usable_at_scale() {
        // Unmemoised recursion would take longer than the heat death of the
        // universe here; the memo makes it linear.
        assert_eq!(fib_memo(90), fib(90));
    }
}
