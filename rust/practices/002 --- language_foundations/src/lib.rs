//! Three language fundamentals working together: an enum with methods, a
//! trait with generic code driven by it, and a module that hides an invariant
//! behind a public API (visibility as a design tool).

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
