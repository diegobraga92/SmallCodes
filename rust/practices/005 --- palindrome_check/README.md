# 005 — Palindrome check

## Problem

Decide whether a string reads the same backwards, **ignoring everything that is not
alphanumeric and ignoring case** — `"A man, a plan, a canal: Panama"` is a palindrome, `""`
and `"!!!"` are too. The clause is where the work is: it turns a comparison into a filtered
comparison.

## Interface

```rust
is_palindrome(s: &str) -> bool
```

## Why this design

1. **Two cursors over one filtered view, stopping at the middle.** The original built two
   separate filtered iterators (running the predicate twice over the whole string) and
   `zip`ped them to exhaustion, comparing *every* pair twice — `(0, n-1)`, `(1, n-2)`, …,
   `(n-1, 0)`. This walks the same source from both ends and stops after `n / 2` comparisons.
2. **No `Vec<char>` collection.** Collecting is a legitimate alternative — one filter pass,
   then `chars == chars.rev()` — but it costs O(n) space for a question that can be answered
   in O(1). The trade is explicit: this version runs the filter predicate twice (`2n` calls)
   to avoid the allocation; the README says so rather than pretending one is free.
3. **ASCII case folding, documented.** `to_ascii_lowercase` maps `A`→`a` and nothing else.
   Unicode folding (`to_lowercase`) can expand one character into several (`İ` → `i` +
   combining dot), which would break a per-character comparison — that is a different
   algorithm, not a tweak, and the test pins the current behaviour so nobody "fixes" it by
   accident.

## Complexity

| | |
|---|---|
| time | O(n) — `n/2` comparisons, but `2n` filter evaluations (two cursors over the same source) |
| space | O(1) — no filtered copy, no `Vec<char>` |

A `Vec<char>` version is one filter pass plus `n` comparisons and O(n) space; for short
interview strings the difference is noise, for a 10 MB log line it is not.

## What breaks

- **Empty and all-punctuation input.** `""`, `"!"`, `"!!!"` have nothing to compare; the
  `len < 2` guard returns `true`. Removing that guard and indexing would panic.
- **A length mismatch.** Not reachable here (both cursors read the same filtered source), but
  any version that filters the two halves independently must compare lengths, or `zip` will
  silently accept a prefix.
- **Non-ASCII case.** `"Éé"` is rejected: `É` is not folded. Human-obvious, machine-false.
- **Combining marks.** `"e\u{301}"` is two characters; a reversed comparison treats the accent
  as its own character and the answer becomes meaningless.
- **`is_alphanumeric` is Unicode-wide.** It accepts `²`, `四` and `Ω`, which is usually what
  you want and is definitely what you must document.
- **Bidirectional text.** Palindromic *characters* are not the same as palindromic rendered
  text once RTL runs are involved.

## Follow-ups

1. **Collect to `Vec<char>`** if you also need indices (e.g. "which position breaks it?"),
   paying O(n) space for the extra capability.
2. **Unicode case folding and diacritic stripping** (`to_lowercase` + NFD) so `"Éé"` passes,
   with tests for characters that expand under folding.
3. **`is_palindrome_iter`** over any `Iterator<Item = char>` so bytes, `String`s and streams
   share the logic.

## Drills

[`W02`](../../README.md#w02--str-string-cow-utf-8) (UTF-8, `&str` vs `String`)
in [§5](../../README.md#5-theory-drills); the complexity comparison above is
`D01`-shaped.

## Provenance

The original built sixteen cases inline, printed each result and `assert_eq!`d inside `main`.
It also did double the necessary work. The cases became six named tests — including the
`"Éé"` limitation and multi-byte characters — and the implementation now stops at the middle.
