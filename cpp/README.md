# C++ interview track

20 single-sitting practice items plus longer projects, refreshers and labs.
The practices are ordered by difficulty, mix modern C++ data structures,
concurrency and POSIX/OS drills, and each fits one interview-style sitting.
The root of an item is the starter/contract and prompt; `solution/` is the
reference implementation with its tests and demo.

## How to work

1. Start at `001` and move down. Read the README and implement against the
   contract header and `tests.cpp` (or single-file drill).
2. Build the starter with `cmake -S . -B build && cmake --build build -j`, run
   `ctest --test-dir build --output-on-failure`, then compare with `solution/`.
3. Keep a session to the stated time. If it overruns, stop and note the
   missing invariant rather than pushing through.
4. Items that need multiple files or external framing live in `projects/`;
   reference notes live in `refreshers/`; platform material lives in `labs/`.

## Practices

| # | Exercise | Time | Topics |
|---|----------|------|--------|
| 001 | [RAII buffer with move semantics](<practices/001 --- raii_buffer>) | 55 min | raii, rule-of-five, move-semantics, copy-elision |
| 002 | [Ring buffer with wraparound](<practices/002 --- ring_buffer>) | 45 min | containers, algorithms |
| 003 | [Top-K frequent tokens](<practices/003 --- top_k_frequent>) | 45 min | containers, algorithms |
| 004 | [Generic iterator-based binary search](<practices/004 --- binary_search>) | 45 min | algorithms, iterators |
| 005 | [LRU cache with O(1) get and put](<practices/005 --- lru_cache>) | 60 min | containers, algorithms |
| 006 | [Streaming median with two heaps](<practices/006 --- streaming_median>) | 60 min | containers, heaps |
| 007 | [Bounded blocking queue](<practices/007 --- bounded_blocking_queue>) | 60 min | concurrency, synchronisation |
| 008 | [Thread pool with result propagation](<practices/008 --- thread_pool>) | 60 min | concurrency, synchronisation |
| 009 | [Capstone: a task engine](<practices/009 --- task_engine>) | 60 min | capstone, containers, threads, algorithms |
| 010 | [`shared_ptr` from scratch](<practices/010 --- shared_ptr_from_scratch>) | 60 min | smart-pointers, reference-counting, atomics, raii |
| 011 | [Fixed-size memory pool allocator](<practices/011 --- memory_pool_allocator>) | 50 min | allocators, alignment, intrusive free list, ownership |
| 012 | [Spinlock and guarded counter](<practices/012 --- spinlock_and_counter>) | 40 min | atomics, memory ordering, RAII lock guard |
| 013 | [POSIX file copy](<practices/013 --- posix_file_copy>) | 45 min | POSIX I/O, EINTR, partial writes, error cleanup |
| 014 | [Memory-mapped file search](<practices/014 --- mmap_file_search>) | 45 min | mmap, RAII for OS resources, bounds checks |
| 015 | [fork/exec pipeline](<practices/015 --- fork_exec_pipeline>) | 50 min | processes, pipes, dup2, execvp, waitpid |
| 016 | [Signal handling and timeouts](<practices/016 --- signal_timeout>) | 40 min | signals, sigaction, signal masks, pending signals |
| 017 | [poll-based echo server](<practices/017 --- poll_echo_server>) | 60 min | sockets, poll, non-blocking accept, event loops |
| 018 | [TTL cache with an injected clock](<practices/018 --- ttl_cache>) | 40 min | generics, expiry semantics, testability |
| 019 | [Token-bucket rate limiter](<practices/019 --- rate_limiter>) | 35 min | time-based accounting, floating point, deterministic tests |
| 020 | [TLV binary codec](<practices/020 --- tlv_codec>) | 45 min | binary protocols, endianness, bounds checking, std::span |

## Projects, refreshers and labs

- [projects/](projects/README.md) — lock-free SPSC queue and a coroutine
  mini-task runtime.
- `refreshers/` — syntax and standard-library notes, including streams/
  filesystem/chrono/format and `std::expected`.
- `labs/` — POSIX, mmap, signals, IPC, build systems, SIMD and Windows labs.

## Checking

No global verifier or umbrella CMake: each practice is standalone.

```sh
cd "cpp/practices/001 --- raii_buffer"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```
