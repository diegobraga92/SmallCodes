# SmallCodes

Small programs and refreshers, kept per language. The two interview tracks are
implementation-first ladders: open the item, implement the contract, run the tests.

## Layout

| Path | What lives there |
|------|------------------|
| `catalog/` | `ladder.toml` (single source of truth), `render.py`, `verify.py`. |
| `docs/ARTEFACT.md` | The contract an item must satisfy. |
| `rust/` | Rust track — 86 main items plus `extended/` and `labs/`. |
| `cpp/` | C++ track — 73 main items plus `extended/` and `labs/`. |
| other language directories | Refreshers and small standalone programs. |
| `project_ideas/` | Scoping notes for projects that are not started yet. |

Each track has the same shape:

```
<lang>/
├── README.md             generated ladder table
├── practices/            NNN --- slug/ directories, contiguous from 001
│   └── extended/         the few exercises that genuinely need >60 minutes
└── labs/                 platform-specific reference material, not numbered
```

Numbers are positions in the curriculum, ordered by difficulty. The main ladder
contains only exercises that fit in 60 minutes. `extended/` is separate so the
promise stays true.

## Checking

```sh
python3 catalog/render.py --check     # READMEs match ladder.toml
python3 catalog/verify.py             # numbering, artefacts, README sections, links
./rust/practices/verify.sh            # cargo test every Rust item
cmake -S cpp/practices -B cpp/practices/build
cmake --build cpp/practices/build -j
ctest --test-dir cpp/practices/build --output-on-failure
```

## Conventions

- A Rust item is a crate named after its slug; a C++ item is `main.cpp` plus a
  `CMakeLists.txt` with `add_executable` and `add_test`.
- Item READMEs contain exactly four prompt sections: `Problem`, `Examples`,
  `Interface`, `Run`. The code and tests carry the detail.
- Comments explain the *why*. Rust `unsafe` blocks carry a `// SAFETY:` note.
- `extended/` items are real artefacts but are not part of the 60-minute ladder.
- `labs/` entries are reading/reference material; they are not numbered and do
  not claim test coverage.
