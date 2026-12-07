//! Crossing the `unsafe` boundary and then closing it again: a `repr(C)` value
//! handed across a C ABI, a raw-pointer routine wrapped in a safe function, and
//! a byte reader that never lets an out-of-bounds read escape. Every `unsafe`
//! block is justified with a `// SAFETY:` note.

/// A C-compatible pair, laid out exactly like `struct pair { int32_t a, b; }`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub a: i32,
    pub b: i32,
}

/// A function with C linkage, callable from C and from safe Rust alike.
#[unsafe(no_mangle)]
pub extern "C" fn c_add(a: i32, b: i32) -> i32 {
    a.wrapping_add(b)
}

/// Safe wrapper over the `extern "C"` function: callers need no `unsafe`.
pub fn safe_add(a: i32, b: i32) -> i32 {
    c_add(a, b)
}

/// Swap adjacent elements in place using raw pointers. The safe signature hides
/// the `unsafe` from callers.
pub fn swap_pairs(values: &mut [i32]) {
    let even = values.len() - values.len() % 2;
    for i in (0..even).step_by(2) {
        // SAFETY: the loop runs `i` up to `even - 2`, so both `i` and `i + 1`
        // are strictly less than `values.len()`, and `as_mut_ptr` is valid for
        // the whole slice; the two pointers never alias because `i != i + 1`.
        unsafe {
            std::ptr::swap(values.as_mut_ptr().add(i), values.as_mut_ptr().add(i + 1));
        }
    }
}

/// Read a big-endian `u32` from the first four bytes, with no out-of-bounds
/// access possible: the length check is the whole safety argument.
pub fn read_u32_be(bytes: &[u8]) -> Option<u32> {
    let chunk: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    Some(u32::from_be_bytes(chunk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_abi_adds_with_wrapping() {
        assert_eq!(c_add(2, 3), 5);
        assert_eq!(c_add(i32::MAX, 1), i32::MIN);
        assert_eq!(safe_add(10, 20), 30);
    }

    #[test]
    fn repr_c_struct_is_plain_ints() {
        assert_eq!(std::mem::size_of::<Pair>(), 2 * std::mem::size_of::<i32>());
        let pair = Pair { a: 1, b: -1 };
        assert_eq!(pair, Pair { a: 1, b: -1 });
    }

    #[test]
    fn swap_pairs_handles_odd_and_empty() {
        let mut even = [1, 2, 3, 4];
        swap_pairs(&mut even);
        assert_eq!(even, [2, 1, 4, 3]);

        let mut odd = [1, 2, 3];
        swap_pairs(&mut odd);
        assert_eq!(odd, [2, 1, 3]);

        let mut empty: [i32; 0] = [];
        swap_pairs(&mut empty);
        assert_eq!(empty, []);
    }

    #[test]
    fn safe_byte_reader_rejects_short_input() {
        assert_eq!(read_u32_be(&[0x01, 0x02, 0x03, 0x04, 0x05]), Some(0x0102_0304));
        assert_eq!(read_u32_be(&[0x01, 0x02, 0x03]), None);
        assert_eq!(read_u32_be(&[]), None);
    }
}
