//! A safe RAII wrapper around a raw page allocation.
//!
//! # What "safe wrapper" means here
//!
//! The operating system hands you a pointer and a size and asks you to promise
//! three things: free it exactly once, never touch it afterwards, and never let
//! two threads own it at the same time. This crate encodes those promises in a
//! type instead of in a comment:
//!
//! * the pointer is private, so a caller cannot free it;
//! * [`Drop`] frees it, so "exactly once" is a consequence of ownership;
//! * `&mut self` is required to write, so aliasing is checked by the borrow
//!   checker;
//! * `Send` is implemented **manually** and justified, because moving a
//!   uniquely-owned allocation between threads is sound while `Sync` would not be.
//!
//! Every `unsafe` block below carries a `// SAFETY:` note naming the invariant
//! being upheld -- that is the actual deliverable, not the wrapper.
//!
//! # Portability
//!
//! On Windows the allocation is `VirtualAlloc`/`VirtualFree`. Everywhere else the
//! same contract is provided by `std::alloc` with page-sized alignment, so the
//! item builds and tests on Linux while keeping one identical unsafe surface.
//! The Windows branch itself cannot be compiled on a non-Windows host; see the
//! README for the cross-check command.

use std::io;
use std::ptr::NonNull;

/// Page size used for the portable allocator; mirrors what `VirtualAlloc`
/// guarantees (Windows actually rounds to 64 KiB, which is also a multiple).
const PAGE: usize = 4096;

/// Raw Win32 declarations.
///
/// Declaring the two functions by hand (rather than pulling in `windows-sys`)
/// keeps the crate dependency-free and makes the ABI contract explicit: these
/// signatures must match `kernel32.dll`, and nothing in Rust checks that for you.
#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    pub const MEM_COMMIT: u32 = 0x0000_1000;
    pub const MEM_RESERVE: u32 = 0x0000_2000;
    pub const MEM_RELEASE: u32 = 0x0000_8000;
    pub const PAGE_READWRITE: u32 = 0x04;

    // SAFETY: these declarations are the ABI contract with `kernel32.dll`. A
    // wrong signature makes every call through it undefined behaviour, and the
    // compiler cannot check it -- only building for the target can.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub fn VirtualAlloc(
            address: *mut c_void,
            size: usize,
            alloc_type: u32,
            protect: u32,
        ) -> *mut c_void;
        pub fn VirtualFree(address: *mut c_void, size: usize, free_type: u32) -> i32;
    }
}

/// An owned, page-aligned, zero-initialised byte buffer.
///
/// The allocation is `len()` bytes long, zeroed on creation, and freed exactly
/// once when the buffer is dropped.
pub struct VirtualBuffer {
    ptr: NonNull<u8>,
    size: usize,
}

// SAFETY: the buffer uniquely owns its allocation. There is no aliasing pointer
// anywhere else (`ptr` is private and never copied out), and the memory is not
// thread-affine -- an allocation made on one thread may be freed on another,
// which is what every allocator supports. `NonNull` is `!Send`, so this has to
// be written out by hand; the argument, not the keyword, is the deliverable.
unsafe impl Send for VirtualBuffer {}

// SAFETY: `&self` exposes only `len()`, `is_empty()` and `&[u8]`, all read-only;
// any write needs `&mut self`, which the borrow checker makes exclusive. Two
// threads holding `&VirtualBuffer` therefore cannot alias a mutable access, so
// sharing the reference is sound even though the raw pointer is not.
unsafe impl Sync for VirtualBuffer {}

impl VirtualBuffer {
    /// Allocates `size` zeroed bytes, aligned to at least [`PAGE`].
    ///
    /// `size == 0` is legal: no OS call is made and the buffer is empty.
    pub fn new(size: usize) -> io::Result<Self> {
        if size == 0 {
            // why: neither VirtualAlloc(0) nor alloc with a zero-sized layout is
            // something a caller can rely on. A dangling-but-aligned pointer is
            // the standard answer: slices of length 0 never dereference it.
            return Ok(Self {
                ptr: NonNull::dangling(),
                size: 0,
            });
        }
        Ok(Self {
            ptr: allocate(size)?,
            size,
        })
    }

