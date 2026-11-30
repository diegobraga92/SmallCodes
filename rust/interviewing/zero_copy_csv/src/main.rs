/// Parses a line of comma-separated integers without allocating a Vec<String>.
/// Uses `split` and `filter_map` for lazy evaluation.
pub fn sum_csv_line(line: &str) -> Result<i64, std::num::ParseIntError> {
    line.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .try_fold(0i64, |acc, s| s.parse::<i64>().map(|n| acc + n))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_and_sums() {
        assert_eq!(sum_csv_line("1, 2, 3").unwrap(), 6);
        assert_eq!(sum_csv_line("10,20,30,40").unwrap(), 100);
        assert!(sum_csv_line("1, x, 3").is_err());
    }
}
