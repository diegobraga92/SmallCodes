//! Traits, generics, associated types and blanket implementations.

use std::borrow::Cow;
use std::fmt::Display;
use std::ops::{Add, Deref, Index};
use std::str::FromStr;

pub trait Summary {
    fn summarize(&self) -> String;
}

impl Summary for &str {
    fn summarize(&self) -> String {
        format!("{}...", self.chars().take(12).collect::<String>())
    }
}

pub trait Container {
    type Item;
    fn first(&self) -> Option<&Self::Item>;
}

impl<T> Container for Vec<T> {
    type Item = T;

    fn first(&self) -> Option<&T> {
        self.as_slice().first()
    }
}

pub fn largest<T: PartialOrd + Copy>(items: &[T]) -> Option<T> {
    items.iter().copied().reduce(|best, item| if item > best { item } else { best })
}

pub fn format_all<T: Summary>(items: &[T]) -> String {
    items.iter()
        .map(Summary::summarize)
        .collect::<Vec<_>>()
        .join(" | ")
}

pub fn first_display<T: Container + ?Sized>(container: &T) -> Option<&T::Item>
where
    T::Item: Display,
{
    container.first()
}

/// A domain string that normalises through `FromStr` and lends its contents.
#[derive(Debug, PartialEq, Eq)]
pub struct Name(String);

impl FromStr for Name {
    type Err = &'static str;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            Err("name must not be empty")
        } else {
            Ok(Self(trimmed.to_lowercase()))
        }
    }
}

impl AsRef<str> for Name {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Deref for Name {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl Index<usize> for Name {
    type Output = u8;

    fn index(&self, index: usize) -> &u8 {
        &self.0.as_bytes()[index]
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Meters(pub i32);

impl Add for Meters {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

/// Returns a borrowed slice when the input is already lower-case.
pub fn normalize(input: &str) -> Cow<'_, str> {
    let lowered = input.to_lowercase();
    if lowered == input {
        Cow::Borrowed(input)
    } else {
        Cow::Owned(lowered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generic_largest() {
        assert_eq!(largest(&[3, 9, 2]), Some(9));
        assert_eq!(largest::<i32>(&[]), None);
    }

    #[test]
    fn associated_type_and_summary() {
        let values = vec![1, 2, 3];
        assert_eq!(values.first(), Some(&1));
        assert_eq!(format_all(&["a long enough sentence"]), "a long enoug...");
    }

    #[test]
    fn conversion_and_operator_traits_compose() {
        let name: Name = " Alice ".parse().unwrap();
        assert_eq!(name.as_ref(), "alice");
        assert_eq!(name[0], b'a');
        assert!(name.starts_with('a'));
        assert_eq!(Meters(2) + Meters(3), Meters(5));
        assert!(matches!(normalize("already"), Cow::Borrowed(_)));
        assert!(matches!(normalize("Mixed"), Cow::Owned(_)));
    }
}
