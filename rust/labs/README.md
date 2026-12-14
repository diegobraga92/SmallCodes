# Rust labs

Reference-only material that needs a target or platform not present in the main ladder. These entries are not numbered.

| Lab | Topic |
|-----|-------|
| [Embedded HAL](<01_embedded_hal>) | GPIO, I2C and interrupt handlers on a Cortex-M target; needs a board or QEMU. |
| [SIMD with std::arch](<02_simd_std_arch>) | target_feature, runtime detection and portable fallbacks. |
| [Deployment and cross-compilation](<03_deployment_cross_compile>) | musl targets, release profiles, stripped binaries and container images. |
| [Windows and unsafe APIs](<04_windows_unsafe>) | Win32 handles, wide strings and RAII over unsafe platform calls. |
| [no_std allocator](<05_no_std_allocator>) | `#![no_std]` crate with a bump `GlobalAlloc` and allocation-free data structures. |
