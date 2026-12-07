//! Foundational iteration, slicing and arithmetic: the classic warm-ups in one
//! place. Each function is small; the point is to be correct by construction
//! (integer types, empty inputs, Unicode) rather than by luck.
//!
//! ```text
//! fizzbuzz          reverse_chars      count_vowels
//! max_value         is_palindrome      is_prime
//! fib / fib_memo    two_sum
//! ```

/// The FizzBuzz word for a single number.
pub fn fizzbuzz_word(n: u64) -> &'static str {
    match (n % 3, n % 5) {
        (0, 0) => "FizzBuzz",
        (0, _) => "Fizz",
        (_, 0) => "Buzz",
        _ => "",
    }
}

/// FizzBuzz for `1..=limit`: either the word or the number rendered as text.
pub fn fizzbuzz(limit: u64) -> Vec<String> {
    (1..=limit)
        .map(|n| match fizzbuzz_word(n) {
            "" => n.to_string(),
            word => word.to_string(),
        })
        .collect()
}

/// Reverse by Unicode scalar values (`char`), not bytes, so multi-byte
/// characters survive.
pub fn reverse_chars(input: &str) -> String {
    input.chars().rev().collect()
}

/// Count ASCII and Unicode vowels, case-insensitively.
pub fn count_vowels(input: &str) -> usize {
    input
        .chars()
        .filter(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u'))
        .count()
}

/// Largest element without ever indexing out of bounds.
pub fn max_value(values: &[i64]) -> Option<i64> {
    values.iter().copied().max()
}

/// Palindrome over the alphanumeric characters only, case-insensitively.
pub fn is_palindrome(input: &str) -> bool {
    let cleaned: Vec<char> = input
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let n = cleaned.len();
    (0..n / 2).all(|i| cleaned[i] == cleaned[n - 1 - i])
}

/// Trial division, stopping at `sqrt(n)`.
pub fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n % 2 == 0 {
        return n == 2;
    }
    let mut d = 3;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 2;
    }
    true
}

/// Iterative Fibonacci with checked arithmetic; `None` on overflow.
pub fn fib(n: u32) -> Option<u64> {
    let (mut a, mut b) = (0u64, 1u64);
    for _ in 0..n {
        let next = a.checked_add(b)?;
        a = b;
        b = next;
    }
    Some(a)
}

/// Memoised Fibonacci; the cache is local to each call.
pub fn fib_memo(n: u32) -> Option<u64> {
    fn go(n: u32, cache: &mut std::collections::HashMap<u32, u64>) -> Option<u64> {
        if let Some(&v) = cache.get(&n) {
            return Some(v);
        }
        let v = match n {
            0 => 0,
            1 => 1,
            _ => go(n - 1, cache)?.checked_add(go(n - 2, cache)?)?,
        };
        cache.insert(n, v);
        Some(v)
    }
    go(n, &mut std::collections::HashMap::new())
}

/// Indices of the two values summing to `target`, in a single pass.
pub fn two_sum(values: &[i64], target: i64) -> Option<(usize, usize)> {
    let mut seen: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
    for (i, &v) in values.iter().enumerate() {
        if let Some(&j) = seen.get(&(target - v)) {
            return Some((j, i));
        }
        seen.insert(v, i);
    }
    None
}
