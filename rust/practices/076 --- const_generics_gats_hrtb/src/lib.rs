//! Const generics, generic associated types and higher-ranked bounds.

use std::ops::Add;

#[derive(Debug, PartialEq)]
pub struct Array<T, const N: usize> {
    data: [T; N],
}

impl<T, const N: usize> Array<T, N> {
    pub const fn new(data: [T; N]) -> Self {
        Self { data }
    }

    pub fn as_slice(&self) -> &[T] {
        &self.data
    }
}

impl<T, const N: usize> Array<T, N>
where
    T: Copy + Add<Output = T> + Default,
{
    pub fn sum(&self) -> T {
        self.data.iter().copied().fold(T::default(), |total, value| total + value)
    }
}

pub trait Lender {
    type Item<'a>
    where
        Self: 'a;

    fn lend(&self) -> Self::Item<'_>;
}

impl Lender for String {
    type Item<'a> = &'a str;

    fn lend(&self) -> Self::Item<'_> {
        self.as_str()
    }
}

pub fn apply_all<F>(words: &[&str], f: F) -> Vec<usize>
where
    F: for<'a> Fn(&'a str) -> usize,
{
    words.iter().map(|word| f(word)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn const_generic_array() {
        let array = Array::new([1, 2, 3, 4]);
        assert_eq!(array.as_slice().len(), 4);
        assert_eq!(array.sum(), 10);
    }

    #[test]
    fn gat_lends_a_borrow() {
        let owner = String::from("text");
        let borrowed: &str = owner.lend();
        assert_eq!(borrowed, "text");
    }

    #[test]
    fn hrtb_accepts_any_borrow() {
        assert_eq!(apply_all(&["a", "bb", "ccc"], str::len), vec![1, 2, 3]);
    }
}
