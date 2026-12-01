//! Demo: allocate a page, write through the safe API, and let `Drop` free it.
//! On Windows this goes through `VirtualAlloc`; everywhere else `std::alloc`.

use safe_wrapper_over_ffi::VirtualBuffer;

fn main() -> std::io::Result<()> {
    let mut buf = VirtualBuffer::new(4096)?;

    // why: the buffer arrives zeroed -- that is what `VirtualAlloc` gives for
    // committed pages, and the reason the portable backend uses `alloc_zeroed`.
    assert!(buf.as_slice().iter().all(|byte| *byte == 0));

    buf.as_mut_slice()[0] = 42;
    assert_eq!(buf.as_slice()[0], 42);

    println!(
        "{} bytes at {:p}, buf[0] = {}",
        buf.len(),
        buf.as_slice().as_ptr(),
        buf.as_slice()[0]
    );
    Ok(())
}
