//! Count ASCII vowels. The decision worth defending is *which* vowels, not how
//! to iterate.

/// Counts `a e i o u` in either ASCII case.
///
/// Deliberately ASCII-only: `é`, `ü` and `ø` are distinct letters, not decorated
/// versions of `e`, `u` and `o`, so folding them needs a normalisation step and a
/// locale. `y` is excluded because it is a consonant in most positions, and every
/// spec that includes it has to say so out loud.
pub fn count_vowels(s: &str) -> usize {
    // why: `to_ascii_lowercase` is deliberate -- it folds A->a and nothing else,
    // which is exactly the documented contract. `to_lowercase()` can expand one
    // character into several (`İ` -> `i` + combining dot) and would break a
    // per-character `matches!`.
    s.chars()
        .filter(|c| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u'))
        .count()
}

fn main() {
    for (input, expected) in [
        ("hello", 2),
        ("Rust Programming", 4),
        ("rhythm", 0),
        ("AEIOU", 5),
        ("café", 1),
    ] {
        println!(
            "{input:>18} -> {} (documented: {expected})",
            count_vowels(input)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::count_vowels;

    #[test]
    fn counts_lower_and_upper_case() {
        let cases = [
            ("aeiou", 5),
            ("AEIOU", 5),
            ("hello", 2),
            ("Rust Programming", 4),
            ("the quick brown fox", 5),
            ("a1e2i3o4u5", 5),
        ];
        for (input, expected) in cases {
            assert_eq!(count_vowels(input), expected, "input = {input:?}");
        }
    }

    #[test]
    fn counts_nothing_in_consonants_digits_or_empty_input() {
        for input in ["", "rhythm", "12345", "bcdfghjklmnpqrstvwxyz", "!!!"] {
            assert_eq!(count_vowels(input), 0, "input = {input:?}");
        }
    }

    #[test]
    fn accented_letters_are_not_ascii_vowels() {
        // `é` is a different letter, not a decorated `e`: this is the documented
        // limitation, asserted so it cannot change silently.
        assert_eq!(count_vowels("café"), 1);
        assert_eq!(count_vowels("über"), 1);
    }

    #[test]
    fn combining_marks_are_not_counted() {
        // "e" + U+0301 is two scalar values: only the `e` is a vowel.
        assert_eq!(count_vowels("e\u{301}"), 1);
    }
}
