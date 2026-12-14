# 013 — POSIX file copy

**Time:** 45 min · **Topics:** POSIX I/O, EINTR, partial writes, error cleanup

## Problem

Implement `ladder::copy_file(source, destination)` using only POSIX file APIs
(`open`, `fstat`, `read`, `write`, `close`, `unlink`).

- Copy in chunks (e.g. 64 KiB); a single `read`/`write` need not transfer the
  whole request, and both must retry on `EINTR`.
- Create the destination with the source's permission bits (`st_mode & 0777`),
  truncating any existing file.
- If any step fails after the destination is created, unlink the partial file,
  close both descriptors, and throw `std::runtime_error` with a useful message.
- Handle a missing source without leaking descriptors.

## Follow-ups

- Why is checking `write()` for a short count mandatory?
- When would you use `sendfile(2)` or `copy_file_range(2)` instead?
- How do `O_CLOEXEC` and `O_EXCL` change the failure modes?

## Deliverable

Implement `copy_file` in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`), then:

```sh
cd "cpp/practices/013 --- posix_file_copy"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/posix_file_copy
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
