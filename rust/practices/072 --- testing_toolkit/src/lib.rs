//! Unit, integration, documentation and property-style tests.

/// A small statistics accumulator used by the tests.
#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub sum: i64,
    pub min: Option<i32>,
    pub max: Option<i32>,
}

/// A deterministic workload used by the benchmark-shape test.
pub fn checksum(values: &[u64]) -> u64 {
    values.iter().fold(0, |total, value| total.rotate_left(5) ^ value)
}

impl Stats {
    pub fn add(&mut self, value: i32) {
        self.count += 1;
        self.sum += i64::from(value);
        self.min = Some(self.min.map_or(value, |current| current.min(value)));
        self.max = Some(self.max.map_or(value, |current| current.max(value)));
    }

    /// Returns the arithmetic mean, or zero for an empty sample.
    ///
    /// ```
    /// assert_eq!(testing_toolkit::Stats::default().mean(), 0.0);
    /// ```
    pub fn mean(&self) -> f64 {
        if self.count == 0 { 0.0 } else { self.sum as f64 / self.count as f64 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_driven_cases() {
        let cases = [
            (vec![1, 2, 3], 1, 3, 6),
            (vec![-2, -5], -5, -2, -7),
            (vec![7], 7, 7, 7),
        ];
        for (values, min, max, sum) in cases {
            let mut stats = Stats::default();
            for value in values {
                stats.add(value);
            }
            assert_eq!(stats.min, Some(min));
            assert_eq!(stats.max, Some(max));
            assert_eq!(stats.sum, sum);
        }
    }

    #[test]
    fn property_min_never_exceeds_max() {
        for start in -50..50 {
            let mut stats = Stats::default();
            for delta in 0..5 {
                stats.add(start + delta);
            }
            assert!(stats.min.unwrap() <= stats.max.unwrap());
            assert_eq!(stats.count, 5);
        }
    }

    #[test]
    fn failure_messages_are_deterministic() {
        let message = format!("expected {} but got {}", 4, 5);
        assert_eq!(message, "expected 4 but got 5");
    }

    #[test]
    fn benchmark_loop_has_a_deterministic_shape() {
        use std::hint::black_box;
        let values = [1, 2, 3, 4, 5];
        let mut total: u64 = 0;
        for _ in 0..1_000 {
            total = total.wrapping_add(checksum(black_box(&values)));
        }
        assert_eq!(total, 1_000 * checksum(&values));
    }
}
