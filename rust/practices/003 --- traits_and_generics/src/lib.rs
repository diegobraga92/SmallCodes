//! Traits, generics and the trait implementations that make a value type feel
//! native. The centrepiece is a [`Matrix`] implementing `FromStr`, `Display`,
//! `Add`, scalar `Mul`, `Index`, `Deref` and `AsRef`; around it live an enum
//! with methods, a trait dispatched through `dyn`, a generic helper, a module
//! that guards an invariant, and a function that returns `Cow`.

use std::borrow::Cow;
use std::fmt;
use std::ops::{Add, Deref, Index, Mul};
use std::str::FromStr;

/// A temperature stored in one of two units, normalised on demand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Temp {
    Celsius(f64),
    Fahrenheit(f64),
}

impl Temp {
    /// Convert to Celsius regardless of how it was constructed.
    pub fn to_celsius(self) -> f64 {
        match self {
            Temp::Celsius(c) => c,
            Temp::Fahrenheit(f) => (f - 32.0) * 5.0 / 9.0,
        }
    }

    /// A human-readable label with the value rounded to one decimal.
    pub fn label(self) -> String {
        let (v, unit) = match self {
            Temp::Celsius(c) => (c, 'C'),
            Temp::Fahrenheit(f) => (f, 'F'),
        };
        format!("{v:.1}°{unit}")
    }
}

/// A trait implemented by several shapes; generic helpers accept it as a bound.
pub trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &'static str;
}

#[derive(Debug)]
pub struct Circle {
    pub radius: f64,
}

#[derive(Debug)]
pub struct Rectangle {
    pub width: f64,
    pub height: f64,
}

impl Shape for Circle {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.radius * self.radius
    }
    fn name(&self) -> &'static str {
        "circle"
    }
}

impl Shape for Rectangle {
    fn area(&self) -> f64 {
        self.width * self.height
    }
    fn name(&self) -> &'static str {
        "rectangle"
    }
}

/// Generic function over any `Copy + PartialOrd` slice.
pub fn largest<T: Copy + PartialOrd>(items: &[T]) -> Option<T> {
    let mut best = *items.first()?;
    for &v in &items[1..] {
        if v > best {
            best = v;
        }
    }
    Some(best)
}

/// Sum of the areas of a set of heterogeneous shapes held as trait objects.
pub fn total_area(shapes: &[Box<dyn Shape>]) -> f64 {
    shapes.iter().map(|s| s.area()).sum()
}

/// A module that enforces a range invariant: the field is private and the only
/// constructor validates, so the invariant cannot be broken from outside.
pub mod bounded {
    /// A value guaranteed to be within `0..=100`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Percentage(u8);

    impl Percentage {
        /// Clamp `value` into range; note this cannot fail, by construction.
        pub fn new(value: i32) -> Self {
            Percentage(value.clamp(0, 100) as u8)
        }
        pub fn get(self) -> u8 {
            self.0
        }
    }
}

/// Borrow the input untouched when it is already normalised, otherwise own a
/// trimmed copy. `Cow` lets callers avoid an allocation in the common case.
pub fn normalize_label(input: &str) -> Cow<'_, str> {
    let trimmed = input.trim();
    if trimmed.len() == input.len() {
        Cow::Borrowed(input)
    } else {
        Cow::Owned(trimmed.to_string())
    }
}

/// Error returned when parsing a [`Matrix`] fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ParseError {}

/// A dense row-major integer matrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matrix {
    rows: usize,
    cols: usize,
    data: Vec<i64>,
}

impl Matrix {
    /// Build a matrix, checking that `data` has exactly `rows * cols` entries.
    pub fn new(rows: usize, cols: usize, data: Vec<i64>) -> Self {
        assert_eq!(rows * cols, data.len(), "data length must equal rows * cols");
        Matrix { rows, cols, data }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Bounds-checked element access, returning `None` off the grid.
    pub fn get(&self, row: usize, col: usize) -> Option<i64> {
        if row < self.rows && col < self.cols {
            Some(self.data[row * self.cols + col])
        } else {
            None
        }
    }

    /// The transpose, obtained by reindexing into a fresh buffer.
    pub fn transpose(&self) -> Matrix {
        let mut data = vec![0; self.rows * self.cols];
        for r in 0..self.rows {
            for c in 0..self.cols {
                data[c * self.rows + r] = self.data[r * self.cols + c];
            }
        }
        Matrix {
            rows: self.cols,
            cols: self.rows,
            data,
        }
    }
}

impl Index<(usize, usize)> for Matrix {
    type Output = i64;

    fn index(&self, (row, col): (usize, usize)) -> &i64 {
        &self.data[row * self.cols + col]
    }
}

impl Deref for Matrix {
    type Target = [i64];

    fn deref(&self) -> &[i64] {
        &self.data
    }
}

impl AsRef<[i64]> for Matrix {
    fn as_ref(&self) -> &[i64] {
        &self.data
    }
}

impl Add for Matrix {
    type Output = Matrix;

