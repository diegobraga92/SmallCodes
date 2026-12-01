# 002 — RAII file descriptor wrapper

## Problem

Wrap a POSIX file descriptor so that it is closed exactly once, never copied, and still usable
after being moved from — the three failure modes of hand-written `open`/`close`. Errors are
values (`std::optional`), not exceptions, so a failed open cannot leave a half-built owner.

## Interface

```cpp
class File {
    enum class Mode { Read, Write, Append };
    static std::optional<File> open(const std::filesystem::path&, Mode);

    ~File();                                  // closes
    File(const File&) = delete;               // one owner
    File& operator=(const File&) = delete;
    File(File&&) noexcept;                    // transfers, empties the source
    File& operator=(File&&) noexcept;

    void close() noexcept;                    // idempotent
    [[nodiscard]] bool is_open() const;
    [[nodiscard]] int descriptor() const;
    bool write_all(std::string_view) const;   // loops over short writes and EINTR
    std::string read_all() const;
    static int live_handles();                // leak detector
};
```

## Why this design

1. **Move-only.** Two `File` objects sharing one descriptor means a double `close`, which on a
   reused descriptor number corrupts an unrelated file. `= delete` on the copy operations
   makes that a compile error instead of a heisenbug.
2. **`close()` is idempotent and tolerates a moved-from object.** `descriptor_ == -1` is the
   "owns nothing" state, so the destructor needs no special case and a manual `close()` before
   the scope ends cannot double-free.
3. **`std::optional<File>` from a static factory, not a throwing constructor.** The class can
   only be constructed from a descriptor that is already open, so there is no "constructed but
   invalid" state to check. Callers who prefer exceptions wrap the `optional`.
4. **`write_all` loops.** A single `write` may write fewer bytes than requested; treating it as
   complete is the classic truncated-file bug, and `EINTR` must be retried rather than
   reported. `read_all` shows the same loop on the read side.
5. **A live-handle counter, checked by every test.** `close` failures are silent by nature —
   `::close`'s error is unactionable — so "did we leak a descriptor?" has to be observable, not
   asserted by eye.

## Complexity

| | |
|---|---|
| `open`, `close` | O(1) syscall |
| `write_all` / `read_all` | O(n) bytes, O(1) extra space (4 KiB stack buffer) |
| move | O(1), no syscall |

## What breaks

- **The counter caught the author's own bug.** The move constructor incremented `live_` while
  the source kept its claim, so the count doubled; every "exactly one handle" assertion failed
  on the first run. A move must be *count-neutral* — it changes who owns, not how many exist.
- **`::close`'s error is dropped.** On NFS a delayed write error can surface here; nothing
  sensible is left to do in a destructor, which is why the destructor does not throw.
- **No `fsync`, no offset handling.** `write_all` writes at the current offset; two `File`s on
  one path have independent offsets and no coordination.
- **Tests touch the filesystem.** They use `std::filesystem::temp_directory_path()` and a
  `ScratchFile` RAII helper that removes the file even when a check fails, but they need a
  writable temp directory.

## Drills

[`X01`](../../README.md#x01--posix-fd-raii), [`W10`](../../README.md#w10--newdelete-discipline)
in [§5](../../README.md#5-theory-drills).

## Provenance

From `examples/Performance/file_raii.cpp` and `examples/ffi_raii_inference_handle.cpp`: the
originals used `fclose` in a destructor with a copyable wrapper (usable after a copy, hence
double-close) and never checked partial writes. Now move-only, idempotent, `write_all`, with
seven tests and a handle counter.
