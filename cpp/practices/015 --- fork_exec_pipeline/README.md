# 015 — fork/exec pipeline

**Time:** 50 min · **Topics:** processes, pipes, dup2, execvp, waitpid

## Problem

Implement `ladder::run_filter(input, argv)` that runs an external command with
its stdin/stdout connected to pipes, writes `input` to the child, and returns
everything the child writes to stdout.

- Create two pipes, `fork()`, and in the child `dup2` the pipe ends onto
  `STDIN_FILENO` / `STDOUT_FILENO`, close the unused descriptors, then `execvp`.
- If `execvp` fails, exit immediately with `_exit(127)` — never return into
  parent code after a fork.
- The parent closes the child's ends, writes all input, closes the write end so
  the child sees EOF, reads until EOF, and then `waitpid`s (retrying on `EINTR`).
- Non-zero child exit status is reported as `std::runtime_error`.

## Follow-ups

- Why can writing a large input deadlock if you do not read concurrently? Sketch
  a `poll`-based fix.
- What happens to the pipe ends in the child if `execvp` succeeds, and why must
  you close the unused ends in the parent?
- Where would you check `WIFSIGNALED` in a more complete implementation?

## Deliverable

Implement `run_filter` in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`) (it uses `/usr/bin/tr`),
then:

```sh
cd "cpp/practices/015 --- fork_exec_pipeline"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/fork_exec_pipeline
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
