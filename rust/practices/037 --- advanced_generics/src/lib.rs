//! Two "advanced" generic features that sharpen reusable code: a const-generic
//! function whose size is checked at compile time, and a trait with a generic
//! associated type (GAT) that borrows from `self`.

/// Dot product of two fixed-size arrays; the length is checked by the type
/// system, so mismatched vectors simply do not compile.
pub fn dot<const N: usize>(a: [f64; N], b: [f64; N]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// A collection that exposes a borrowed iterator through a generic associated
/// type, so the borrow lifetime is tied to `&self`.
pub trait Store {
    type Iter<'a>: Iterator<Item = &'a i32>
    where
        Self: 'a;

    fn iter(&self) -> Self::Iter<'_>;

    /// Provided method built on the GAT-returning `iter`.
    fn total(&self) -> i32 {
        self.iter().copied().sum()
    }
}

/// A tiny newtype over `Vec<i32>` used to show the `Store` impl.
pub struct Numbers(pub Vec<i32>);

impl Store for Numbers {
    type Iter<'a> = std::slice::Iter<'a, i32>;

    fn iter(&self) -> Self::Iter<'_> {
        self.0.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn const_generic_dot_product() {
        assert_eq!(dot([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]), 32.0);
        assert_eq!(dot([2.0], [3.0]), 6.0);
        assert_eq!(dot([0.0; 4], [1.0, 2.0, 3.0, 4.0]), 0.0);
    }

    #[test]
    fn gat_store_borrows_and_summarises() {
        let numbers = Numbers(vec![10, 20, 12]);
        assert_eq!(numbers.iter().copied().max(), Some(20));
        assert_eq!(numbers.total(), 42);
    }
}
