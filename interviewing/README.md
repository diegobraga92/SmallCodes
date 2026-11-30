# The exercise ladders (tooling)

Two **independent** numbered ladders, one per language:

| Ladder | Root | Range | Items |
|--------|------|-------|-------|
| Rust | [`rust/interviewing/`](../rust/interviewing) | 001–062 | 62 |
| C++ | [`cpp/interviewing/`](../cpp/interviewing) | 001–041 | 41 |

They are independent on purpose: `bounded_blocking_queue` is Rust 030 and C++ 022, because
each language's ladder is ordered by *its own* difficulty curve, and pretending the numbers
match would force an artificial ordering in one of them.

## Files here

| File | Role |
|------|------|
| `ladder.toml` | **Single source of truth.** One row per number: `num`, `slug`, `title`, `tier`, `prio`, `box`, `action`, `source`, `drills`. |
| `gen_index.py` | Renders `<lang>/interviewing/000 --- INDEX.md` from the manifest. `--check` fails if an index is stale. |
| `verify.py` | Proves the manifest, the filesystem and the docs agree. |

```sh
python3 interviewing/gen_index.py            # regenerate both indexes
python3 interviewing/gen_index.py --check    # CI-friendly: 0 = in sync
python3 interviewing/verify.py               # structure + links + index freshness
python3 interviewing/verify.py --strict      # also demand tests/README per item
```

`verify.py` checks: three-digit numbers, contiguous and unique, slug shape, known
`action`/`prio`, tiers in ascending order, every `done` row has its directory, no orphan
numbered directories, each item has the artefacts its language needs (`Cargo.toml` +
`src/main.rs|lib.rs`, or `main.cpp` + `CMakeLists.txt`), every relative link in the INDEX,
`README.md` and `exercises.md` resolves, and both indexes are up to date.

## Conventions

- **`NNN --- slug`** — exactly three digits, space, three hyphens, space, snake_case slug.
  The spaces are deliberate: the directory reads as a row of the ladder in any file
  listing. They cost nothing: `cargo`, `cmake`, `ctest` and `g++` were all verified to
  handle them, and markdown links use `<...>` targets.
- **The number is the position in the curriculum**, not a chapter or a source id.
- **Numbers are permanent.** A withdrawn item keeps its number with `action = "dropped"`;
  nothing renumbers after the fact.
- **State is derived, never declared.** The directory either exists (`done`) or does not
  (`planned`). That is why the ladder can be stopped after any wave without leaving a
  broken tree.
- **`action` records provenance**: `move` (lifted and renamed), `refactor` (lifted but the
  code needs work to meet the contract), `merge` (several sources collapse into one
  number), `new` (written from scratch; `source` may name a seed), `dropped`.
- **`source`** is repo-relative and `;`-separated. It is displayed in the INDEX, so the
  reader can always see where an item came from or what it was seeded from.
- **`drills`** are ids from `<lang>/interviewing/theory_drills.md` (`W01`… `P05`). An empty
  list means "not mapped yet", never "no drill".

## Adding an item

1. Find or reserve the number in `ladder.toml` (never renumber an existing row).
2. Create `<lang>/interviewing/NNN --- slug/`.
   - Rust: `Cargo.toml` with `name = "<slug>"`, `src/main.rs` (or `lib.rs`), at least one
     `#[test]`, a `README.md` with the API sketch and the senior signal.
   - C++: `main.cpp`, a `CMakeLists.txt` with `add_executable` + `add_test`, a `README.md`.
3. Run `python3 interviewing/gen_index.py && python3 interviewing/verify.py`.
4. Build it: `./rust/interviewing/verify.sh NNN` or
   `ctest --test-dir cpp/interviewing/build -R <slug>`.

Multi-crate items are *containers*: `054 --- simple_router/` holds `axum/` and `actix/`,
each a standalone crate; the checker recurses into them.

## Status

- **Wave 0** (tooling, manifest, this file): done.
- **Wave 1** (Rust renumbering of the 24 existing crates + 2 merges, both indexes, both
  catalogues, C++ umbrella project): done — 28 of 62 Rust items live, 0 of 41 C++.
- **Waves 2–6** (implement the reserved numbers, then point the plans and scorecards at
  them): see `ladder.toml` for the exact `planned` set.

`verify.py` reports "quality debt" for items that exist but still lack tests or a README;
`--strict` turns that into a failure. The debt is expected to reach zero by Wave 6.