    /// Length of the buffer in bytes.
    pub fn len(&self) -> usize {
        self.size
    }

    /// True when the buffer holds no bytes.
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Read-only view of the whole buffer.
    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: `ptr` is either the dangling constant (when `size == 0`) or an
        // allocation of exactly `size` initialised bytes; `&self` means no
        // mutable access is outstanding, so a shared slice cannot alias a write.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.size) }
    }

    /// Mutable view of the whole buffer.
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: same allocation facts as `as_slice`, plus `&mut self`, which
        // guarantees this is the only live reference for the borrow's lifetime.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.size) }
    }
}

impl AsRef<[u8]> for VirtualBuffer {
    fn as_ref(&self) -> &[u8] {
        self.as_slice()
    }
}

impl AsMut<[u8]> for VirtualBuffer {
    fn as_mut(&mut self) -> &mut [u8] {
        self.as_mut_slice()
    }
}

impl Drop for VirtualBuffer {
    fn drop(&mut self) {
        // SAFETY: `drop` runs exactly once per value and `self` is the unique
        // owner, so this is the single matching free for the allocation made in
        // `new`. After it returns the pointer is never used again (`ptr` is not
        // exposed), and `size == 0` frees nothing.
        unsafe { release(self.ptr, self.size) };
    }
}

// ---- platform backends -----------------------------------------------------
//
// Two functions, one contract: `allocate` returns an owned, zeroed, page-aligned
// block of `size` bytes, and `release` gives it back. The cfg split is the whole
// portability story of the item -- everything above it is platform-independent.

#[cfg(windows)]
fn allocate(size: usize) -> io::Result<NonNull<u8>> {
    // SAFETY: reserve+commit with read/write is a valid flag combination, and a
    // null address asks the OS to pick the base. The result is checked for null
    // before it is wrapped in `NonNull`, so no null ever reaches safe code.
    let raw = unsafe {
        win::VirtualAlloc(
            std::ptr::null_mut(),
            size,
            win::MEM_COMMIT | win::MEM_RESERVE,
            win::PAGE_READWRITE,
        )
    };
    NonNull::new(raw.cast()).ok_or_else(io::Error::last_os_error)
}

#[cfg(not(windows))]
fn allocate(size: usize) -> io::Result<NonNull<u8>> {
    let layout = layout(size)?;
    // SAFETY: `layout` describes exactly `size` bytes with a power-of-two align,
    // and `size > 0` because `new` handles the empty case before calling here.
    let raw = unsafe { std::alloc::alloc_zeroed(layout) };
    // why: the global allocator signals failure with a null pointer, not an error
    // value; `last_os_error` is the closest thing to a reason (usually ENOMEM).
    NonNull::new(raw).ok_or_else(io::Error::last_os_error)
}

#[cfg(not(windows))]
fn layout(size: usize) -> io::Result<std::alloc::Layout> {
    // why: page alignment mirrors `VirtualAlloc`, so a caller can rely on the
    // same property on both platforms. The only failure is a size so large that
    // the layout would overflow `isize`.
    std::alloc::Layout::from_size_align(size, PAGE).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "allocation size out of range")
    })
}

/// # Safety
///
/// `ptr` must have come from `allocate(size)` and must not have been freed yet;
/// the caller must not use it afterwards.
#[cfg(windows)]
unsafe fn release(ptr: NonNull<u8>, size: usize) {
    if size == 0 {
        return;
    }
    // SAFETY: the pointer and size come from the matching `VirtualAlloc` call
    // (`MEM_RESERVE` allocations are released with size 0), and `Drop` is the
    // only caller, so this free happens exactly once.
    unsafe {
        win::VirtualFree(ptr.as_ptr().cast(), 0, win::MEM_RELEASE);
    }
}

