# 049 — safe wrapper around an unsafe allocation API

## Problem

Give a raw, page-granular OS allocation a safe Rust API: free it exactly once, never touch
it afterwards, never alias a read and a write, and allow it to move between threads. The
original version of this item wrapped `VirtualAlloc`/`VirtualFree`; the subject is not the
FFI call, it is the *safety argument* around it — every `unsafe` block has to name the
invariant it relies on, and the type has to make the alternative unrepresentable.

## Interface

```rust
let mut buf = VirtualBuffer::new(4096)?;   // zeroed, >= page aligned
buf.len()            -> usize
buf.is_empty()       -> bool
buf.as_slice()       -> &[u8]              // read-only
buf.as_mut_slice()   -> &mut [u8]          // exclusive by borrow
buf.as_ref() / buf.as_mut()                // AsRef<[u8]> / AsMut<[u8]>
// Drop frees; Send + Sync are manual impls with a written justification
```

There is no `free()`, no `clone()`, no `ptr()`: the three ways to break the OS contract
(double free, use-after-free, aliasing) are not expressible.

## Why this design

1. **An owning wrapper instead of a bare `*mut u8`**, or a `Vec<u8>`.
   A `Vec<u8>` is safe and would make the item trivial — but it *cannot* give page
   alignment or page granularity, which is the entire reason to call `VirtualAlloc` (shared
   memory, guard pages, `madvise`, handing memory to a driver). The wrapper exists to keep
   the raw allocation while removing the ability to misuse it.
2. **`Send` and `Sync` written by hand, with the argument spelled out.** `NonNull<u8>` is
   `!Send`/`!Sync`, so both impls are manual. `Send` is sound because the allocation is not
   thread-affine (every allocator supports cross-thread free) and there is exactly one
   owner. `Sync` is sound because `&self` is read-only — any write needs `&mut self`, which
   the borrow checker makes exclusive. Rejected alternative: implement only `Send` and say
   "shared references are dangerous" — that is folklore, and the two-thread read test in
   `lib.rs` shows the difference.
3. **A dangling `NonNull` for `size == 0`.** Both `alloc` with a zero-sized layout and
   `VirtualAlloc(0)` are at best unspecified, at worst UB. Returning a dangling but aligned
   pointer keeps `new(0)` total and makes `Drop` a no-op, which is what a caller mapping a
   config value of 0 expects.
4. **The Win32 functions declared in this crate, not `windows-sys`.** The `extern "system"`
   block *is* the lesson — its signature must match `kernel32.dll` and nothing in Rust
   verifies that. Keeping it local also keeps the crate dependency-free, so it resolves and
   tests offline. The cost is real and named below: that branch is not compiled here.

## Complexity

| operation | time | space |
|-----------|------|-------|
| `new(n)` | O(1) + one OS call | O(n) committed |
| `as_slice`, `as_mut_slice`, `len` | O(1) | — |
| `Drop` | O(1) + one OS call | — |

Two platform details worth saying out loud: `VirtualAlloc` *reserves* in 64 KiB granules but
*commits* in 4 KiB pages, so `new(1)` reserves 64 KiB and commits 4 KiB; and committed pages
are zero by contract, which is why zeroing is not an extra pass (the portable backend uses
`alloc_zeroed` to match).

## What breaks

- **Double free.** Prevented structurally: no `Clone`, no `Copy`, no public pointer. The
  remaining hazard is `std::mem::forget`, which leaks (safe, and the only way to lose the
  allocation) — a documented consequence of `Drop`-based ownership, not a bug.
- **Use after free.** The pointer is private and there is no `as_ptr()` escape hatch. Adding
  one is a real API decision: it hands the caller the ability to break the contract.
- **A free with the wrong size.** `size` travels with the pointer, so `Drop` cannot get it
  from a slice's length (which would be wrong for a sub-slice).
- **Aliasing.** Writing requires `&mut self`; the compile error is the feature.
- **Alignment folklore.** "Page aligned" here means *at least* 4096. `VirtualAlloc` returns
  memory aligned to the 64 KiB allocation granularity, so a test asserting exactly `% 4096`
  passes on both platforms but a program assuming it got exactly `n` bytes reserved is wrong.
- **A misleading error.** When the global allocator returns null it may not have set `errno`,
  so `last_os_error()` can carry a stale code. The null check is the signal; the `io::Error`
  is a convenience.
- **The Windows branch is reviewed, not tested, here.** This machine is Linux, so
  `#[cfg(windows)]` was never compiled. To check it:

  ```sh
  rustup target add x86_64-pc-windows-gnu
  cargo check --target x86_64-pc-windows-gnu
  ```

## Follow-ups

1. **`advise(DontNeed)` / `MEM_RESET`** — hand pages back to the OS without freeing the
   mapping, which is what a long-lived buffer pool wants.
2. **A file-backed mapping** (`CreateFileMapping`/`mmap`) behind the same type: the ownership
   argument survives, the `Drop` order starts to matter (unmap before closing the file).
3. **`Read`/`Write` implementations** so the buffer can be used with `io::copy` instead of
   slices, and an `as_ptr()` with a documented contract for C APIs that insist on one.
4. **Proof, not assertion:** run this under `-Zsanitizer=address` and Miri, and add a loom
   test for the `Send`/`Sync` claims. The tests here exercise behaviour; they do not prove
   the absence of UB.

## Drills

[`D06`](../../README.md#d06--sound-unsafe-wrapper), [`X07`](../../README.md#x07--ffi-boundary),
[`X10`](../../README.md#x10--cross-platform-split) and
[`P04`](../../README.md#p04--windows-and-unsafe-deep-dive--p3-optional) in
[§5](../../README.md#5-theory-drills).

## Provenance

Lifted from the `windows_os` sketch, which used `windows_sys` without declaring the
dependency, had no non-Windows path at all, and was skipped by `verify.sh` as unbuildable.
It is now dependency-free, compiles and passes nine tests on Linux, keeps the Win32 path
behind `#[cfg(windows)]` with the `extern "system"` block written out, and the skip entry is
gone. The three FFI projects this item grew out of are in
[`reference/`](reference/README.md).
