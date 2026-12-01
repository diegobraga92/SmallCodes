# 016 — STL-compatible custom iterator

## Problem

`cpp/examples/file_int_iter.cpp` asks for an iterator over the integers of a text file, one per
line, with a strict line grammar:

* one or more digits, no leading zeros unless the value is zero;
* an optional `+`/`-` sign;
* magnitude at most 1 000 000 000;
* optional blanks before and after;
* every other line is **discarded** — `2u1`, `23.9`, `#12`, `00`, `++1`, `2000000000`.

The seed implements that iterator with `operator*`, a prefix `operator++` and `operator!=`. This
item keeps the grammar and rebuilds the iterator so that it is an iterator in the sense the standard
library means: `std::input_iterator`, a `std::sentinel_for` end, and a `std::ranges::input_range`.

## Interface

```cpp
inline constexpr int kMaxMagnitude = 1'000'000'000;

bool parse_int_line(std::string_view line, int& out) noexcept;   // the grammar, on its own

class IntReader {
public:
    explicit IntReader(std::istream& in) noexcept;

    struct ArrowProxy { int value; const int* operator->() const noexcept; };

    class iterator {
    public:
        using value_type        = int;
        using difference_type   = std::ptrdiff_t;
        using iterator_concept  = std::input_iterator_tag;
        using iterator_category = std::input_iterator_tag;
        using pointer           = const int*;
        using reference         = int;

        iterator() noexcept = default;                 // past-the-end
        explicit iterator(std::istream& in);
        int operator*() const noexcept;
        ArrowProxy operator->() const noexcept;
        iterator& operator++();
        void operator++(int);
        bool at_end() const noexcept;
    };

    struct sentinel {};
    iterator begin();
    sentinel end() const noexcept;
};

bool operator==(const iterator&, sentinel) noexcept;
bool operator==(sentinel, const iterator&) noexcept;
```

Four `static_assert`s sit next to the class and are the real interface:

```cpp
static_assert(std::input_iterator<IntReader::iterator>);
static_assert(std::sentinel_for<IntReader::sentinel, IntReader::iterator>);
static_assert(std::ranges::input_range<IntReader>);
static_assert(!std::forward_iterator<IntReader::iterator>);
```

## Why this design

**The grammar is factored out of the iterator.** `parse_int_line` is a pure
`string_view → optional<int>` function, so it is tested with a 25-row table instead of through a
stream: 24 of the 25 assertions in that table would otherwise need an `istringstream` and a `++`.

**A sentinel instead of a second iterator.** The seed's `end()` returned an iterator with a null
`istream*`, which means every `iterator` can be in an "I am actually the end" state that `*it` and
`++it` must keep testing. A distinct empty `sentinel` type makes that state unrepresentable in
`iterator` and satisfies `std::sentinel_for`, which is what `std::ranges::distance`, `copy`, `max`
and `count_if` need. It is also why the tests would break loudly if `at_end()` were dropped.

**`default_initializable` is part of the contract.** `std::input_iterator` requires it, and the
default-constructed value must be past-the-end — that is what lets `end()` be spelled
`return {};`. A defaulted constructor plus `in_ = nullptr` gives both properties for free.

**`reference` is a value, `operator->` is a proxy.** Reading a stream yields a prvalue; returning a
`const int&` to the cached member would be a dangling reference as soon as the iterator advances.
The cost is that `it->` cannot exist without a proxy object — the standard's own `istream_iterator`
has the same shape and for the same reason.

**Post-increment returns `void` on purpose.** Returning `iterator` would claim multipass, and this
iterator cannot be multipass: two copies share one stream. The `static_assert` that it is *not* a
`forward_iterator` is the documentation, and `test_single_pass_copies_share_the_stream` is the
proof — advancing a copy makes the original skip an element.

**The read-ahead happens on `++`, not on `*`.** Parsing in `operator*` would mean the iterator is
either not-ready or parsed, another state to carry; reading ahead on construction and increment
keeps `*it` a single load and makes `begin()` and `end()` the only two states.

**`skip_to_next_valid` sets `in_ = nullptr` on EOF.** This is what makes `it == end()` O(1) and
idempotent instead of requiring a stream-state query per comparison — and it means an iterator that
ran off the end compares equal to every other exhausted iterator.

**The parser is `string_view`-based and casts to `unsigned char`.** `std::isspace(line[i])` with a
`char` above 0x7f is undefined behaviour; the seed called `isspace` on a plain `char`. This item
keeps the byte-safe form in `detail::is_space` so the pitfall cannot come back.

## Complexity

