# 033 — Simple logger

## Problem

A logger with levels. The original had the levels — defined, ordered, formatted — and printed
every message regardless. So the item is really two questions: what does a level *do*, and how do
you test something whose only output is stdout?

## Interface

```rust
LogLevel::{Error, Warning, Log, Verbose}    // Ord: Error < Warning < Log < Verbose
Logger::new(max: LogLevel)                  // stdout
Logger::with_writer(max, writer: impl Write + Send + 'static)
.max_level() -> LogLevel
.enabled(level) -> bool
.log(level, message: impl Display)
```

## Why this design

1. **A maximum level, so the level means something.** `enabled` is `level <= max` — the `Ord`
   derive *is* the filter order, which is why `Error < Warning < Log < Verbose` is declared
   rather than three hand-written comparisons. Without a threshold the enum is decoration.
2. **A pluggable sink.** A logger hard-wired to `println!` can only be tested by capturing the
   harness's own stdout, which is why the original's "tests" asserted nothing. `with_writer`
   takes any `Write + Send`, so the tests read back exactly what was written — including a
   multi-thread test that checks no line was torn.
3. **A mutex around the sink, not around the logger.** The lock covers the whole `writeln!`, so
   concurrent writes cannot interleave halves of two lines. `println!` happens to do the same for
   stdout; a `Vec<u8>` or a `File` does not.
4. **`impl Display` for the message, and `format_args!` at the call site.** The message is
   formatted inside the lock, into the sink, with no intermediate `String` — and
   `logger.log(LogLevel::Log, format_args!("n = {}", n))` costs nothing when filtered out,
   provided the call is guarded by `enabled` when building it is expensive.

## Complexity

| | |
|---|---|
| `log` | O(len(message)) plus one mutex acquire |
| `enabled` | O(1) |
| space | O(1) — no allocation for the formatted message |

## What breaks

- **Writing to a closed or full sink.** The `io::Result` is dropped deliberately: a logger cannot
  fail the caller's request, and there is nothing a call site could do. Production loggers count
  the drops and expose them as a metric.
- **Buffering.** A `File`/pipe sink is block-buffered, so a crash loses the tail; `flush` is the
  caller's job, and stdout when piped has the same problem.
- **A poisoned sink mutex.** Handled with `into_inner`, so one panicking writer does not disable
  logging for the process.
- **A panic while holding the lock.** The sink may contain a half-written line; nothing here can
  repair that.
- **No timestamps, thread ids or module paths.** Real log output needs them; adding them is a
  one-line change to the format string and a decision about the clock (`Instant` cannot be
  printed, `SystemTime` can).
- **Levels are compile-time fixed.** There is no per-module filter (`RUST_LOG`-style), which is
  what a real system needs next.
- **`stdout` is line-buffered on a TTY and block-buffered when piped**, so the same program can
  look instantaneous interactively and lag in a pipeline.

## Follow-ups

1. **A `log!`-style macro** that takes `enabled` into account before evaluating its arguments, so
   an expensive message is only built when it will be printed.
2. **Per-target filtering** (`target: &str` plus a `HashMap<String, LogLevel>`) and env-var
   configuration, mirroring `env_logger`.
3. **Structured output** (JSON lines) with fields instead of a formatted string, which is what
   log aggregators actually consume.
4. **A `tracing`-style span layer** once the item grows past one file: spans answer "which
   request logged this", which a flat level filter cannot.

## Drills

[`S01`](../../README.md#s01--newtype-display-fromstr) (a small utility with
`Display` and a named error type) in [§5](../../README.md#5-theory-drills).

## Provenance

The original was 95 lines of `main` with five "test" sections; two of them only printed, and the
level was never compared against anything. It is now an injectable-sink logger with a real
threshold, and five tests that read the sink back: ordering, display names, exact formatting,
filtering, and 400 concurrent lines with no interleaving.
