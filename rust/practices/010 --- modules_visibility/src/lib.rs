//! Module boundaries, `pub(crate)` helpers and re-exports.

mod internal {
    pub(crate) fn double(value: i32) -> i32 {
        value * 2
    }
}

pub mod math {
    pub fn square(value: i32) -> i32 {
        value * value
    }

    pub fn quadruple(value: i32) -> i32 {
        super::internal::double(super::internal::double(value))
    }
}

pub use math::square;

/// Squares every value and sums the results.
pub fn total_squares(values: &[i32]) -> i32 {
    values.iter().map(|&value| square(value)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_reexport_works() {
        assert_eq!(square(4), 16);
        assert_eq!(math::quadruple(3), 12);
        assert_eq!(total_squares(&[1, 2, 3]), 14);
    }
}
