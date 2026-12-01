//! Primality by trial division -- without floats, and without overflow.
//!
//! The original computed `(n as f32).sqrt()` and looped to it. `f32` has 24 bits
//! of mantissa, so it cannot round the square root of a large `i32` correctly:
//! at the top of the range the bound can come out one too small, and the loop
//! then declares a composite prime. The fix is to compare squares instead.

/// Returns true when `n` is prime.
///
/// Takes `u32`: negative numbers are not prime by definition, so making them
/// unrepresentable beats returning `false` for them.
///
/// Trial division by `6k ± 1`: once 2 and 3 are excluded, every prime is adjacent
/// to a multiple of six, so the loop tests 5, 7, 11, 13, ... and skips a third of
/// the candidates while staying O(sqrt n).
pub fn is_prime(n: u32) -> bool {
    if n < 2 {
        return false; // 0 and 1 are not prime
    }
    if n % 2 == 0 {
        return n == 2;
    }
    if n % 3 == 0 {
        return n == 3;
    }

    // why: compare `k * k <= n` in `u64` rather than looping to `sqrt(n)`. It is
    // exact for every `u32`, and the widening stops `k * k` from overflowing
    // (46341² does not fit in an `i32`, which is why the `i32` version panicked
    // in debug builds near the top of the range).
    let mut k: u32 = 5;
    while u64::from(k) * u64::from(k) <= u64::from(n) {
        if n % k == 0 || n % (k + 2) == 0 {
            return false;
        }
        k += 6;
    }
    true
}

fn main() {
    let sample = [0u32, 1, 2, 3, 4, 5, 25, 49, 97, 100, 2_147_483_647];
    for n in sample {
        println!("{n:>12} -> {}", is_prime(n));
    }
}

#[cfg(test)]
mod tests {
    use super::is_prime;

    #[test]
    fn small_numbers_match_the_definition() {
        let expected = [
            (0, false),
            (1, false),
            (2, true),
            (3, true),
            (4, false),
            (5, true),
            (6, false),
            (7, true),
            (9, false),
            (11, true),
            (15, false),
            (17, true),
            (21, false),
            (25, false),
            (29, true),
            (49, false),
            (97, true),
            (100, false),
        ];
        for (n, want) in expected {
            assert_eq!(is_prime(n), want, "n = {n}");
        }
    }

    #[test]
    fn multiples_of_six_plus_or_minus_one_are_tested() {
        // 5, 7, 11, 13 are primes; their products are the first composites that a
        // `6k ± 1` loop must still catch.
        for n in [25, 35, 49, 55, 77, 91, 121, 143, 169] {
            assert!(!is_prime(n), "{n} should be composite");
        }
        // ... and the primes those steps must not skip.
        for n in [5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47] {
            assert!(is_prime(n), "{n} should be prime");
        }
    }

    #[test]
    fn squares_are_not_prime() {
        for root in [5u32, 7, 97, 65521] {
            let square = u64::from(root) * u64::from(root);
            assert!(square <= u64::from(u32::MAX), "{root}² does not fit u32");
            assert!(!is_prime(square as u32), "{root}² = {square}");
        }
    }

    #[test]
    fn large_primes_are_found_near_the_top_of_the_range() {
        // 2³¹ − 1 is a Mersenne prime; this is the case where an `f32` sqrt bound
        // is most likely to be off by one.
        assert!(is_prime(2_147_483_647));
        assert!(!is_prime(2_147_483_646));
        assert!(is_prime(1_000_000_007));
        assert!(is_prime(4_294_967_291), "largest prime below 2³²");
        assert!(!is_prime(4_294_967_295));
    }
}
