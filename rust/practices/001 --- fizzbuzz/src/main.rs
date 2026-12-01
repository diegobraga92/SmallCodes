//! FizzBuzz, where the interesting decision is the *shape* of the answer.
//!
//! Three independent `if`s that append to a `String` get 15 right by accident
//! (`"Fizz" + "Buzz"`); a `match` on `(n % 3, n % 5)` gets it right by
//! construction, because there is exactly one arm per case and `"FizzBuzz"` is
//! written once. The warm-up is item 001 because that structural difference is
//! what the question is really about.

use std::fmt;

/// What to print for one number.
///
/// `Word` borrows a `&'static str` instead of building a `String`: two thirds of
/// the answers are one of three constants, and allocating for them is pure waste
/// in a loop that may run millions of times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FizzBuzz {
    /// Neither rule applies: print the number itself.
    Number(u32),
    /// `"Fizz"`, `"Buzz"` or `"FizzBuzz"`.
    Word(&'static str),
}

impl FizzBuzz {
    /// Classifies `n`.
    ///
    /// `0` is `FizzBuzz`, because it is divisible by both 3 and 5 -- worth
    /// knowing, since the classic `1..=100` loop hides that case entirely.
    pub fn of(n: u32) -> Self {
        // why: one arm per case. Accumulating "Fizz" then "Buzz" also works, but
        // it needs a sentinel to detect "no rule fired" and it only spells 15
        // correctly by coincidence.
        match (n % 3, n % 5) {
            (0, 0) => Self::Word("FizzBuzz"),
            (0, _) => Self::Word("Fizz"),
            (_, 0) => Self::Word("Buzz"),
            _ => Self::Number(n),
        }
    }
}

impl fmt::Display for FizzBuzz {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // why: `write!` formats the integer in place; `to_string()` would
            // allocate once per number for the one case that has no word.
            Self::Number(n) => write!(f, "{n}"),
            Self::Word(word) => f.write_str(word),
        }
    }
}

fn main() {
    for n in 1..=100 {
        println!("{}", FizzBuzz::of(n));
    }
}

#[cfg(test)]
mod tests {
    use super::FizzBuzz;
    use FizzBuzz::{Number, Word};

    #[test]
    fn classifies_each_rule_and_the_intersection() {
        assert_eq!(FizzBuzz::of(1), Number(1));
        assert_eq!(FizzBuzz::of(3), Word("Fizz"));
        assert_eq!(FizzBuzz::of(5), Word("Buzz"));
        assert_eq!(FizzBuzz::of(15), Word("FizzBuzz"));
        assert_eq!(FizzBuzz::of(30), Word("FizzBuzz"));
    }

    #[test]
    fn zero_is_divisible_by_both() {
        assert_eq!(FizzBuzz::of(0), Word("FizzBuzz"));
    }

    #[test]
    fn every_number_gets_exactly_one_label() {
        // Checked against the definitions, not against a hand-written list, so
        // the test cannot drift with the implementation.
        for n in 1..=10_000u32 {
            let expected = if n % 15 == 0 {
                Word("FizzBuzz")
            } else if n % 3 == 0 {
                Word("Fizz")
            } else if n % 5 == 0 {
                Word("Buzz")
            } else {
                Number(n)
            };
            assert_eq!(FizzBuzz::of(n), expected, "n = {n}");
        }
    }

    #[test]
    fn printing_the_classic_sequence() {
        let first_fifteen: Vec<String> = (1..=15).map(|n| FizzBuzz::of(n).to_string()).collect();
        assert_eq!(
            first_fifteen.join(" "),
            "1 2 Fizz 4 Buzz Fizz 7 8 Fizz Buzz 11 Fizz 13 14 FizzBuzz"
        );
    }
}