/// # Safety
///
/// `ptr` must have come from `allocate(size)` and must not have been freed yet;
/// the caller must not use it afterwards.
#[cfg(not(windows))]
unsafe fn release(ptr: NonNull<u8>, size: usize) {
    if size == 0 {
        return;
    }
    if let Ok(layout) = layout(size) {
        // SAFETY: `alloc_zeroed` with this exact layout produced `ptr`, `Drop`
        // is the only caller, and the layout is recomputed identically.
        unsafe { std::alloc::dealloc(ptr.as_ptr(), layout) };
    }
}

#[cfg(test)]
mod tests {
    use super::{PAGE, VirtualBuffer};

    #[test]
    fn zero_length_buffer_is_usable() {
        let mut buf = VirtualBuffer::new(0).expect("zero-length allocation");
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
        assert!(buf.as_slice().is_empty());
        assert!(buf.as_mut_slice().is_empty());
    }

    #[test]
    fn memory_starts_zeroed() {
        let buf = VirtualBuffer::new(PAGE).expect("one page");
        assert!(buf.as_slice().iter().all(|byte| *byte == 0));
    }

    #[test]
    fn writes_are_visible_and_stay_inside_their_bytes() {
        let mut buf = VirtualBuffer::new(64).expect("64 bytes");
        buf.as_mut_slice()[0] = 7;
        buf.as_mut_slice()[63] = 9;
        assert_eq!(buf.as_slice()[0], 7);
        assert_eq!(buf.as_slice()[63], 9);
        assert!(buf.as_slice()[1..63].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn buffer_moves_across_threads() {
        let mut buf = VirtualBuffer::new(PAGE).expect("one page");
        buf.as_mut_slice()[0] = 1;

        // The `unsafe impl Send` is only sound if this works: ownership moves to
        // the thread, which returns the buffer so the main thread frees it.
        let handle = std::thread::spawn(move || {
            buf.as_mut_slice()[1] = 2;
            buf
        });
        let buf = handle.join().expect("worker thread panicked");

        assert_eq!(&buf.as_slice()[..2], &[1, 2]);
    }

    #[test]
    fn buffer_can_be_read_from_several_threads() {
        let mut buf = VirtualBuffer::new(PAGE).expect("one page");
        buf.as_mut_slice()[0] = 42;

        // `unsafe impl Sync` is only sound because this cannot also write.
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| assert_eq!(buf.as_slice()[0], 42));
            }
        });
    }

    #[test]
    fn spans_several_pages() {
        let size = PAGE * 3;
        let mut buf = VirtualBuffer::new(size).expect("three pages");
        buf.as_mut_slice()[0] = 1;
        buf.as_mut_slice()[size - 1] = 3;
        assert_eq!(buf.as_slice()[size - 1], 3);
        assert_eq!(buf.as_slice()[size / 2], 0);
    }

    #[cfg(not(windows))]
    #[test]
    fn allocation_is_page_aligned() {
        let buf = VirtualBuffer::new(1).expect("one byte");
        let addr = buf.as_slice().as_ptr() as usize;
        assert_eq!(addr % PAGE, 0, "allocator returned {addr:#x}");
    }

    #[test]
    fn repeated_allocate_and_drop() {
        // A double free or a mismatched layout would show up here or under ASan
        // (`RUSTFLAGS=-Zsanitizer=address cargo +nightly test`).
        for size in [0usize, 1, 64, PAGE, PAGE + 1] {
            for _ in 0..100 {
                let mut buf = VirtualBuffer::new(size).expect("allocation");
                if !buf.is_empty() {
                    buf.as_mut_slice()[0] = 1;
                    assert_eq!(buf.as_slice()[0], 1);
                }
                assert_eq!(buf.len(), size);
            }
        }
    }

    #[test]
    fn works_through_the_as_ref_traits() {
        let mut buf = VirtualBuffer::new(8).expect("8 bytes");
        buf.as_mut()[2] = 42;
        let bytes: &[u8] = buf.as_ref();
        assert_eq!(bytes[2], 42);
    }
}
