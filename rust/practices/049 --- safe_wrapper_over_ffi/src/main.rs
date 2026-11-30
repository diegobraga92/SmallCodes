use std::io;
use windows_sys::Win32::System::Memory::{
    VirtualAlloc, VirtualFree, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};

/// A safe RAII wrapper around a Windows virtual memory allocation.
/// This demonstrates: `unsafe` blocks, manual `Send` impl, and proper cleanup.
pub struct VirtualBuffer {
    ptr: *mut u8,
    size: usize,
}

// SAFETY: The raw pointer is uniquely owned by this struct.
// The allocation is process-wide, so moving it between threads is safe.
unsafe impl Send for VirtualBuffer {}

impl VirtualBuffer {
    pub fn new(size: usize) -> io::Result<Self> {
        // SAFETY: We pass valid flags and null for the address, letting the OS choose.
        let ptr = unsafe {
            VirtualAlloc(
                std::ptr::null_mut(),
                size,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        } as *mut u8;

        if ptr.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self { ptr, size })
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        // SAFETY: The pointer is valid for `size` bytes and properly aligned.
        unsafe { std::slice::from_raw_parts(self.ptr, self.size) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: Same as above, plus we have exclusive access via `&mut self`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.size) }
    }
}

impl Drop for VirtualBuffer {
    fn drop(&mut self) {
        // SAFETY: The pointer was returned by VirtualAlloc and is not used after drop.
        unsafe {
            VirtualFree(self.ptr as *mut _, 0, MEM_RELEASE);
        }
    }
}

// Usage in a cross-platform context:
#[cfg(windows)]
fn demonstrate_ffi() -> io::Result<()> {
    let mut buf = VirtualBuffer::new(4096)?;
    buf.as_mut_slice()[0] = 42;
    assert_eq!(buf.as_slice()[0], 42);
    Ok(())
}
