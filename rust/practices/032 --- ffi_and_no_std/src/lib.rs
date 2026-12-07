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

/// Swap adjacent elements in place using raw pointers. This is the kind of tight
/// loop where `unsafe` can help; the safe signature hides it.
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
