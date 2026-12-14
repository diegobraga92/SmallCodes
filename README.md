# SmallCodes

Small programs and refreshers, kept per language. The Rust and C++ tracks are
organized for interview preparation into three buckets: one-sitting practice
items, longer projects, and reference refreshers.

## Layout

| Path | What lives there |
|------|------------------|
| `rust/practices/` | 28 single-sitting Rust interview drills, numbered `001`–`028`. |
| `cpp/practices/` | 20 single-sitting C++ interview drills, numbered `001`–`020`. |
| `rust/projects/` | Multi-file / longer Rust projects (async services, queues, macros, demos). |
| `cpp/projects/` | Multi-file / longer C++ projects (lock-free queue, coroutines). |
| `rust/refreshers/`, `cpp/refreshers/` | Compact reference notes and runnable snippets (not graded). |
| `rust/labs/`, `cpp/labs/` | Platform-specific reading material not part of the numbered ladders. |
| `docs/ARTEFACT.md` | How practice items, projects and refreshers are shaped. |
| other language directories | Refreshers and small standalone programs. |
| `project_ideas/` | Scoping notes for projects that are not started yet. |

Each language track has the same shape:

```
<lang>/
├── README.md             track index and ladder table
├── practices/            NNN --- slug/ one-sitting drills, contiguous from 001
│   ├── README.md         the prompt (problem, constraints, follow-ups)
│   ├── <starter files>   contract header/tests or empty crate
│   └── solution/         reference implementation and its checks
├── projects/             longer multi-file projects
├── refreshers/           notation/reference snippets
└── labs/                 platform-specific material, not numbered
```

Practice items are meant to be completed in one interview-style sitting: the
root of each item contains the prompt and the contract (header + tests for C++,
an empty starter crate for Rust), while `solution/` holds the reference
implementation. Attempt the exercise before opening `solution/`.

## Checking

There is no global verifier or umbrella build. Each practice builds and tests on
its own:

```sh
# Rust practice (starter crate; reference checks live under solution/)
cd "rust/practices/001 --- ring_buffer"
cargo test --offline
cd solution && cargo test --offline

# C++ practice (reference build lives under solution/)
cd "cpp/practices/001 --- raii_buffer"
cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
cd solution && cmake -S . -B build && cmake --build build -j && ctest --test-dir build --output-on-failure
```

Projects and refreshers are run from their own directories; see each
directory's README or file header.

## Conventions

- Practice numbers are positions in the curriculum, ordered by difficulty.
- A Rust practice is a crate named after its slug; the starter lives at the root
  and the reference implementation with tests lives in `solution/`.
- A C++ practice is a small header/`.cpp` library with GoogleTest cases (or a
  single-file drill for the OS/POSIX items); the contract lives at
  the root and the reference lives in `solution/`.
- Practice READMEs state the problem, constraints and follow-up questions; keep
  the root focused on the interview prompt.
- Comments explain the *why*. Rust `unsafe` blocks carry a `// SAFETY:` note.
- `projects/` items are full artefacts, not timed exercises.
- `refreshers/` and `labs/` are reading/reference material and make no test
  coverage promise.
