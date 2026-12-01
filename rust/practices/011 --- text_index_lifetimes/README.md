# 011 — Text index with lifetimes

## Problem

Build a small search index over a borrowed string. The point is not `find` — it is the
lifetime on the return type: results are slices of the *source text*, so they must outlive the
index object that produced them.

## Interface

```rust
TextFinder::new(text: &'a str) -> Self
.text()                        -> &'a str
.find_first(keyword: &str)     -> Option<&'a str>
.find_many(keyword: &str)      -> Vec<&'a str>
```

## Why this design

1. **`&'a str`, not an elided `&str`.** With an elided lifetime the result would be tied to
   `&self`, so a match could not outlive the finder — a pointless restriction, since the match
   points into `text`, not into the finder. Writing `'a` explicitly is the whole item: it tells
   the compiler (and the reader) that the borrow is of the text.
2. **Borrow the text, do not own it.** `TextFinder<'a> { text: &'a str }` costs nothing to
   construct and cannot be invalidated by the finder, at the price that the finder cannot
   outlive the text. The alternative, `struct TextFinder { text: String }`, is self-contained
   but copies the input — for an index over a 100 MB corpus that is the wrong default.
3. **`match_indices`, not a hand-rolled scan.** It is non-overlapping and O(n) total. The
   overlapping variant — `char_indices().filter(|(i, _)| text[*i..].starts_with(keyword))` —
   is O(n·m) worst case and allocates a slice-check per position; it is the right answer only
   when the spec says "overlapping".

## Complexity

| | |
|---|---|
| `new`, `text` | O(1) |
| `find_first` | O(n) typical (std uses a two-way search), O(n·m) worst case |
| `find_many` | O(n) total, plus O(k) for the result vector |
| space | O(1) besides the results — every match is a slice, not a copy |

## What breaks

- **Overlapping matches.** `"aaaa"` contains `"aa"` twice under `match_indices`, three times if
  you allow overlap. The test pins the non-overlapping answer so the difference is explicit.
- **Empty keyword.** `find("")` is `Some(0)`, so `find_first("")` returns `Some("")` — a
  match of length zero. Callers that treat `Some` as "found something useful" need a guard.
- **Byte offsets vs characters.** `find` returns a byte offset, and slicing uses it directly.
  That is sound *because* the match starts and ends on character boundaries — but it is why the
  offsets cannot be handed to code that assumes they are character indices.
- **Case and accents.** `"Café"` does not match `"café"`. Case-insensitive search needs either
  a lowercased copy (allocation, and then matches point into the copy, not the source) or a
  `char`-wise comparison loop.
- **Mutating the text while results are alive.** Impossible: the immutable borrow of `text`
  held by any match prevents it. That is a feature, and it is why the API returns slices rather
  than offsets.

## Follow-ups

1. **Return offsets instead of slices** (`Range<usize>`) for an index that must be serialised
   or stored, accepting that the caller then has to re-slice and can get the boundaries wrong.
2. **An iterator, not a `Vec`** — `find_many` returning `impl Iterator<Item = &'a str> + 'a` so
   a caller that only needs the first three matches does not pay for the rest.
3. **Multiple keywords at once** (Aho–Corasick / a trie) for the "highlight all terms" case,
   where repeated `find_many` calls are O(k·n).
4. **Unicode-aware, case-folded search** with a documented trade-off between matching the
   source and matching a normalised copy.

## Drills

[`W05`](../../README.md#w05--lifetimes-elision-and-a-borrowing-struct) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original had no tests and proved its lifetime claim with two `assert_eq!`s inside `main`
after an explicit `drop(finder)`. That instinct was right; it is now a named test
(`matches_outlive_the_finder`) plus six others covering overlap, empty keyword, Unicode and
missing matches.
