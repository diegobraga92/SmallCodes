# 006 — Prime check

## Problem

Decide whether a number is prime, fast enough that the interviewer stops at "how would you
make it faster". The classic answer checks divisibility up to √n; the interesting part is
*how you compute that bound*.

## Interface

```rust
is_prime(n: u32) -> bool
```

## Why this design

1. **Compare squares, never take a square root.** The original looped to `(n as f32).sqrt()
   as i32`. Two bugs live there: `f32` has 24 bits of mantissa, so it cannot round √n
   correctly near `i32::MAX` (the bound can come out one low, and a composite slips through);
   and `as i32` truncates, which does the same thing deliberately. `u64::from(k) * u64::from(k)
   <= u64::from(n)` is exact for every `u32` and needs no floating point at all.
2. **`u32`, not `i32`.** Negatives are not prime by definition, so the type makes them
   unrepresentable instead of answering `false` for input the spec never meant to allow.
3. **A `6k ± 1` wheel instead of testing every odd number.** After excluding 2 and 3, every
   prime is adjacent to a multiple of six, so the loop visits 5, 7, 11, 13, … and skips a
   third of the candidates. The cost is two extra lines and the obligation to handle 2 and 3
   *before* the wheel — which is exactly the kind of detail worth explaining out loud.

## Complexity

| | |
|---|---|
| time | O(√n): about `√n / 3` modulo operations with the wheel, `√n / 2` without it |
| space | O(1) |

## What breaks

- **`n < 2`.** `0` and `1` are not prime; a loop starting at 2 returns `true` for both.
- **Even numbers and multiples of three.** Handled up front, because the wheel assumes they
  are already excluded — forget that and `2` and `3` are reported composite.
- **Overflow in the bound.** `k * k` overflows an `i32` above `k = 46340`, panicking in debug
  builds. `u64` arithmetic removes the case entirely.
- **Floating-point rounding at the top of the range.** `2_147_483_647` (a Mersenne prime) is
  the test that catches an `f32` bound that is off by one.
- **Squares and near-misses.** `49`, `9409`, `97²`, `65521²` must all be rejected; they are
  the values a wheel implementation is most likely to skip.
- **Many queries.** This is O(√n) *per call*; for "all primes below N" a sieve is
  asymptotically better and a trial division per number is the wrong shape.

## Follow-ups

1. **A sieve of Eratosthenes** for batch queries — O(n log log n) for the whole range instead
   of O(n√n).
2. **Miller–Rabin** for numbers beyond `u64`, where trial division stops being viable and
   probabilism enters the answer.
3. **Factorisation, not just primality**, returning the smallest factor so `is_prime` becomes
   `factor(n).is_none()`.
4. **A wider wheel** (`30k ± {1, 7, 11, 13, 17, 19, 23, 29}`) for another ~20% off the loop,
   and a benchmark showing it is worth the readability cost — or not.

## Drills

[`W01`](../../README.md#w01--scalars-shadowing-overflow) (overflow, `wrapping_*` vs
`checked_*`) in [§5](../../README.md#5-theory-drills).

## Provenance

The original was twenty lines with an `f32` sqrt bound and `i32` input, verified by printing
`{:>4} → {}` for nineteen numbers with no assertions — so both bugs were invisible. It now
takes `u32`, tests squares in `u64`, and has four tests including the Mersenne prime at the
top of the range and the largest prime below 2³².
