# How the tracks are shaped

The Rust and C++ interview tracks have three buckets:

| Bucket | Purpose | Shape |
|--------|---------|-------|
| `practices/` | One-sitting interview drills | Numbered `NNN --- slug`, prompt at the root, `solution/` is the reference |
| `projects/` | Multi-file / longer projects | Named slug, complete artefact with its own README |
| `refreshers/` + `labs/` | Reading/reference material | Not numbered, not graded, no test-coverage claim |

There is no global ladder manifest, generated README, or umbrella CMake build.
Each item is standalone: the prompt describes the contract, the root contains the
starter/contract, and `solution/` contains the reference implementation and its
checks.

## Practice items

### Rust

A Rust practice is a crate named after its slug:

```
rust/practices/001 --- ring_buffer/
├── README.md       prompt: problem, constraints, follow-ups, run command
├── Cargo.toml      starter crate (same dependencies as the reference)
├── src/lib.rs      starter stub
└── solution/       reference crate with implementation and tests
```

- The root crate compiles as a starter; add your implementation and tests
  there. The reference crate in `solution/` has its own `Cargo.toml` and test
  suite; run `cargo test --offline` inside `solution/` to verify it.
- Keep external dependencies minimal and recorded in both `Cargo.toml` files.
- Tests in the reference are the specification; only keep assertions that fit
  the exercise scope and document the contract clearly.
- Every real `unsafe` block needs a nearby `// SAFETY:` note.

### C++

A C++ practice is a small library or single-file drill:

```
cpp/practices/001 --- raii_buffer/
├── README.md          prompt: problem, constraints, follow-ups, run command
├── raii_buffer.hpp    public contract in namespace ladder (starter items)
├── raii_buffer.cpp    starter stub (or full implementation for self-check drills)
├── tests.cpp          GoogleTest contract cases
├── CMakeLists.txt     standalone CMake project
└── solution/          reference implementation, demo and its build
```

- Multi-file practices expose declarations in `<slug>.hpp` under
  `namespace ladder`; `tests.cpp` proves the behaviour with ordinary
  `TEST(Suite, Name)` cases.
- Each practice directory carries its own `CMakeLists.txt` with
  `cmake_minimum_required`, `project()`, standard selection, `GTest` discovery
  or `add_test` for self-checking single-file drills. There is no umbrella
  helper.
- The newest OS/mechanism drills (memory allocators, POSIX file/process
  APIs, `poll`, signals) are single-file `main.cpp` starters; the complete
  self-checking programs with `assert` checks live in `solution/`.
- `solution/` holds the complete reference build, including its demo.

## Projects

`rust/projects/` and `cpp/projects/` hold complete multi-file or multi-crate
artefacts that are not timed interview exercises. Each has a `README.md` with
its focus and run instructions; see the track's `projects/README.md` for the
index.

## Refreshers and labs

`refreshers/` contain compact syntax/API reference notes and runnable snippets
(`cpp/refreshers/35_streams_filesystem_chrono_format.cpp` is a standalone
example). They are intentionally lightweight: when a retired practice had unique
API notes, those notes were folded into a refresher rather than keeping a
separate graded item.

`labs/` remain platform/external-dependency reading material and are not part of
the numbered ladders.

## READMEs

Practice READMEs answer: what is the problem, what are the constraints, what
follow-up questions should you be able to answer, and how do you run the
starter/reference checks. New items are done when the starter builds, the
reference checks pass, and the README matches the contract.
