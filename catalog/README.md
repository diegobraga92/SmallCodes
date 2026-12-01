# The exercise ladders (tooling)

Two **independent** numbered ladders, one per language:

| Ladder | Root | Range | Items |
|--------|------|-------|-------|
| Rust | [`rust/practices/`](../rust/practices) | 001–062 | 62 |
| C++ | [`cpp/practices/`](../cpp/practices) | 001–043 | 43 |

They are independent on purpose: `bounded_blocking_queue` is Rust 030 and C++ 024, because
each language's ladder is ordered by *its own* difficulty curve, and pretending the numbers
match would force an artificial ordering in one of them.

## Files here

| File | Role |
|------|------|
| `ladder.toml` | **Single source of truth.** One row per number: `num`, `slug`, `title`, `tier`, `prio`, `box`, `action`, `source`, `drills`. |
| `gen_index.py` | Renders `<lang>/practices/000 --- INDEX.md` from the manifest. `--check` fails if an index is stale. |
| `verify.py` | Proves the manifest, the filesystem and the docs agree. |

```sh
python3 catalog/gen_index.py            # regenerate both indexes
python3 catalog/gen_index.py --check    # CI-friendly: 0 = in sync
python3 catalog/verify.py               # structure + links + index freshness
python3 catalog/verify.py --audit       # comment/why density per item
python3 catalog/verify.py --strict      # quality debt becomes fatal
```

`verify.py` checks: three-digit numbers, contiguous and unique, slug shape, known
`action`/`prio`, tiers in ascending order, every `done` row has its directory, no orphan
numbered directories, each item has the artefacts its language needs (`Cargo.toml` +
`src/main.rs|lib.rs`, or `main.cpp` + `CMakeLists.txt`), every relative markdown link in
the repo resolves (fenced blocks and inline code are skipped, so `[x](auto&&)` inside a
snippet is not a link), and both indexes are up to date.

On top of that it reports **quality debt** per item: a `README.md` carrying the four
sections below, at least one registered test, no stranded `TODO`/`FIXME`, and a
`// SAFETY:` note on every `unsafe`. Debt is a warning by default and a failure under
`--strict`:

| README section | Question it must answer |
|----------------|-------------------------|
| `## Problem` | what is asked, and the shape of the input/output |
| `## Why this design` | the tradeoff chosen, the alternatives rejected, and why |
| `## Complexity` | time and space per operation, and where the constant factors come from |
| `## What breaks` | the edge cases a naive implementation gets wrong |

## Conventions

- **`NNN --- slug`** — exactly three digits, space, three hyphens, space, snake_case slug.
  The spaces are deliberate: the directory reads as a row of the ladder in any file
  listing. They cost nothing: `cargo`, `cmake`, `ctest` and `g++` were all verified to
  handle them, and markdown links use `<...>` targets.
- **`reference/` is context, not the artefact.** A subdirectory named `reference/` holds
  material the item is built around but never compiles: the C/C++ side of an FFI boundary,
  an earlier prototype the crate supersedes. The checker excludes it from the build
  contract, the test count and the audit, so it can never be mistaken for the thing you are
  meant to write.
- **The number is the position in the curriculum**, not a chapter or a source id.
- **Numbers are permanent.** A withdrawn item keeps its number with `action = "dropped"`;
  nothing renumbers after the fact.
- **State is derived, never declared.** The directory either exists (`done`) or does not
  (`planned`). That is why the ladder can be stopped after any wave without leaving a
  broken tree.
- **`action` records provenance**: `move` (lifted and renamed), `refactor` (lifted but the
  code needs work to meet the contract), `merge` (several sources collapse into one
  number), `new` (written from scratch; `source` may name a seed), `dropped`.
- **`source`** is relative to the language root and `;`-separated. It is displayed in the
  INDEX, so the reader can always see where an item came from or what it was seeded from.
- **`drills`** are ids from `<lang>/theory_drills.md` (`W01`… `P05`). An empty
  list means "not mapped yet", never "no drill".

## Adding an item

1. Find or reserve the number in `ladder.toml` (never renumber an existing row).
2. Create `<lang>/practices/NNN --- slug/`.
   - Rust: `Cargo.toml` with `name = "<slug>"`, `src/main.rs` (or `lib.rs`), at least one
     `#[test]`, a `README.md` with the API sketch and the senior signal.
   - C++: `main.cpp`, a `CMakeLists.txt` with `add_executable` + `add_test`, a `README.md`.
3. Run `python3 catalog/gen_index.py && python3 catalog/verify.py`.
4. Build it: `./rust/practices/verify.sh NNN` or
   `ctest --test-dir cpp/practices/build -R <slug>`.

Multi-crate items are *containers*: `054 --- simple_router/` holds `axum/` and `actix/`,
each a standalone crate; the checker recurses into them.

## Status

- **Wave 0** (tooling, manifest, this file): done.
- **Wave 1** (Rust renumbering of the 24 existing crates + 2 merges, both indexes, both
  catalogues, C++ umbrella project): done — 28 of 62 Rust items live, 0 of 41 C++.
- **Wave 1.5a** (layout): `interviewing/` became `practices/`; the reference tracks
  (`refreshers/`, `projects/`, `examples/`, `algorithms/`) became lowercase siblings at the
  language root instead of being folded into the ladder; the docs moved up beside them; and
  this tooling moved to `catalog/`.
- **Wave 1.5b–h** (study retrofit): done. The three broken items were repaired first (`019` hand-rolled
  its LRU, `049` grew a portable backend, `057` declared its manifest), then every remaining live
  item got a README with the four sections, `//!`/`///` documentation and `// why:` notes on the
  non-obvious decisions, and named tests replacing `println!`-and-`assert` in `main`.
  `--strict` went from 55 reported problems to zero, so it is now the gate rather than a counter.
- **Wave 2a** (Rust T1): done — `007`–`018` live. **Wave 2b–2c** (C++ T0–T3): done — `001`–`032`
  live, so the whole C++ ladder through the protocols tier is implemented and green under
  `ctest` (32 tests) and under `-DLADDER_SANITIZE=ON`.
- **Waves 2a–3e** (Rust T1 and the whole C++ ladder): done — C++ is **43 of 43**, every
  item built, every self-test registered with CTest, and the whole suite green in both
  configurations (`ctest` 43/43, and 43/43 again under `-DLADDER_SANITIZE=ON`).
- **Waves 4a–4c** (Rust T4 protocols): in progress — `039` TLV, `040` manifest diff, `041` framing
  and `055` CRUD are live. Current tallies: 43 of 43 C++, 60 of 62 Rust.

Quality debt is zero and `--strict` is the gate: a new item that ships without a README or a test
fails verification instead of adding to a number.
