# no_std allocator lab

Reference-only `#![no_std]` crate demonstrating a bump `GlobalAlloc` and
allocation-free data structures. Kept out of the numbered ladder because it
needs a bare-metal/no-std target to be meaningful.

```sh
cd rust/labs/05_no_std_allocator
cargo test --offline
```
