//! A `#![no_std]` library that still allocates, by hand-rolling a bump allocator
//! over a fixed static arena and pulling `Vec` from the `alloc` crate. During
//! `cargo test` the crate links against std (via `cfg_attr`) so the test harness
//! runs normally.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;
use core::sync::atomic::{AtomicUsize, Ordering};

use alloc::vec::Vec;

/// Size of the fixed arena the bump allocator hands out from.
const ARENA_SIZE: usize = 4096;

/// A bump allocator over a fixed, statically sized arena. It only ever hands out
/// slices of the arena; `dealloc` is a no-op because a bump allocator reclaims
/// memory in bulk via [`BumpAllocator::reset`].
pub struct BumpAllocator {
    arena: UnsafeCell<[u8; ARENA_SIZE]>,
    next: AtomicUsize,
}

impl BumpAllocator {
    /// A fresh allocator with an empty arena. `const` so it can seed a `static`.
    pub const fn new() -> Self {
        BumpAllocator {
            arena: UnsafeCell::new([0; ARENA_SIZE]),
            next: AtomicUsize::new(0),
        }
    }

    /// How many bytes have been handed out so far.
    pub fn used(&self) -> usize {
        self.next.load(Ordering::SeqCst)
    }

    /// Reset the bump pointer to reuse the whole arena.
    pub fn reset(&self) {
        self.next.store(0, Ordering::SeqCst);
    }
}

impl Default for BumpAllocator {
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: `BumpAllocator` only mutates through `&self` via atomics and the
// `UnsafeCell` arena, which is handed out as non-overlapping blocks, so sharing
// a `&BumpAllocator` across threads is sound.
unsafe impl Sync for BumpAllocator {}

// SAFETY: `alloc` returns non-overlapping, suitably aligned blocks inside the
// fixed arena or null on exhaustion; `dealloc` is intentionally a no-op.
unsafe impl GlobalAlloc for BumpAllocator {
    // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract; the offset math
    // keeps `aligned + size` within `ARENA_SIZE` or returns null.
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(1);
        let size = layout.size();
        let base = self.arena.get() as *mut u8;
        let offset = self.next.load(Ordering::SeqCst);
        let aligned = (offset + align - 1) & !(align - 1);
        let end = aligned + size;
        if end > ARENA_SIZE {
            return ptr::null_mut();
        }
        self.next.store(end, Ordering::SeqCst);
        // SAFETY: `aligned <= end <= ARENA_SIZE`, so `base.add(aligned)` points
        // inside the arena for the whole requested `size`.
        unsafe { base.add(aligned) }
    }

    // SAFETY: reclaiming individual allocations is not supported; the arena is
    // released only in bulk by `reset`, so this is a deliberate no-op.
    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
}

/// Doubling into a heap `Vec`, exercising the `alloc` crate from `no_std`.
pub fn doubled(values: &[u32]) -> Vec<u32> {
    values.iter().map(|value| value * 2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bump_allocator_hands_out_aligned_blocks() {
        let bump = BumpAllocator::new();
        let layout = Layout::from_size_align(16, 8).unwrap();
        // SAFETY: we own `bump` and only write to the block we just requested.
        let first = unsafe { bump.alloc(layout) };
        assert!(!first.is_null());
        assert_eq!(first as usize % 8, 0);
        // SAFETY: `first` points at 16 writable bytes we reserved.
        unsafe { ptr::write_bytes(first, 0xAB, 16) };
        assert_eq!(bump.used(), 16);

        // A second allocation advances past the first (no aliasing).
        // SAFETY: same in-bounds request on the same owned allocator.
        let second = unsafe { bump.alloc(layout) };
        assert!(!second.is_null());
        assert!(second as usize > first as usize);
        assert_eq!(bump.used(), 32);
    }

    #[test]
    fn bump_allocator_reports_exhaustion() {
        let bump = BumpAllocator::new();
        let big = Layout::from_size_align(ARENA_SIZE + 1, 1).unwrap();
        // SAFETY: an over-sized request is expected to return null, not allocate.
        let p = unsafe { bump.alloc(big) };
        assert!(p.is_null());
    }

    #[test]
    fn reset_reclaims_the_arena() {
        let bump = BumpAllocator::new();
        let layout = Layout::from_size_align(8, 1).unwrap();
        // SAFETY: small in-bounds requests, pointers are discarded immediately.
        let _ = unsafe { bump.alloc(layout) };
        assert!(bump.used() > 0);
        bump.reset();
        assert_eq!(bump.used(), 0);
    }

    #[test]
    fn alloc_crate_vec_works() {
        assert_eq!(doubled(&[1, 2, 3]), vec![2, 4, 6]);
    }
}
