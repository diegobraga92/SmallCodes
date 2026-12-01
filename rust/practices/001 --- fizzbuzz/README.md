# 001 — FizzBuzz

## Problem

Print 1..=100, replacing multiples of 3 with `Fizz`, multiples of 5 with `Buzz`, and
multiples of both with `FizzBuzz`. The question is not "can you loop"; it is whether your
answer is right *by construction* or right by luck.

## Interface

```rust
FizzBuzz::of(n: u32) -> FizzBuzz        // Number(n) | Word("Fizz" | "Buzz" | "FizzBuzz")
impl Display for FizzBuzz              // prints the number or the word, no allocation
```

The classification is separated from printing, so every rule can be asserted directly
instead of being parsed back out of stdout.

## Why this design

1. **One `match` on the pair `(n % 3, n % 5)`**, not two appending `if`s plus a sentinel.
   Accumulating `"Fizz"` then `"Buzz"` gets 15 right only because the concatenation happens
   to spell the right word, and it needs `res == ""` to decide whether to print the number —
   a sentinel that silently breaks the day a rule produces an empty word. Four arms, one
   per case, means `"FizzBuzz"` is written once and cannot be forgotten.
2. **An enum with a borrowed word, not a `String`.** Two thirds of the answers are one of
   three constants; returning `String` allocates for all 100 numbers and hides the fact that
   only the numeric case needs formatting. `Word(&'static str)` is two words, no heap, and
   `Display` writes straight into the formatter.
3. **`u32`, not `i32` or a string.** The spec is over positive integers, so the type says so
   and negative inputs become unrepresentable instead of being handled by accident
   (`-3 % 3 == 0` in Rust, which would quietly call `-3` a Fizz).

## Complexity

| | |
|---|---|
| `of(n)` | O(1) — two modulo operations |
| whole run | O(n) iterations, O(1) memory |
| printing | O(1) per number, zero heap allocations |

## What breaks

- **15 printed as `Fizz`.** The classic bug: `if n % 3 == 0 { "Fizz" } else if n % 5 == 0`
  — the first arm wins and `FizzBuzz` never appears. The `(0, 0)` arm is the fix.
- **The `""` sentinel.** "No rule fired" and "a rule fired but produced nothing" are
  indistinguishable; the enum splits them.
- **Zero.** `0` is divisible by both 3 and 5, so `of(0)` is `FizzBuzz`. The usual `1..=100`
  loop hides this; the test pins it so nobody "fixes" it later.
- **Allocation in a hot loop.** `format!` per number is 100 allocations per run — invisible
  in the interview, obvious in a profiler when the same loop logs millions of lines.

## Follow-ups

1. **Generalise the rules** to `&[(u32, &str)]` so 3/5/7 gives `FizzBuzzBazz`; then `105`
   must produce all three, which is the test that catches ordering assumptions.
2. **An `Iterator` implementation** (`FizzBuzz::iter()`) so the caller picks the range and
   can `take(n)` without materialising anything.
3. **No-allocation output** with `write!` into a stack buffer (or `heapless`), which is the
   version that survives being called from a `no_std` context.

## Drills

[`W01`](../../README.md#w01--scalars-shadowing-overflow) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original 19-line `main` built a `String` per number and compared it to `""` to decide
whether to print the index. It is now a classifying enum plus four tests, one of which checks
10 000 numbers against the rule definitions rather than against a hand-written list.
