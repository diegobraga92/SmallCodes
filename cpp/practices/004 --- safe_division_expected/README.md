# 004 — Safe division with `std::expected`

## Problem

Divide two `int`s and report *both* ways it can fail — zero denominator and `INT_MIN / -1` —
without an exception, a sentinel value, or an out-parameter. Then compose two such operations
into a pipeline in which the first failure short-circuits the rest.

## Interface

```cpp
enum class DivError { DivideByZero, Overflow };

[[nodiscard]] constexpr std::expected<int, DivError> divide(int, int) noexcept;
[[nodiscard]] std::expected<int, DivError> multiply(int, int) noexcept;
[[nodiscard]] std::expected<int, DivError> scale_quotient(int, int, int);  // (a / b) * c
[[nodiscard]] constexpr std::string_view describe(DivError) noexcept;
```

## Why this design

1. **`expected` over `optional`.** `std::optional<int>` says "no value" and throws away the
   reason; the caller cannot tell a zero denominator from an overflow and so cannot react
   differently. One enum variant per failure mode costs 4 bytes.
2. **No sentinel.** Returning `-1` on error collides with the legal quotient `-1 / 1`; the
   test `divide(0, 5).value() == 0` pins the same point for `0`. `expected` makes the error
   unrepresentable as a value.
3. **Checked before dividing.** `INT_MIN / -1` is undefined behaviour in C++, not a trap a
   sanitizer explains readably. The pair is detected first, and `multiply` uses
   `__builtin_mul_overflow` rather than a hand-written sign analysis — the sign combinations
   are exactly where manual checks get a branch wrong.
4. **Composition without branches.** `divide(a, b).and_then(multiply_by_c)` runs the second
   step only on success, so `scale_quotient` contains no error handling at all. The tests
   distinguish the two failure orders: a zero denominator keeps `DivideByZero` (the multiply
   never ran), while a successful division followed by an overflowing multiply reports
   `Overflow`.
5. **`noexcept` and `constexpr`.** Nothing here allocates or throws, so the whole API is
   usable in constant evaluation and in `noexcept` contexts.

## Complexity

| | |
|---|---|
| `divide`, `multiply` | O(1) time, O(1) space (`sizeof` ≤ 2 × `int`) |
| `scale_quotient` | O(1), two checked operations |
| error description | O(1), string literal |

## What breaks

- **`std::expected` is not trivially copyable** (libstdc++ stores value and error in a union
  with a discriminator), so `is_trivially_copyable_v` is false even for `int` payloads — the
  first version of this item asserted it and failed to compile.
- **`expected<void, E>`** — operations with no result — is not covered here.
- **No `or_else`/`and_then` error recovery demo.** The item shows the happy path plus
  short-circuiting; recovering from an error (retry with a different denominator) is left as
  an exercise.
- **Only `int`.** The overflow check is `INT_MIN`-specific; a generic version needs
  `std::numeric_limits<T>::min()` and the same `-1` special case.

## Drills

[`S02`](../../README.md#s02--variant--optional-calculator),
[`S11`](../../README.md#s11--optional--variant--any-triage) in
[§5](../../README.md#5-theory-drills).

## Provenance

From `refreshers/24_exceptions.cpp`, which demonstrated exceptions by throwing on divide-by-
zero. The value-based version keeps the arithmetic and the two failure modes, drops the
exception, and adds the monadic pipeline. Seven tests.
