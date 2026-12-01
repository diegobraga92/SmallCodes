//! Maximum of a slice: the whole item is the empty case.

/// Returns the largest element, or `None` when `xs` is empty.
///
/// `Option` rather than a sentinel (`0`, `i32::MIN`, `-1`) because a sentinel is
/// indistinguishable from a real maximum: `max_of(&[i32::MIN])` would lie. The
/// standard library's `max()` is the idiomatic loop -- same O(n), no `arr[0]`
/// that panics on empty.
pub fn max_of(xs: &[i32]) -> Option<i32> {
    xs.iter().copied().max()
}

/// The same answer for any totally ordered type, borrowing instead of copying.
///
/// This is what a caller with `String`s or structs actually wants; `i32` only
/// appears above because the exercise is stated in `i32`.
pub fn max_of_any<T: Ord>(xs: &[T]) -> Option<&T> {
    // why: `Ord`, not `PartialOrd` -- `f64` is the type that needs special
    // handling (NaN), and pretending it fits this signature would hide that.
    xs.iter().max()
}

fn main() {
    println!("{:?}", max_of(&[1, 1000, 25555, 340]));
    println!("{:?}", max_of(&[]));
    println!("{:?}", max_of_any(&["pear", "apple", "zucchini"]));
}

#[cfg(test)]
mod tests {
    use super::{max_of, max_of_any};

    #[test]
    fn empty_slice_has_no_maximum() {
        assert_eq!(max_of(&[]), None);
        assert_eq!(max_of_any::<&str>(&[]), None);
    }

    #[test]
    fn single_element_is_the_maximum() {
        assert_eq!(max_of(&[7]), Some(7));
    }

    #[test]
    fn all_negative_input_does_not_collapse_to_zero() {
        // The `let mut max = 0` initialiser fails exactly here.
        assert_eq!(max_of(&[-5, -3, -9]), Some(-3));
    }

    #[test]
    fn extremes_are_handled() {
        assert_eq!(max_of(&[i32::MIN, i32::MAX, 0]), Some(i32::MAX));
        assert_eq!(max_of(&[i32::MIN]), Some(i32::MIN));
    }

    #[test]
    fn duplicates_are_harmless() {
        assert_eq!(max_of(&[4, 4, 4]), Some(4));
        assert_eq!(max_of(&[4, 9, 9, 2]), Some(9));
    }

    #[test]
    fn generic_version_works_for_strings() {
        let words = ["pear", "apple", "zucchini"];
        assert_eq!(max_of_any(&words), Some(&"zucchini"));
    }
}
