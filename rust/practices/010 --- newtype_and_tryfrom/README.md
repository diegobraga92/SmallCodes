# 010 — Newtype with `TryFrom`

## Problem

Wrap an email address in a type that cannot hold an invalid one: validate at the boundary,
then let every downstream function assume the invariant instead of re-checking it. The
question is about *where* validation lives, not about email grammar.

## Interface

```rust
struct Email(String);                    // private field, no public constructor
impl TryFrom<&str>  for Email            // EmailError on failure
impl TryFrom<String> for Email           // same, for callers that already own one
impl Display / as_str                    // read access, no mutation

enum EmailError { Empty, MissingAt, EmptyLocal, MissingDomain }
```

## Why this design

1. **A newtype, not a `validate(&str) -> bool` function.** A boolean is advice: the caller can
   ignore it, and the next function has no way to know it was checked. A private field plus
   `TryFrom` makes the invariant a property of the *value*, so `fn send(to: &Email)` needs no
   validation and cannot be called with a raw string.
2. **`TryFrom`, not `From`.** `From` promises infallibility, so it would have to panic or
   invent a default. `TryFrom` is the trait that says "parsing can fail", and it composes with
   `?` in the caller.
3. **One error variant per fix.** `Empty`, `MissingAt`, `EmptyLocal`, `MissingDomain` tell the
   user what to change; a single `Invalid` variant tells them only that they are wrong. The
   original reused `MissingAt` for an empty local part, which points at a character that is
   present.

## Complexity

| | |
|---|---|
| `try_from` | O(n) time (one trim, one `split_once`, one `contains`), O(n) space for the owned copy |
| `as_str`, `Display` | O(1) |

## What breaks

- **Trimming.** The original validated the trimmed value but stored the original, so
  `" a@b.com"` kept its space and compared unequal to a re-parsed copy of itself. Trim once,
  store the trimmed value — asserted by `surrounding_whitespace_is_trimmed_before_storing`.
- **A second `@`.** `split_once` puts everything after the first `@` into the domain, so
  `a@b@c.com` is accepted. Cheap to fix (`!domain.contains('@')`), and pinned as a test so the
  limitation is visible rather than discovered.
- **"Domain has a dot" is not validity.** `a@b.c` passes, `a@localhost` does not, and
  `a@-.com` also passes. The only real check is delivery; this is a plausibility filter and
  the docs say so.
- **Unicode and quoting.** Non-ASCII local parts and quoted local parts (`"a b"@c.com`) are
  legal and rejected/ignored inconsistently here.
- **Case.** `A@B.com` and `a@b.com` are different `Email`s under `Eq`, though the domain part
  is case-insensitive in practice. Normalising is a policy decision that belongs in the
  constructor and is deliberately not taken.

## Follow-ups

1. **Reject a second `@`** and any empty label (`a@.com`, `a@b..com`) — three lines, one test
   each.
2. **`serde` support** with `#[serde(try_from = "String")]` so deserialisation validates once,
   at the edge, and `Deserialize` cannot produce an unchecked value.
3. **A `Validator` trait** over several newtypes (`Email`, `Username`, `Phone`) so the error
   type and the `TryFrom` boilerplate are written once.
4. **`#[non_exhaustive]` on the error enum** so new variants do not break downstream matches
   — worth doing the moment this becomes a library.

## Drills

[`W04`](../../README.md#w04--aliasing-xor-mutation-nll) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was a 105-line `main` with five tests and a header comment listing the "senior
signals" it hoped to demonstrate. The struct and the enum were right; the validation was not
(trim-only-for-the-check, reused error variant, no `Display` for the newtype). It now stores
the trimmed value, has an `EmptyLocal` variant and a `Display` impl, gained
`TryFrom<String>`, and the known limit (`a@b@c.com`) is a test rather than a surprise.
