# 007 — Fibonacci

## Problem

Return the nth Fibonacci number. The question is really "which implementation, and what does
each one cost" — naive recursion is O(2ⁿ), memoisation is O(n) time with O(n) space, an
iterative loop is O(n) time with O(1) space, and fast doubling is O(log n).

## Interface

```rust
fib(n: u64) -> u64        // iterative: O(n) time, O(1) space
fib_memo(n: usize) -> u64 // memoised recursion: O(n) time, O(n) space + O(n) stack
```

## Why this design

1. **`u64`, not `i32`.** The original returned `i32` and overflowed at `fib(47)` —
   `2 971 215 073` does not fit. `u64` moves the ceiling to `fib(93)`
   (`12 200 160 415 121 876 738`) and the doc comment states the ceiling instead of leaving it
   to be discovered in production. Saturating or `Result`-returning variants are follow-ups,
   not defaults: an interview answer should be fast in the common range and honest at the edge.
2. **Iterative as *the* answer; memoised recursion kept beside it.** Memoisation is what most
   candidates reach for, and it is worth having in the file because it is the step that turns
   O(2ⁿ) into O(n). But it pays O(n) memory and O(n) stack for the same O(n) time, so the
   default has to be the two-variable loop. The README says which is which instead of
   pretending they are interchangeable.
3. **The loop is `1..n` and returns `curr`, and that is not style.** With `for _ in 0..n` the
   last iteration computes `fib(n + 1)` only to discard it — and for `n == 93` that sum is
   `fib(94)`, which leaves `u64` and panics. The test caught this; the bound is now exactly
   the number of additions needed.

## Complexity

| implementation | time | space |
|---|---|---|
| naive recursion | O(2ⁿ) | O(n) stack |
| `fib_memo` | O(n) | O(n) memo + O(n) stack |
| `fib` | O(n) | O(1) |
| fast doubling *(follow-up)* | O(log n) | O(log n) stack or O(1) |

## What breaks

- **Overflow at the top.** `fib(93)` fits `u64`, `fib(94)` does not. In a debug build the add
  panics; in release it wraps silently to a wrong answer — which is worse.
- **`usize` vs `u64`.** `fib_memo` indexes a `Vec`, so it takes `usize`; on a 32-bit target
  that caps it far below 93. The two signatures differ for a real reason.
- **Stack depth.** `fib_memo(1_000_000)` recurses a million frames and overflows the stack
  even though the memo makes the *time* linear. Iteration is the only version that scales.
- **No memo, same signature.** Deleting the `memo[n] = Some(value)` line (or moving it before
  the recursive calls) restores O(2ⁿ) with no visible change at small `n`.
- **Negative input.** Not representable (`u64`/`usize`); the original mapped `n <= 0` to `0`,
  which quietly answered a question the type system can now refuse.

## Follow-ups

1. **Fast doubling** — `F(2k) = F(k)·(2F(k+1) − F(k))` — for O(log n), with a test that it
   agrees with `fib` for every `n` up to 90.
2. **`checked_add` / `Result<u64, Overflow>`** so the ceiling is a value, not a panic.
3. **An infinite `Iterator<Item = u64>`** (`0, 1, 1, 2, …`) for `.take(n)` callers, which is
   also the cleanest way to test the sequence.
4. **Matrix exponentiation** as the same O(log n) idea in linear-algebra clothing — useful
   because it generalises to other linear recurrences.

## Drills

[`W01`](../../README.md#w01--scalars-shadowing-overflow) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original memoised an `i32` against a `HashMap<i32, i32>`, printed twelve
`fib(n) = … (expected …)` lines and asserted nothing — so the overflow at 47 was invisible and
the memo's effectiveness was assumed rather than tested. It is now two implementations with
matching signatures, four tests (including `fib(93)` exactly and agreement across 0..=90), and
the loop bound fixed to stop the off-by-one overflow that the first version of the test found.
