# 016 — Signal handling and timeouts

**Time:** 40 min · **Topics:** signals, sigaction, signal masks, pending signals

## Problem

Implement `ladder::SignalCounter` and signal-mask helpers using POSIX signals.

- The constructor installs a handler with `sigaction` and a `siginfo`-free
  `sig_atomic_t` counter; the destructor restores the previous action.
- `block_signal` blocks one signal with `sigprocmask(SIG_BLOCK)` and returns
  the previous mask; `restore_mask` restores it.
- Tests must show: a blocked `raise()` stays pending until unblocked,
  `sigtimedwait` can consume a pending signal without invoking the handler, and
  raising while unblocked invokes the handler.
- A zero-timeout `sigtimedwait` with nothing pending fails with `EAGAIN`.

## Follow-ups

- Why is `volatile sig_atomic_t` used for the handler counter instead of `int`?
- What does `SA_RESTART` change about interrupted syscalls?
- How would you implement a timeout for a blocking `read` with `alarm`/`SIGALRM`
  or `timer_create`, and what are the pitfalls of `longjmp` out of a handler?

## Deliverable

Implement the signal APIs in `main.cpp`; the complete self-checking reference is in `solution/main.cpp`, then:

```sh
cd "cpp/practices/016 --- signal_timeout"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/signal_timeout
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
