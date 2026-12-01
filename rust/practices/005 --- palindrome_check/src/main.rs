//! Palindrome check over Unicode alphanumerics, ignoring ASCII case.
//!
//! The trap is the "ignore punctuation and case" clause: it turns a string
//! comparison into a filtered comparison, and the filter is where the cost and
//! the Unicode decisions live.

/// Returns true when `s` reads the same forwards and backwards after removing
/// everything that is not alphanumeric and lowercasing ASCII letters.
///
/// O(n) time and O(1) extra space: both cursors walk the same character source
/// from opposite ends and stop in the middle, so no filtered copy is built.
pub fn is_palindrome(s: &str) -> bool {
    // why: one closure, two iterators. Filtering `s` twice (once forwards, once
    // reversed) is what the original did -- it ran the predicate 2n times and
    // compared every pair twice instead of stopping at the middle.
    let filtered = || {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
    };

    let len = filtered().count();
    if len < 2 {
        // "", "a" and "!!!" are all palindromes: there is nothing to mismatch.
        return true;
    }

    let mut front = filtered();
    let mut back = filtered().rev();
    (0..len / 2).all(|_| front.next() == back.next())
}

fn main() {
    for input in [
        "racecar",
        "A man, a plan, a canal: Panama",
        "hello",
        "1a2b2a1",
        "",
    ] {
        println!("{input:>34?} -> {}", is_palindrome(input));
    }
}

#[cfg(test)]
mod tests {
    use super::is_palindrome;

    #[test]
    fn plain_palindromes_and_non_palindromes() {
        let cases = [
            ("racecar", true),
            ("level", true),
            ("hello", false),
            ("rust", false),
            ("12321", true),
            ("12345", false),
            ("1a2b2a1", true),
            ("1a2b3a1", false),
        ];
        for (input, expected) in cases {
            assert_eq!(is_palindrome(input), expected, "input = {input:?}");
        }
    }

    #[test]
    fn ascii_case_is_folded() {
        assert!(is_palindrome("RaceCar"));
        assert!(is_palindrome("LeVeL"));
    }

    #[test]
    fn punctuation_and_spaces_are_ignored() {
        assert!(is_palindrome("A man, a plan, a canal: Panama"));
        assert!(is_palindrome("No 'x' in Nixon"));
        assert!(is_palindrome("Was it a car or a cat I saw?"));
    }

    #[test]
    fn short_inputs_are_palindromes() {
        for input in ["", "a", "!!!", "a!!!"] {
            assert!(is_palindrome(input), "input = {input:?}");
        }
    }

    #[test]
    fn multi_byte_characters_are_compared_as_whole_characters() {
        assert!(is_palindrome("abába"));
        assert!(is_palindrome("🙂a🙂"));
    }

    #[test]
    fn case_folding_is_ascii_only_and_that_is_pinned() {
        // `É` is not folded to `é`, so a human-looking palindrome is rejected.
        // Fixing it means Unicode case folding (`to_lowercase`), which can turn
        // one character into several -- a different algorithm, not a tweak.
        assert!(!is_palindrome("Éé"));
    }
}
