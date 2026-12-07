use ffi_and_no_std::{c_add, read_u32_be, safe_add, swap_pairs, Pair};

#[test]
fn c_abi_adds_with_wrapping() {
    assert_eq!(c_add(2, 3), 5);
    assert_eq!(c_add(i32::MAX, 1), i32::MIN); // wrapping, not panicking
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
    assert_eq!(odd, [2, 1, 3]); // trailing element untouched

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
