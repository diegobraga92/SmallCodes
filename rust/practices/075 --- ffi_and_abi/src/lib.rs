//! Calling a C function and keeping the FFI surface explicit.

use std::ffi::CStr;
use std::mem::{MaybeUninit, transmute};
use std::os::raw::{c_char, c_int};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub id: c_int,
    pub value: f64,
}

// SAFETY: these declarations mirror the C standard library signatures. The
// caller must pass a valid NUL-terminated pointer, which `c_strlen` guarantees.
unsafe extern "C" {
    fn strlen(text: *const c_char) -> usize;
}

/// Calls C `strlen` through a safe borrow.
pub fn c_strlen(text: &CStr) -> usize {
    // SAFETY: `text` is NUL-terminated by CStr, which is exactly strlen's contract.
    unsafe { strlen(text.as_ptr()) }
}

pub fn describe(pair: Pair) -> String {
    format!("{}:{:.1}", pair.id, pair.value)
}

/// Invokes a C-ABI callback for every value.
pub fn callback_map(values: &[i32], callback: extern "C" fn(c_int) -> c_int) -> Vec<i32> {
    values.iter().map(|&value| callback(value)).collect()
}

/// Returns the byte representation of a `u32`.
#[allow(unnecessary_transmutes)]
pub fn bits_of(value: u32) -> [u8; 4] {
    // SAFETY: both types are exactly four bytes; every bit pattern is a valid u32.
    unsafe { transmute(value) }
}

/// Initialises a fixed array through `MaybeUninit` and only then assumes it.
pub fn initialized_bytes() -> [u8; 4] {
    let mut slots = [MaybeUninit::<u8>::uninit(); 4];
    for (index, slot) in slots.iter_mut().enumerate() {
        slot.write(index as u8 + 1);
    }
    // SAFETY: every slot was written in the loop above, so the array is fully initialised.
    unsafe { transmute(slots) }
}

pub extern "C" fn double_callback(value: c_int) -> c_int {
    value * 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn calls_c_strlen() {
        let text = CString::new("hello").unwrap();
        assert_eq!(c_strlen(&text), 5);
    }

    #[test]
    fn repr_c_pair_is_copyable() {
        let pair = Pair { id: 7, value: 2.5 };
        let copy = pair;
        assert_eq!(copy, pair);
        assert_eq!(describe(copy), "7:2.5");
    }

    #[test]
    fn callbacks_and_uninitialised_storage_are_safe_at_the_edge() {
        assert_eq!(callback_map(&[1, 2, 3], double_callback), vec![2, 4, 6]);
        let value = 0x0102_0304;
        assert_eq!(u32::from_ne_bytes(bits_of(value)), value);
        assert_eq!(initialized_bytes(), [1, 2, 3, 4]);
    }
}
