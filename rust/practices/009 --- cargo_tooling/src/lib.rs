//! The cargo-facing skills: optional code behind a feature flag, and helpers
//! that make tests table-driven and non-panicking. Enable the feature with
//! `cargo test --features extras` to compile the gated items below.

/// Reference sum, written plainly so it is obviously correct.
pub fn sum_reference(values: &[i64]) -> i64 {
    let mut total = 0;
    for &v in values {
        total += v;
    }
    total
}

/// Sum via the iterator protocol; tests assert it agrees with the reference.
pub fn sum_iter(values: &[i64]) -> i64 {
    values.iter().copied().sum()
}

/// Only compiled when the `extras` feature is on — the point of the exercise.
#[cfg(feature = "extras")]
pub fn feature_banner() -> &'static str {
    "extras enabled"
}

/// Non-panicking approximate equality, so tests can report *all* mismatches
/// instead of stopping at the first assertion failure.
pub fn approx_eq(a: f64, b: f64, tolerance: f64) -> Result<(), String> {
    if (a - b).abs() <= tolerance {
        Ok(())
    } else {
        Err(format!("{a} != {b} within {tolerance}"))
    }
}

/// Average, or `None` for an empty slice.
pub fn mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    Some(values.iter().sum::<f64>() / values.len() as f64)
}
