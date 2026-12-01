//! Scalar types, pattern matching, loops and small functions.

/// Parses `"left,right"` as a pair of `i32` values.
pub fn parse_pair(input: &str) -> Option<(i32, i32)> {
    let (left, right) = input.split_once(',')?;
    Some((left.trim().parse().ok()?, right.trim().parse().ok()?))
}

/// Classifies a signed integer without allocating.
pub fn classify(value: i64) -> &'static str {
    if value < 0 {
        "negative"
    } else if value == 0 {
        "zero"
    } else if value < 10 {
        "small"
    } else {
        "large"
    }
}

/// FizzBuzz for one number.
pub fn fizzbuzz(value: u32) -> String {
    match (value % 3, value % 5) {
        (0, 0) => "FizzBuzz".to_owned(),
        (0, _) => "Fizz".to_owned(),
        (_, 0) => "Buzz".to_owned(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_trimmed_pair() {
        assert_eq!(parse_pair(" 4, -7 "), Some((4, -7)));
        assert_eq!(parse_pair("4"), None);
        assert_eq!(parse_pair("x,2"), None);
    }

    #[test]
    fn classifies_boundaries() {
        assert_eq!(classify(-1), "negative");
        assert_eq!(classify(0), "zero");
        assert_eq!(classify(9), "small");
        assert_eq!(classify(10), "large");
    }

    #[test]
    fn fizzbuzz_uses_both_divisors() {
        assert_eq!(fizzbuzz(15), "FizzBuzz");
        assert_eq!(fizzbuzz(9), "Fizz");
        assert_eq!(fizzbuzz(10), "Buzz");
        assert_eq!(fizzbuzz(7), "7");
    }
}
