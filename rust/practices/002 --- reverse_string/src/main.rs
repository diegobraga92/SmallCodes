//! Reverse a string: correct for Unicode scalar values, honest about the rest.
//!
//! The two failure modes are reversing *bytes* (which shreds UTF-8) and believing
//! `chars()` is enough for what a user sees (it is not: combining marks and emoji
//! sequences are several code points each).

/// Reverses `s` by Unicode scalar value.
///
/// O(n) time and O(n) space. A `&str` cannot be reversed in place -- UTF-8 is
/// variable width, so the output has a different byte layout and needs a new
/// buffer. The signature returns `String` so that cost is visible at the call
/// site instead of hidden in an "in-place" trick.
///
/// This is **not** grapheme-cluster reversal: `"e\u{301}"` (e + combining acute)
/// comes back with the accent in front of the letter. See the README.
pub fn reverse(s: &str) -> String {
    // why: `chars()` (scalar values) rather than `bytes()`, which would emit
    // invalid UTF-8 for any non-ASCII input.
    s.chars().rev().collect()
}

fn main() {
    let input = "Olá, mundo 👋";
    println!("{input} -> {}", reverse(input));
}

#[cfg(test)]
mod tests {
    use super::reverse;

    #[test]
    fn reverses_ascii() {
        assert_eq!(reverse("abc"), "cba");
        assert_eq!(reverse("a"), "a");
        assert_eq!(reverse(""), "");
    }

    #[test]
    fn reverses_multibyte_characters_without_breaking_them() {
        assert_eq!(reverse("áé"), "éá");
        assert_eq!(reverse("ção"), "oãç");
    }

    #[test]
    fn reversing_twice_is_the_identity() {
        // A property, not a case: any scalar-value reversal is an involution.
        for s in ["", "a", "ab", "Olá", "🙂🙃", "aé中"] {
            assert_eq!(reverse(&reverse(s)), s, "input = {s:?}");
        }
    }

    #[test]
    fn output_is_always_valid_utf8() {
        for s in ["héllo", "👋🏽", "a\u{0}b"] {
            let out = reverse(s);
            assert!(out.is_char_boundary(out.len()));
            assert_eq!(out.chars().count(), s.chars().count());
        }
    }

    #[test]
    fn combining_marks_reverse_the_wrong_way_and_that_is_pinned() {
        // Two scalar values, one grapheme: reversing moves the accent in front of
        // the letter. This test exists so the limitation is explicit rather than
        // discovered in a UI review.
        let combining_e = "e\u{301}";
        assert_eq!(combining_e.chars().count(), 2);
        assert_eq!(reverse(combining_e), "\u{301}e");
    }
}
