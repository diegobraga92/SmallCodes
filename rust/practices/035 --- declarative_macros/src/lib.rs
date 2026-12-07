//! Declarative macros (`macro_rules!`) that remove boilerplate: a range
//! assertion with a helpful message, and a variadic `sum!` that folds its
//! arguments with `+`.

/// Assert that a value lies within an inclusive range, with a helpful message.
#[macro_export]
macro_rules! assert_between {
    ($value:expr, $low:expr, $high:expr) => {{
        let value = $value;
        let low = $low;
        let high = $high;
        assert!(
            value >= low && value <= high,
            "{value} is not within [{low}, {high}]"
        );
    }};
}

/// Sum any number of expressions. `sum!()` is `0`; `sum!(a, b, c)` is `a + b + c`.</br>
/// Folding from the first argument (not from `0`) keeps the element type intact,
/// so floats and integers both work.
#[macro_export]
macro_rules! sum {
    () => { 0 };
    ($first:expr $(, $rest:expr)* $(,)?) => {{ $first $(+ $rest)* }};
}

#[cfg(test)]
mod tests {
    #[test]
    fn range_macro_accepts_in_range_values() {
        assert_between!(5, 1, 10);
        assert_between!(-3, -10, 0);
        assert_between!(0, 0, 0);
    }

    #[test]
    #[should_panic(expected = "is not within")]
    fn range_macro_rejects_out_of_range() {
        assert_between!(11, 1, 10);
    }

    #[test]
    fn sum_macro_folds_arguments() {
        assert_eq!(sum!(), 0);
        assert_eq!(sum!(1, 2, 3, 4), 10);
        assert_eq!(sum!(2.5, 2.5), 5.0);
        assert_eq!(sum!(7), 7);
    }
}