| operation | time | notes |
|---|---|---|
| `parse_int_line` | O(len) | early return on the first invalid byte; no allocation |
| `++it` | O(1) amortised over the input, O(total bytes) for the whole range | only invalid lines make it walk more than one line |
| `*it` / `it->` | O(1) | value already cached |
| `it == end` | O(1) | pointer comparison, no stream query |
| `ranges::distance` | O(n) | single pass, no `sized_range` claim |
| `ranges::to<std::vector>()` | O(n) time, O(n) memory | one allocation per growth step, not `reserve`d |

Memory is O(longest line) — `std::getline` into one reused `std::string`, whose capacity grows to
the longest line seen and stays there. Nothing accumulates, which is the point of a stream iterator:
a 10 GB file costs the same as a 10 KB one.

## What breaks

* **Missing traits.** Delete `difference_type` and `std::ranges::distance` fails with a concept
  diagnostic pointing at the *call site*, several hundred lines away from the class. The error never
  mentions the missing typedef; it says `input_range<IntReader>` is not satisfied.
* **`reference` as `const int&`.** Compiles, tests pass, and dangles the moment the iterator
  advances — the returned reference is into the iterator's cached member, which `++` overwrites.
  ASan reports a stack-use-after-scope only if the caller keeps the reference across an increment.
* **Returning `iterator` from post-increment.** Silently claims multipass. `std::forward_iterator`
  then *is* satisfied and generic code becomes free to save a copy of the iterator and re-read the
  input — which consumes the stream twice.
* **A second iterator as `end()`.** Every comparison costs a null check on the stream pointer, and
  `int` positions get compared as "is this the end" in subtle ways. The seed's `operator!=`
  compared two `bool atEnd_` flags, so `it != some_other_iterator` was true for two iterators at
  different positions *and* false for an exhausted one — the "iterator identity" the loop needed
  was never actually checked.
* **`std::views::istream<int>` as a drop-in.** It reads with `operator>>`, so `2u1` yields `2` and
  leaves `u1` in the buffer, which then fails the next extraction and ends the range. On the test
  corpus it produces `{2}` where the task requires `{-42}`: the library view *stops* at garbage,
  the task says *skip* it.
* **`isspace` on a plain `char`.** Undefined behaviour for bytes ≥ 0x80 (and the reason a UTF-8
  BOM turns a valid line into a crash on some platforms). Always cast to `unsigned char` first.
* **`std::vector<int> v(reader.begin(), reader.end())`.** Does not compile: the C++03 pair
  constructor requires both ends to be the same type, and a sentinel is a different type by
  definition. Use `std::ranges::to<std::vector<int>>(reader)`, or `views::common` to force iterators
  — both are one line, and both are worth knowing before a template error teaches them.
* **Reading a stream twice.** `IntReader` owns nothing: a second `begin()` on the same stream
  continues where the first left off. Construct a new reader (or rewind with `seekg`) if the input
  must be traversed again; the seed made the same assumption, undocumented.
* **Overflow in a hand-rolled parse.** Accumulating digits into `int` without a bound check is UB at
  `2147483648`; accumulating into `long long` without a bound is fine until 19 digits. Bailing at
  `magnitude > kMaxMagnitude` keeps the accumulator below 10^10 for any input length, including a
  line of 10 000 digits.

## Drills

* [`S06`](../../README.md#s06--iterators-and-iterator-categories) — build the same reader as a
*forward* iterator (buffered: read the whole stream into a `vector<int>` first) and watch
`std::sort`/`ranges::sort` accept it; then delete the trait block and capture both error
messages. The contrast with the single-pass version here is the whole lesson: same output,
different category, different allowed algorithms. * Delete the four `static_assert`s and add
them back one at a time; after each, note which library algorithm starts to compile.
`ranges::distance` needs the sentinel, `ranges::max` needs `indirectly_readable`,
`views::istream`-style piping needs `input_range`. * Replace `std::getline` with a
byte-at-a-time `streambuf` scan and measure the difference on a 100 MB file. `getline` plus
`string_view` parsing is usually faster than a per-character loop because it moves whole blocks;
the point is to have the number, not the opinion. * Feed the reader a 10 000-digit line and
confirm the magnitude bail keeps the accumulator sound (ASan + UBSan, no `-fwrapv`), then remove
the bail and watch UBSan report the signed overflow.

## Provenance

From `examples/file_int_iter.cpp`: the original parsed the same grammar but exposed only
`operator*`, a prefix `operator++` and a `bool`-flagged `operator!=`, so it worked in a `for` loop
and nowhere else. It also called `isspace` on a plain `char` and put the "am I done" state in the
iterator instead of in a sentinel. Now: `parse_int_line` tested by a 25-case table, a C++20
`std::input_iterator` with the full trait block, a real sentinel, `operator->` via a proxy, four
`static_assert`s and eight test groups — including one that pins the difference from
`std::views::istream<int>`.
Ladder: `016`, tier T1, drills `S06`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).

