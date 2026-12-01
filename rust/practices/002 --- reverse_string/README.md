# 002 — Reverse a string

## Problem

Reverse a `&str` into a `String`. The trap is not the loop; it is that "a character" means
three different things in Rust — a byte, a Unicode scalar value, or a grapheme cluster — and
the answer is only correct with respect to one of them.

## Interface

```rust
reverse(s: &str) -> String    // reverses Unicode scalar values
```

## Why this design

1. **`chars()`, not `bytes()`.** Reversing bytes produces invalid UTF-8 for anything outside
   ASCII — the classic C interview answer is a memory-corruption bug in Rust terms, and it
   cannot even be expressed safely here because `String` validates on construction.
2. **`collect::<String>()`, not in-place swapping.** A `&str` cannot be reversed in place:
   UTF-8 is variable width, so the output has a different byte layout and needs a fresh
   buffer. Accepting the allocation is more honest than pretending the operation is O(1)
   space; the signature returns `String` so the cost is visible at the call site.
3. **Scalar values, and a test that pins what that means.** Reversing code points is the
   right default for an interview answer and the wrong thing for a UI: `"e" + combining acute`
   comes back with the accent in front of the letter, and a family emoji (several code points
   joined by ZWJ) comes back as a different picture. Doing better needs
   `unicode-segmentation` and grapheme clusters — a dependency, and a decision worth naming
   instead of hiding.

## Complexity

| | |
|---|---|
| time | O(n) over scalar values |
| space | O(n) for the new `String` (unavoidable: different byte layout) |
| allocation | one, grown by the iterator's size hint |

## What breaks

- **Bytes.** `s.as_bytes().iter().rev()` then `String::from_utf8` fails on `"á"`, and
  `from_utf8_unchecked` is undefined behaviour waiting for a code review.
- **Combining marks.** `"é"` written as `e + U+0301` reverses to `U+0301 + e`, which renders
  as a stray accent. Pinned in `combining_marks_reverse_the_wrong_way`.
- **Emoji sequences.** `"👩‍👩‍👧"` is joined by zero-width joiners; reversing the scalar
  values destroys the join and yields unrelated pictographs.
- **Assuming involution on bytes.** `reverse(&reverse(s)) == s` holds for scalar values (the
  property test asserts it) but would not hold for a byte-wise implementation.
- **Bidirectional text.** Reversal is not the same as RTL rendering; `"abc שלום"` needs the
  bidi algorithm, not a reverse.

## Follow-ups

1. **Grapheme-cluster reversal** with `unicode-segmentation`: `s.graphemes(true).rev()`, plus
   a test that `"👩‍👩‍👧"` survives intact.
2. **In-place reversal of a `&mut [char]`** for the byte-level version of the question.
3. **A `Reversed<'a>` iterator** that can be printed or compared without allocating at all.

## Drills

[`W02`](../../README.md#w02--str-string-cow-utf-8) in [§5](../../README.md#5-theory-drills).

## Provenance

The original compared the result against a second inline `chars().rev().collect()` inside
`println!` — an assertion that could only fail if the compiler were broken. Replaced with six
tests: ASCII, empty, single character, multi-byte, an involution property, and the combining
mark limitation written down rather than discovered later.
