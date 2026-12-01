//! Two-sum in a single pass, with arithmetic that cannot overflow.
//!
//! The classic answer is a `HashMap` from value to index. The subtlety is the
//! lookup key: `target - n` overflows `i32` at the extremes, which panics in a
//! debug build and silently wraps in release.

use std::collections::HashMap;

/// Returns the indices of two elements that sum to `target`, ascending.
///
/// O(n) time and O(n) space: one pass, remembering each value already seen. The
/// returned pair always has `first < second`, because a match is only looked up
/// among *earlier* elements.
pub fn two_sum(nums: &[i32], target: i32) -> Option<(usize, usize)> {
    let mut seen: HashMap<i64, usize> = HashMap::with_capacity(nums.len());

    for (idx, &value) in nums.iter().enumerate() {
        // why: the lookup key is widened to `i64`. For `target = i32::MAX` and
        // `value = -1`, `target - value` is `i32::MAX + 1` -- an overflow that
        // panics in debug and wraps to `i32::MIN` in release, turning a correct
        // answer into a wrong one.
        let needed = i64::from(target) - i64::from(value);
        if let Some(&first) = seen.get(&needed) {
            return Some((first, idx));
        }
        seen.insert(i64::from(value), idx);
    }

    None
}

fn main() {
    let cases: [(&[i32], i32); 4] = [
        (&[2, 7, 11, 15], 9),
        (&[3, 2, 4], 6),
        (&[3, 3], 6),
        (&[1, 2, 3], 10),
    ];
    for (nums, target) in cases {
        println!("{nums:?} target {target} -> {:?}", two_sum(nums, target));
    }
}

#[cfg(test)]
mod tests {
    use super::two_sum;

    #[test]
    fn finds_the_pair_when_one_exists() {
        assert_eq!(two_sum(&[2, 7, 11, 15], 9), Some((0, 1)));
        assert_eq!(two_sum(&[1, 2, 3, 4, 5, 6], 4), Some((0, 2)));
        assert_eq!(two_sum(&[3, 2, 4], 6), Some((1, 2)));
    }

    #[test]
    fn returns_none_when_no_pair_exists() {
        assert_eq!(two_sum(&[1, 2, 3], 10), None);
        assert_eq!(two_sum(&[], 0), None);
        assert_eq!(two_sum(&[5], 5), None);
    }

    #[test]
    fn an_element_cannot_be_used_twice() {
        // The naive `contains(target - n)` version returns true here; the answer
        // must be `None` because the same index cannot be counted twice.
        assert_eq!(two_sum(&[3, 2], 6), None);
    }

    #[test]
    fn duplicates_are_found_once_they_form_a_pair() {
        assert_eq!(two_sum(&[3, 3], 6), Some((0, 1)));
        assert_eq!(two_sum(&[1, 3, 3], 6), Some((1, 2)));
    }

    #[test]
    fn extremes_of_i32_do_not_overflow() {
        // i32::MIN + i32::MAX == -1, and `target - value` would overflow for the
        // pair below if the key were computed in `i32`.
        assert_eq!(two_sum(&[i32::MIN, i32::MAX], -1), Some((0, 1)));
        assert_eq!(two_sum(&[i32::MAX, 1], i32::MIN), None);
        assert_eq!(two_sum(&[i32::MAX, i32::MAX], -2), None);
    }

    #[test]
    fn result_is_ascending_and_actually_sums() {
        // A property instead of examples, compared against a quadratic oracle.
        let inputs: [&[i32]; 4] = [&[1, 5, 3, 9, -2], &[0, 0, 0], &[7], &[4, -4]];
        for nums in inputs {
            for target in -6..=12 {
                match two_sum(nums, target) {
                    Some((i, j)) => {
                        assert!(i < j, "{nums:?} target {target}: {i} >= {j}");
                        assert_eq!(
                            i64::from(nums[i]) + i64::from(nums[j]),
                            i64::from(target),
                            "{nums:?} target {target}: wrong pair"
                        );
                    }
                    None => {
                        // Confirm with the O(n²) oracle that nothing was missed.
                        let missed = nums.iter().enumerate().any(|(i, &a)| {
                            nums.iter()
                                .enumerate()
                                .skip(i + 1)
                                .any(|(_, &b)| i64::from(a) + i64::from(b) == i64::from(target))
                        });
                        assert!(!missed, "{nums:?} target {target}: a pair exists");
                    }
                }
            }
        }
    }
}
