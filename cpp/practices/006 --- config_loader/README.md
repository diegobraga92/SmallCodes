# 006 — Config loader

## Problem

Parse `key = value` text: ignore blanks and comments, trim, let later assignments override
earlier ones, strip optional quotes, and report malformed lines *with their line numbers*
while still parsing the rest. Then hand out typed values (`int`, `bool`) without throwing.

## Interface

```cpp
struct Issue { std::size_t line; std::string message; };            // 1-based line

class Config {
    static Config parse(std::string_view text, std::vector<Issue>* issues = nullptr);

    [[nodiscard]] bool contains(std::string_view key) const;
    [[nodiscard]] std::optional<std::string_view> get(std::string_view key) const;
    [[nodiscard]] std::string_view get_or(std::string_view, std::string_view fallback) const;
    [[nodiscard]] std::optional<std::int64_t> get_int(std::string_view key) const;
    [[nodiscard]] std::optional<bool> get_bool(std::string_view key) const;
    [[nodiscard]] std::size_t size() const;
};
```

## Why this design

1. **Diagnostics are collected, not fatal.** A config with two bad lines must report both, so
   `parse` keeps going and appends `Issue{line, message}`. The `nullptr` default keeps the
   common "I do not care about issues" call site short.
2. **`std::less<>` and `std::string_view` lookups.** The transparent comparator lets
   `values_.find(key)` use the stored `std::string` directly; without it every lookup would
   allocate a `std::string` just to compare bytes.
3. **Typed accessors return `optional`, and "absent" is distinct from "unparsable".**
   `get_int` returning `0` would make a missing `port` indistinguishable from `port = 0`.
   `from_chars` is used with an explicit `end` check because it happily reports success for the
   `12` in `12abc`.
4. **Last assignment wins, and that is not an error.** Overriding is how layered configuration
   works (file, then environment, then flags); a duplicate key in one file is a debugging aid,
   not a parse failure.
5. **CRLF and a missing final newline are handled explicitly.** Both are the two ways a
   line-based parser silently drops the last value, and both have a test.

## Complexity

| | |
|---|---|
| `parse` | O(n) time over the input; O(k) space for `k` keys |
| `get` / `contains` | O(log k) (ordered map, transparent lookup) |
| `get_int` / `get_bool` | O(len(value)) |

## What breaks

- **`#` is not quote-aware.** `path = "a#b"` loses everything from `#`, because the comment is
  stripped before quotes are considered. Fixing it needs a small state machine over the line.
- **No escaping or multi-line values**, no sections/`[profile]` headers, no `key.subkey` paths.
- **Ordered map, so iteration order is sorted, not file order.** A caller that wants to report
  keys in the order they appeared needs a `std::vector` of pairs alongside the map.
- **`get_int` accepts only base 10** (`from_chars` with the default base); no `0x`/`0b`, and
  `std::int64_t` overflow is reported as a parse failure, not as a distinct error.

## Drills

[`S05`](../../README.md#s05--string_view-tokenizer) in [§5](../../README.md#5-theory-drills).

## Provenance

From `refreshers/12_modern_utilities.cpp`, which showed `std::from_chars` and `std::optional`
on toy inputs. This item adds real parsing rules, line-numbered diagnostics, and nine tests
covering comments, overrides, quotes, CRLF, missing final newline, and typed conversion.
