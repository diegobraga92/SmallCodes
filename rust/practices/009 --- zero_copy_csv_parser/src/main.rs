//! Sum a line of comma-separated integers without allocating per field.
//!
//! `split` yields borrowed slices, so the pipeline stays zero-copy: the only
//! allocation in the whole path is whatever the caller does with the `i64`. This
//! is the small version of the question a gigabyte-sized CSV parser has to answer
//! -- "can you parse without collecting?".

use std::num::ParseIntError;

/// Everything that can go wrong summing one line.
///
/// Two variants, because the caller can act on the difference: `Parse` is bad
/// data (report the line and move on), `Overflow` is bad arithmetic (the line is
/// valid; the accumulator is too narrow -- retry with `i128` or reject the batch).
#[derive(Debug, PartialEq, Eq)]
pub enum CsvError {
    /// A field was not an integer.
    Parse(ParseIntError),
    /// The fields were valid but their sum does not fit in `i64`.
    Overflow,
}

impl std::fmt::Display for CsvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(error) => write!(f, "invalid integer field: {error}"),
            Self::Overflow => f.write_str("sum does not fit in i64"),
        }
    }
}

impl std::error::Error for CsvError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(error) => Some(error),
            Self::Overflow => None,
        }
    }
}

impl From<ParseIntError> for CsvError {
    fn from(error: ParseIntError) -> Self {
        Self::Parse(error)
    }
}

/// Sums one CSV line, skipping empty fields.
///
/// Empty fields are skipped rather than treated as zero or as an error, which
/// makes a trailing comma (`"1,2,"`) and a doubled one (`"1,,2"`) harmless --
/// that is what hand-edited config lines look like. A malformed *number* is still
/// an error: the two cases are not the same thing.
///
/// O(n) time, O(1) space, no allocation.
pub fn sum_csv_line(line: &str) -> Result<i64, CsvError> {
    line.split(',')
        .map(str::trim)
        .filter(|field| !field.is_empty())
        .try_fold(0i64, |acc, field| {
            // why: `checked_add`, not `+`. `"9223372036854775807,1"` is two valid
            // i64s whose sum is not one; `+` panics in a debug build and wraps in
            // release, so identical data would produce different answers per
            // build profile -- the worst kind of portability bug.
            let value: i64 = field.parse()?;
            acc.checked_add(value).ok_or(CsvError::Overflow)
        })
}

fn main() {
    for line in ["1, 2, 3", "10,20,30,40", "1,2,", "", "1, x, 3"] {
        println!("{line:>14?} -> {:?}", sum_csv_line(line));
    }
}

#[cfg(test)]
mod tests {
    use super::{CsvError, sum_csv_line};

    #[test]
    fn sums_plain_and_whitespaced_fields() {
        assert_eq!(sum_csv_line("1,2,3"), Ok(6));
        assert_eq!(sum_csv_line("10,20,30,40"), Ok(100));
        assert_eq!(sum_csv_line(" 1 , 2 , 3 "), Ok(6));
        assert_eq!(sum_csv_line("-1,-2,5"), Ok(2));
    }

    #[test]
    fn empty_fields_are_skipped_not_rejected() {
        assert_eq!(sum_csv_line("1,,3"), Ok(4));
        assert_eq!(sum_csv_line("1,2,"), Ok(3));
        assert_eq!(sum_csv_line(""), Ok(0));
        assert_eq!(sum_csv_line("   "), Ok(0));
    }

    #[test]
    fn a_malformed_field_is_a_parse_error() {
        assert!(matches!(sum_csv_line("1, x, 3"), Err(CsvError::Parse(_))));
        assert!(matches!(sum_csv_line("1.5"), Err(CsvError::Parse(_))));
    }

    #[test]
    fn overflow_is_reported_separately_from_bad_data() {
        let line = format!("{},1", i64::MAX);
        assert_eq!(sum_csv_line(&line), Err(CsvError::Overflow));
        // ... while the same shape below `i64::MAX` still succeeds.
        assert_eq!(sum_csv_line(&format!("{},1", i64::MAX - 1)), Ok(i64::MAX));
    }

    #[test]
    fn single_field_and_leading_zeros_parse() {
        assert_eq!(sum_csv_line("007"), Ok(7));
        assert_eq!(sum_csv_line("42"), Ok(42));
    }
}
