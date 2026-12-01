# SmallCodes

Study material and small programs in one place, arranged so each language has one track
per kind of work. Every directory either builds, or says in its own README why it does not.

## Layout

| Path | What lives there |
|------|------------------|
| `catalog/` | Tooling for the two exercise ladders: `ladder.toml` (single source of truth), `gen_index.py`, `verify.py`. |
| `docs/` | [`docs/ARTEFACT.md`](docs/ARTEFACT.md) — the contract every numbered item must satisfy (`main.cpp` + `--selftest` + README). |
| `rust/` | Rust track — start at [`rust/README.md`](rust/README.md). |
| `cpp/` | C++ track — start at [`cpp/README.md`](cpp/README.md). |
| `csharp/`, `golang/`, `javascript/`, `python/`, `ruby/`, `html/`, `css/`, `sql/` | Refreshers and small programs, kept per language. |
| `project_ideas/` | Scoping notes for projects that are not started yet. |

Both interview tracks use the same shape, so a path already tells you what you are
looking at:

```
<lang>/
├── README.md  exercises.md  theory_drills.md  practice_plan.md  readiness_scorecard.md
├── practices/     the numbered ladder: `NNN --- slug/`, one artefact per number
├── refreshers/    the chapters the theory drills point back at
├── projects/      larger reference applications (Rust)
├── examples/      single-file reference sketches (C++)
└── algorithms/    side-by-side algorithm notes, mostly Python/Java (C++)
```

`practices/` is the only numbered directory. There the number is the position in the
curriculum — not a chapter id — and it never changes: a withdrawn item keeps its slot, a
new one takes the next free number. `refreshers/`, `projects/`, `examples/` and
`algorithms/` are reference material and are deliberately *not* numbered, because
numbering them would blur "an artefact I built and can defend" into "something I read".

## Checking

```sh
python3 catalog/gen_index.py --check     # the indexes match ladder.toml
python3 catalog/verify.py                # numbers, directories, artefacts, every md link
python3 catalog/verify.py --strict       # + study contract (README, tests, SAFETY)
./rust/practices/verify.sh               # cargo test every Rust item

cmake -S cpp/practices -B cpp/practices/build
cmake --build cpp/practices/build -j
ctest --test-dir cpp/practices/build --output-on-failure
```

## Conventions

- A Rust item is a crate named after its slug (`name = "<slug>"` in `Cargo.toml`); a C++
  item is a `main.cpp` plus a `CMakeLists.txt` with `add_executable` + `add_test`.
- Directory names contain spaces — `001 --- fizzbuzz` — so they read as ladder rows in any
  listing. `cargo`, `cmake`, `ctest` and `g++` all handle them, and markdown links use
  `<...>` targets.
- Comments carry the *why*: `//!` states the purpose and complexity, `///` documents the
  public API, `// why:` marks each non-obvious decision, and `// SAFETY:` is mandatory on
  every `unsafe` block.

