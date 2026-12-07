//! Iterators are the spine of idiomatic Rust: a custom [`Iterator`], a couple of
//! adapters, a lazy `scan`, `windows`, and closures as first-class values
//! returned from functions.

/// Yields `from` down to `1` inclusive.
pub struct Countdown {
    next: u32,
}

impl Countdown {
    pub fn new(from: u32) -> Self {
        Countdown { next: from }
    }
}

impl Iterator for Countdown {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.next == 0 {
            return None;
        }
        let current = self.next;
        self.next -= 1;
        Some(current)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.next as usize;
        (n, Some(n))
    }
}

/// An infinite Fibonacci iterator; take what you need.
pub struct Fibonacci {
    a: u64,
    b: u64,
}

impl Default for Fibonacci {
    fn default() -> Self {
        Fibonacci { a: 0, b: 1 }
    }
}

impl Iterator for Fibonacci {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        let current = self.a;
        let next = self.a.checked_add(self.b)?;
        self.a = self.b;
        self.b = next;
        Some(current)
    }
}

/// A closure that adds `n` to its argument, returned as `impl Fn`.
pub fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    move |x| x + n
}

/// Keep the even values and triple them, using adapters (no manual loop).
pub fn evens_times_three(values: &[i32]) -> Vec<i32> {
    values
        .iter()
        .copied()
        .filter(|x| x % 2 == 0)
        .map(|x| x * 3)
        .collect()
}

/// Lazy running totals via `scan`.
pub fn running_total(values: &[i64]) -> Vec<i64> {
    values
        .iter()
        .scan(0i64, |acc, &x| {
            *acc += x;
            Some(*acc)
        })
        .collect()
}

/// Sum each adjacent pair (`windows`), so the result is one shorter.
pub fn pairwise_sums(values: &[i64]) -> Vec<i64> {
    values.windows(2).map(|w| w[0] + w[1]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_yields_expected() {
        let seen: Vec<u32> = Countdown::new(3).collect();
        assert_eq!(seen, [3, 2, 1]);
        assert_eq!(Countdown::new(0).count(), 0);
        assert_eq!(Countdown::new(5).size_hint(), (5, Some(5)));
    }

    #[test]
    fn fibonacci_is_lazy() {
        let first: Vec<u64> = Fibonacci::default().take(8).collect();
        assert_eq!(first, [0, 1, 1, 2, 3, 5, 8, 13]);
    }

    #[test]
    fn closures_are_values() {
        let add5 = make_adder(5);
        let add_neg = make_adder(-2);
        assert_eq!(add5(10), 15);
        assert_eq!(add_neg(10), 8);
    }

    #[test]
    fn adapters_filter_and_map() {
        assert_eq!(evens_times_three(&[1, 2, 3, 4]), [6, 12]);
    }

    #[test]
    fn scan_builds_running_totals() {
        assert_eq!(running_total(&[1, 2, 3, 4]), [1, 3, 6, 10]);
    }

    #[test]
    fn windows_sum_pairs() {
        assert_eq!(pairwise_sums(&[1, 2, 3, 4]), [3, 5, 7]);
        assert_eq!(pairwise_sums(&[7]), Vec::<i64>::new());
    }
}
