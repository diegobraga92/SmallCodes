# 017 — Miri and clippy diagnosis lab

## Problem

Learn the two tools that find what the type checker cannot, by looking at real findings:
five clippy lints whose fix preserves behaviour, one `unsafe` block that Miri *accepts*, and
four that it rejects. The artefact is the diagnosis — the command run and the message that
came back — not an algorithm.

## Interface

```rust
lints::sum_even(&[i64]) -> i64                   // clippy::needless_range_loop
lints::first_word(&str) -> &str                  // clippy::ptr_arg
lints::parse_numbers(&str) -> Result<Vec<i64>, _> // clippy::manual_try_fold
lints::drain_all(&mut Vec<String>) -> Vec<String> // clippy::mem_replace_with_default
lints::vec_of(u8, usize) -> Vec<u8>              // clippy::slow_vector_initialization

miri::split_at_mut_pair(&mut [T], mid) -> (&mut [T], &mut [T])   // Miri-clean unsafe
```

## Commands (this item's actual deliverable)

```sh
cargo clippy --all-targets            # the five lints, if you reintroduce the bad forms
cargo test                            # 9 tests; the 4 UB reproductions are ignored
cargo +nightly miri test -- --ignored # each UB test fails with its diagnostic
cargo +nightly miri test              # the *sound* tests must pass under Miri too
```

## Why this design

1. **The broken versions are gone, the diagnostics are quoted.** Keeping a commented-out
   `&String` parameter "for reference" rots. Keeping the *message* on the corrected function
   documents why it is written that way and cannot fall out of date silently.
2. **Every UB reproduction is an `#[ignore]`d test.** `cargo test` stays green, so the item can
   live in the ladder's suite; `--ignored` under Miri turns each one into the failure it is
   meant to demonstrate. A `main`-based demo could not do both.
3. **`split_at_mut_pair` is the control case.** A lab that only shows bugs teaches "unsafe is
   bad"; the sound block teaches the shape of a real `// SAFETY:` argument (bounds asserted,
   ranges disjoint, original borrow consumed) and it passes under Miri.
4. **`#[ignore = "..."]` carries the command.** The reason travels with the test, so
   `cargo test -- --list` alone tells a reader how to reproduce it.

## Complexity

| | cost |
|---|---|
| `cargo clippy` | one full compile of the crate; seconds |
| `cargo test` | 9 tests, microseconds each |
| `cargo +nightly miri test` | 10–100× the native run; seconds even for these tiny tests |
| `split_at_mut_pair` | O(1) — two pointer offsets, no allocation |

## What each tool sees

| bug | clippy | Miri |
|---|---|---|
| `&String` parameter, `needless_range_loop` | yes (static) | no |
| out-of-bounds `from_raw_parts` | no | yes — "out-of-bounds" |
| use after free | maybe (`-Zsanitizer`) | yes — "use after free" |
| uninitialised read | no | yes — "reading uninitialised memory" |
| `transmute::<u8, bool>(2)` | no | yes — "expected a boolean" |
| data race | no | yes, with threads |

## What breaks

- **Miri needs nightly** (`rustup +nightly component add miri`); the item still builds and
  tests on stable, only the UB reproductions require it.
- **Miri is slow** — 10–100× — so it belongs in a separate CI job, not in `cargo test`.
- **Miri cannot see FFI or I/O**, and by default it stops at the first UB, so one run reports
  one bug.
- **`transmute` is not always caught by the compiler**: `u8` → `bool` compiles clean and is
  only wrong at run time — which is precisely the class Miri exists for.

## Drills

[`W14`](../../README.md#w14--clippy-fmt-miri-audit--the-tool-gauntlet),
[`X06`](../../README.md#x06--miri-deep-dive-nightly) in [§5](../../README.md#5-theory-drills).

## Provenance

New item, assembled from four loose `unsafe` snippets and a clippy cheat-sheet that had no
tests. The sound/unsound pairing and the `#[ignore]`d reproductions are new.
