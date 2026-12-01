# 017 — `std::string_view` pitfalls

## Problem

Pass text around without copying it, and do not corrupt memory doing so. `string_view` is a
pointer and a length — nothing more — and every bug in this item follows from forgetting that:
it does not own its bytes, it does not end in `'\0'`, and its lifetime is somebody else's
promise.

## Interface

```cpp
std::string_view trim(std::string_view text);                    // a slice, no copy
std::vector<std::string_view> split(std::string_view text, char separator);  // views alias
std::optional<int> parse_int(std::string_view text);             // from_chars, no NUL needed
std::string_view extension(std::string_view path);               // a slice, no copy

class FieldStore {                                               // owns its keys
    void set(std::string key, int value);
    std::optional<int> get(std::string_view key) const;          // no allocation on lookup
    std::size_t size() const noexcept;
};
```

## Why this design

**Views in, views out, and the caller owns the buffer.** Every helper returns `string_view` into
its argument, which is safe because the argument outlives the call. `split` allocates a vector of
views, never strings: `source.size() - trimmed.size() == 5` in the trim test is the direct
evidence that nothing was copied.

**The tests prove aliasing instead of asserting it.** `test_a_view_does_not_own_the_bytes` writes
through the owner and observes the change through the view; `test_split_aliases_and_keeps_empty_fields`
mutates the buffer after splitting and sees the field change. A copy would pass every equality
check and fail these.

**Non-termination is demonstrated on purpose.** For a `"234"` view into `"12345"`,
`data()[size()] == '5'` — the next original character. That is why `parse_int` uses
`std::from_chars(first, last)`, which needs no terminator and reports where it stopped, instead of
`std::atoi(view.data())`, which would read past the view and return 234 only by luck.

**`from_chars` does not skip whitespace, and the test says so.** `parse_int(" 42")` is a
rejection; `parse_int(trim(" 42 "))` is 42. This is a deliberate difference from `atoi`/`strtol`,
and it is exactly the kind of contract a `string_view` API has to state.

**`FieldStore` owns its keys but borrows at the door.** A stored key must own its bytes, so the
map is `std::map<std::string, int, std::less<>>`. The transparent comparator is what lets
`get(std::string_view)` compare directly against the stored `std::string` — with the default
`std::less<std::string>` the same call would materialise a temporary `std::string` per lookup.

**`extension` decides the ambiguous cases out loud.** A dot in a directory is not an extension, a
trailing dot is not an extension, and a leading dot is a hidden name rather than an extension.
None of those choices is universal; all of them are tests.

## Complexity

| operation | time | space |
|---|---|---|
| `trim` | O(1) amortised (four `find_*_of` scans) | O(1) |
| `split` | O(n) into `f` fields | O(f) for the vector; **no** character copies |
| `parse_int` | O(n) | O(1) |
| `extension` | O(n) (two reverse scans) | O(1) |
| `FieldStore::get` | O(log n) comparisons | **no** temporary `std::string` |

Copying a `std::string` per field is the baseline this replaces: for a line split into 20 fields,

## What breaks

* **A view of a temporary.** `const std::string_view v = std::string("temp");` compiles, and
  the bytes are freed at the end of the full expression. ASan reports heap-use-after-free on the
  first read; without a sanitizer it usually reads plausible garbage. This is why the helpers
  here take views but never *return* a view of a local.
* **A view captured before a reallocation.** `std::string_view v = s; s += "more";` — if the
  growth reallocated, `v.data()` dangles. The test mutates in place with `replace` for exactly
  this reason: it proves aliasing without invoking UB.
* **Passing `view.data()` to a C API.** `atoi`, `strlen`, `printf("%s")` all assume `'\0'`;
  for a view into the middle of a buffer they read the rest of it. `data()[size()] == '5'` in
  `test_a_view_is_not_nul_terminated` is the measured proof.
* **`std::less<std::string>` instead of `std::less<>`.** The lookup still compiles and returns
  the right answer — by building a temporary `std::string` for every `get`. Correctness is
  unchanged, the allocation is invisible, and only the container's comparator type shows it.
* **Two off-by-one expectations in this item's own tests.** The first run failed on
  `data()[size()] == '4'` (it is `'5'`) and on a whitespace count of 6 (it is 5):
  both were mis-counted by hand, and both were caught because the assertions were exact rather
  than "contains the right digits somewhere".
* **`parse_int` on an untrimmed field.** `" 42"` is a rejection, not 42. Code migrated from
  `atoi` silently starts failing on padded input, which is why the whitespace test is explicit.
* **`split` expecting the views to survive the buffer.** `split` on a temporary
  (`split(std::string("a,b"), ',')`) returns views into freed memory as soon as the statement
  ends. The signature cannot prevent it; the documentation has to, and does.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — put the lifetime rule into the type
system: write a wrapper that ties a view to its owner's lifetime (`struct Borrowed { std::string
owner; std::string_view view; }`) and show which bugs it prevents and which it only makes harder
to write. * [`S05`](../../README.md#s05--string_view-tokenizer) — extend `FieldStore` to parse
`key=value` lines into fields using `split` + `parse_int`, then measure allocations by
overriding `operator new`. * Rewrite `trim`/`split` for UTF-8 and explain why byte-wise trimming
is still correct for ASCII-only separators but not for whitespace in general.

## Provenance

No seed snippet existed for this one — the ladder reserved the number as `action = "new"`, and the
refresher it would have come from (`refreshers/08_containers.cpp`) only demonstrates `string_view`
as a parameter type. Ladder: `017`, tier T1, drills `S05`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

`split` moves zero characters, and `FieldStore::get` allocates nothing at all.
