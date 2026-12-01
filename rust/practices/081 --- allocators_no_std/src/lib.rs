#![cfg_attr(not(test), no_std)]
//! A bump allocator and a no_std-compatible GlobalAlloc implementation.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};

const CAPACITY: usize = 1024;

pub struct BumpAllocator {
    buffer: UnsafeCell<[u8; CAPACITY]>,
    used: AtomicUsize,
}

impl BumpAllocator {
    pub const fn new() -> Self {
        Self { buffer: UnsafeCell::new([0; CAPACITY]), used: AtomicUsize::new(0) }
    }

    pub fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }

    pub fn reset(&self) {
        self.used.store(0, Ordering::Relaxed);
    }
}

impl Default for BumpAllocator {
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: allocation is a monotonic bump over a fixed buffer; each successful
// allocation returns a disjoint region, and dealloc merely rewinds nothing.
unsafe impl GlobalAlloc for BumpAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let start = self.used.load(Ordering::Relaxed);
        let aligned = (start + layout.align() - 1) & !(layout.align() - 1);
        let end = match aligned.checked_add(layout.size()) {
            Some(end) if end <= CAPACITY => end,
            _ => return core::ptr::null_mut(),
        };
        self.used.store(end, Ordering::Relaxed);
        // SAFETY: `aligned..end` is inside the single buffer and does not overlap
        // any earlier allocation because the bump pointer only moves forward.
        unsafe { (self.buffer.get() as *mut u8).add(aligned) }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {
        // A bump allocator reclaims all allocations at once with `reset`.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocations_are_aligned_and_bounded() {
        let allocator = BumpAllocator::new();
        let layout = Layout::from_size_align(16, 8).unwrap();
        // SAFETY: the layout is valid and the allocator outlives the allocation.
        let pointer = unsafe { allocator.alloc(layout) };
        assert!(!pointer.is_null());
        assert_eq!(pointer as usize % 8, 0);
        assert!(allocator.used() >= 16);
        // SAFETY: `pointer` came from this allocator and the layout is unchanged.
        unsafe { allocator.dealloc(pointer, layout) };
    }

    #[test]
    fn exhausting_the_buffer_returns_null() {
        let allocator = BumpAllocator::new();
        let layout = Layout::from_size_align(CAPACITY, 1).unwrap();
        // SAFETY: both layouts are valid and the allocator has not been reset yet.
        assert!(!unsafe { allocator.alloc(layout) }.is_null());
        assert!(unsafe { allocator.alloc(Layout::from_size_align(1, 1).unwrap()) }.is_null());
        allocator.reset();
        assert_eq!(allocator.used(), 0);
    }
}