    fn add(self, other: Matrix) -> Matrix {
        assert!(
            self.rows == other.rows && self.cols == other.cols,
            "matrix dimensions must match"
        );
        let data = self.data.iter().zip(&other.data).map(|(a, b)| a + b).collect();
        Matrix {
            rows: self.rows,
            cols: self.cols,
            data,
        }
    }
}

impl Mul<i64> for Matrix {
    type Output = Matrix;

    fn mul(self, factor: i64) -> Matrix {
        Matrix {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(|v| v * factor).collect(),
        }
    }
}

impl FromStr for Matrix {
    type Err = ParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let rows: Vec<&str> = text
            .split(';')
            .map(str::trim)
            .filter(|row| !row.is_empty())
            .collect();
        if rows.is_empty() {
            return Err(ParseError("empty matrix".to_string()));
        }
        let mut data = Vec::new();
        let mut cols: Option<usize> = None;
        for row in &rows {
            let values: Vec<i64> = row
                .split_whitespace()
                .map(|word| {
                    word.parse::<i64>()
                        .map_err(|_| ParseError(format!("bad number {word:?}")))
                })
                .collect::<Result<_, _>>()?;
            match cols {
                None => cols = Some(values.len()),
                Some(c) if c != values.len() => {
                    return Err(ParseError("rows have different lengths".to_string()));
                }
                _ => {}
            }
            data.extend(values);
        }
        let cols = cols.unwrap_or(0);
        if cols == 0 {
            return Err(ParseError("a row is empty".to_string()));
        }
        Ok(Matrix {
            rows: rows.len(),
            cols,
            data,
        })
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for r in 0..self.rows {
            if r > 0 {
                write!(f, "; ")?;
            }
            for c in 0..self.cols {
                if c > 0 {
                    write!(f, " ")?;
                }
                write!(f, "{}", self.data[r * self.cols + c])?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperature_normalises_units() {
        assert!((Temp::Fahrenheit(212.0).to_celsius() - 100.0).abs() < 1e-9);
        assert_eq!(Temp::Celsius(37.0).to_celsius(), 37.0);
        assert_eq!(Temp::Celsius(37.0).label(), "37.0°C");
    }

    #[test]
    fn traits_dispatch_through_objects() {
        let shapes: Vec<Box<dyn Shape>> = vec![
            Box::new(Circle { radius: 2.0 }),
            Box::new(Rectangle {
                width: 3.0,
                height: 4.0,
            }),
        ];
        assert_eq!(shapes[1].name(), "rectangle");
        let expected = std::f64::consts::PI * 4.0 + 12.0;
        assert!((total_area(&shapes) - expected).abs() < 1e-9);
    }

    #[test]
    fn generic_largest_works_for_many_types() {
        assert_eq!(largest(&[3, 9, 2]), Some(9));
        assert_eq!(largest(&['a', 'z', 'm']), Some('z'));
        assert_eq!(largest::<i32>(&[]), None);
    }

    #[test]
    fn module_enforces_invariant() {
        assert_eq!(bounded::Percentage::new(140).get(), 100);
        assert_eq!(bounded::Percentage::new(-5).get(), 0);
        assert_eq!(bounded::Percentage::new(42).get(), 42);
    }

    #[test]
    fn cow_borrows_when_already_clean() {
        assert!(matches!(normalize_label("label"), Cow::Borrowed("label")));
        let owned = normalize_label("  spaced  ");
        assert_eq!(owned, "spaced");
        assert!(matches!(owned, Cow::Owned(_)));
    }

    #[test]
    fn matrix_parses_and_displays() {
        let m: Matrix = "1 2; 3 4".parse().unwrap();
        assert_eq!((m.rows(), m.cols()), (2, 2));
        assert_eq!(m.to_string(), "1 2; 3 4");
        assert_eq!(m.to_string().parse::<Matrix>().unwrap(), m);
    }

    #[test]
    fn matrix_index_deref_and_as_ref() {
        let m: Matrix = "1 2; 3 4".parse().unwrap();
        assert_eq!(m[(1, 0)], 3);
        assert_eq!(m.len(), 4);
        let flat: &[i64] = m.as_ref();
        assert_eq!(flat, [1, 2, 3, 4]);
        assert_eq!(m.get(2, 0), None);
    }

    #[test]
    fn matrix_operators() {
        let a: Matrix = "1 2; 3 4".parse().unwrap();
        let b: Matrix = "10 20; 30 40".parse().unwrap();
        assert_eq!("11 22; 33 44".parse::<Matrix>().unwrap(), a.clone() + b);
        assert_eq!("2 4; 6 8".parse::<Matrix>().unwrap(), a * 2);
    }

    #[test]
    fn matrix_transpose() {
        let m: Matrix = "1 2 3; 4 5 6".parse().unwrap();
        let t = m.transpose();
        assert_eq!((t.rows(), t.cols()), (3, 2));
        assert_eq!(t.to_string(), "1 4; 2 5; 3 6");
    }

    #[test]
    fn matrix_rejects_bad_input() {
        assert!("".parse::<Matrix>().is_err());
        assert!("1 2; 3".parse::<Matrix>().is_err());
        assert!("1 x".parse::<Matrix>().is_err());
    }
}
