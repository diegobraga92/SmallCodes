# 013 — Iterator adapter with lifetimes

## Problem

Write an iterator that *borrows* from its input: tokenize a `&str` and yield one slice per
token, allocating nothing. The interesting part is not the scanning loop but the lifetime —
where `'a` is declared, what it is tied to, and what changes if you elide it.

## Interface

```rust
pub fn tokens(text: &str) -> Tokenize<'_>;
Tokenize::new(text: &'a str) -> Tokenize<'a>
.source(&self) -> &'a str            // the whole input, progress-independent

impl<'a> Iterator for Tokenize<'a> {
    type Item = Token<'a>;           // ← the `'a` is the item
}

pub struct Token<'a> { pub start: usize, pub text: &'a str }
```

## Why this design

1. **`Item = Token<'a>`, not `Token<'_>` tied to `&self`.** This is the entire point. With the
   elided form the tokenizer must outlive every token, so `tokens(s).next()` could not be
   stored in a `let` that outlives the temporary. Declaring `'a` makes the borrow track the
   *text*, which is what the data actually depends on. Test: `tokens_outlive_the_tokenizer`.
2. **`char_indices` for every offset, never a byte guess.** `&text[start..start + len]` panics
   if `start` is inside a multi-byte character. Deriving both ends from `char_indices` makes
   that unrepresentable rather than merely unlikely; the multibyte test would panic under the
   naive `text.as_bytes()[i]` version.
3. **`_` counts as a token character.** `char::is_alphanumeric` alone splits `bar_baz` into
   `bar` + `baz` — discovered by the first test run, not by reading the docs. A code tokenizer
   that breaks identifiers is useless; an emoji still separates, since it is not alphanumeric.
4. **`FusedIterator` + an honest `size_hint` of `(0, None)`.** A token is at least one
   character, so a real maximum exists, but handing `collect` a bound it cannot trust makes it
   reserve for the worst case. Declaring fusion lets `zip`/`chain` stop probing.
5. **State is a cursor into the input, not a `Vec<&str>`.** Pre-splitting would allocate, which
   defeats the point. The cost is that `size_hint` cannot be exact without a full scan.

## Complexity

| | |
|---|---|
| `next` | O(k) for the k characters it skips or yields; O(n) total over the input |
| space | O(1) per token — a `usize` plus a borrowed slice |
| `collect` | O(tokens) allocations for the `Vec`, none for the tokens |

## What breaks

- **The input outlives the tokens.** They borrow it, so you cannot mutate or drop the `String`
  while a `Token` is alive — by design, and the compiler says so.
- **Symbols are separators.** `3 + 4 * 2` yields `3`, `4`, `2` and drops the operators; if you
  need them, that is item 018's lexer, which keeps them.
- **`size_hint` is `(0, None)`.** `collect` cannot pre-allocate the right size. Exactness would
  require scanning the input twice.
- **One `Token` per run, no sub-tokens.** `__init__` is one token; splitting it needs a
  different classifier, not a different iterator.

## Drills

[`W11`](../../README.md#w11--fn-fnmut-fnonce-move),
[`S05`](../../README.md#s05--iterator-adapter-with-lifetimes),
[`X01`](../../README.md#x01--borrow-checker-archaeology) in
[§5](../../README.md#5-theory-drills).

## Provenance

New item, seeded by the `custom_iter` example: the original iterator returned `String` clones
and re-scanned the input on every `next`, with no `size_hint` and no fusion guarantee. Ten tests
now pin the lifetime, the offsets, and the classifier.
