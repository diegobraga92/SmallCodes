//! Three "advanced" language features that sharpen reusable code: a declarative
//! macro, a const-generic function whose size is known at compile time, and a
//! trait with a generic associated type (GAT) that borrows from `self`.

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
