# 014 — Memory-mapped file search

**Time:** 45 min · **Topics:** mmap, RAII for OS resources, bounds checks

## Problem

Implement `count_byte(path, byte)` and `count_pattern(path, pattern)` by mapping
the file read-only with `mmap` instead of reading it into a heap buffer.

- Wrap `open`, `fstat`, `mmap` and `munmap`/`close` in an RAII helper so every
  error path releases resources.
- A zero-length file must return 0 without calling `mmap` (it fails with `EINVAL`).
- `count_pattern` finds non-overlapping occurrences with `std::search` and never
  reads past the mapped end.
- Missing files throw `std::runtime_error`.

## Follow-ups

- What happens if another process truncates the file while it is mapped?
- Why is `MAP_PRIVATE` appropriate here, and when would you use `MAP_SHARED`?
- What signal is raised when you touch an unmapped page?

## Deliverable

Implement the search helpers in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`), then:

```sh
cd "cpp/practices/014 --- mmap_file_search"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/mmap_file_search
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
