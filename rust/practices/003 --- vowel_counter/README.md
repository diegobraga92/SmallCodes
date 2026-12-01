# 003 — Vowel counter

## Problem

Count the vowels in a string. The hard part is the definition, not the loop: which letters
count, and what "letter" means once the input is Unicode.

## Interface

```rust
count_vowels(s: &str) -> usize    // a, e, i, o, u in either ASCII case
```

## Why this design

1. **ASCII-only, stated instead of implied.** `é`, `ü`, `ø` and `å` are separate letters, not
   decorated versions of `e`, `u`, `o`, `a`. Counting them as vowels needs normalisation
   (`unicode-normalization`) *and* a locale decision — is `y` a vowel in Welsh? Folding them
   with `to_ascii_lowercase` silently answers "no", so the README and the doc comment say
   "ASCII" rather than leaving the caller to infer it from a failing test.
2. **`to_ascii_lowercase()` + `matches!`, not `contains("aeiou")`.** `contains` allocates a
   lowercased copy per character and matches *substrings* — it would count `"ae"` inside
   `"aether"` correctly by luck, but the types say the wrong thing. `matches!` compiles to a
   comparison chain the optimiser turns into a bitmask test.
3. **`usize` return, no `Result`.** Counting cannot fail; invalid input does not exist for
   `&str`, which is already valid UTF-8. The only "error" is a semantic one (what counts as a
   vowel) and that belongs in the docs, not in a `Result` every caller unwraps.

## Complexity

| | |
|---|---|
| time | O(n) scalar values, one pass |
| space | O(1) |

## What breaks

- **Upper case.** `"AEIOU"` returns 5 only because of the fold; drop
  `to_ascii_lowercase()` and it returns 0. Covered by the table test.
- **`y`.** Excluded by design: "rhythm" is 0. Every spec that includes `y` has to say so, and
  a test asserting 1 for "rhythm" is a spec bug, not an implementation bug.
- **Non-ASCII vowels.** `"café"` returns 1, not 2 — `é` is a different letter. The test
  asserts the 1 so the behaviour is visible rather than surprising.
- **Grapheme clusters.** Counting *characters* is not counting what the user sees; `"é"` as
  `e + U+0301` counts as one vowel (`e`) while the composed form counts as zero.
- **`to_lowercase()` vs `to_ascii_lowercase()`.** The Unicode version returns an iterator and
  can expand (`İ` → `i` + combining dot), which would make a per-character `matches!` wrong.

## Follow-ups

1. **Normalise then count** (`NFD`/`NFC`) with `unicode-normalization` so `"café"` is 2, and
   document which normal form the answer assumes.
2. **Return per-vowel counts** (`[u32; 5]` or a `struct`) — a histogram is the same pass and
   is what a real text-analysis caller wants.
3. **A `VowelCounter` iterator adapter** so the counting can be composed with other
   transforms instead of forcing a pass.

## Drills

[`W02`](../../README.md#w02--str-string-cow-utf-8) (UTF-8, `&str` vs `String`)
in [§5](../../README.md#5-theory-drills) covers the byte-vs-char question this item
turns on.

## Provenance

The original eleven-case `main` printed `PASS`/`FAIL` per case and never failed the build
when something was wrong — one of its comments ("uppercase not counted") was also wrong about
its own code. The cases became table-driven tests, the wrong comment became a correct
docstring, and the non-ASCII behaviour gained an explicit test.
