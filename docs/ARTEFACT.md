# The item artefact contract

Every row of a ladder in [`catalog/ladder.toml`](../catalog/ladder.toml) is one directory, named
`NNN --- slug`, and every directory must contain the same four things. This page is the contract
that [`catalog/verify.py`](../catalog/verify.py) enforces; the numbered item READMEs point here.

```
cpp/practices/014 --- generic_binary_search/
├── CMakeLists.txt      build + registered test
├── main.cpp            implementation, self-test and demo in one translation unit
└── README.md           the study contract (four sections, see below)
```

An item never depends on another item's headers: each directory compiles on its own, which is what
makes the umbrella project at `cpp/practices/CMakeLists.txt` a `file(GLOB)` plus `add_subdirectory`
and nothing else. A `reference/` subdirectory is context material (an earlier prototype, the other
side of an FFI boundary) and is deliberately excluded from the contract, the test count and the
audit numbers.

## `main.cpp`

One translation unit, three parts, in this order:

1. **A `/// @file` doc header** that states the problem and, as bullets, the design decisions and
   the traps. This is the part the item exists for: it must be possible to learn the lesson without
   reading the code.
2. **The implementation**, in `namespace ladder`, followed by a
   `// ---` separated section for anything that only makes sense next to the tests (an instrumented
   type, an oracle implementation).
3. **The self-test and the demo** in an anonymous namespace: a `int failures` counter, a
   `void check(bool, std::string_view)` and a `template <class A, class B> check_eq(actual,
   expected, what)` pair, one `test_*()` function per property, and a `run_tests()` that calls them
   all and returns `failures == 0 ? 0 : 1`.

`main` dispatches on `--selftest`:

```cpp
int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    // ... demo: print something meaningful, exit with the same status
}
```

Rules that are easy to break and hard to notice:

* **No `TODO` / `FIXME` anywhere in the source** — `verify.py` reports them as debt.
* **Determinism.** No clocks, no randomness that is not seeded by a constant, no network, no real
  files. Test data is built in memory (`std::istringstream` rather than `ifstream`, an LCG with a
  fixed seed rather than `std::random_device`), so a failure reproduces exactly.
* **The demo must not be the test.** `--selftest` prints one line and returns the status; the plain
  run prints a short, human-readable demonstration and is allowed to be noisy.
* **Warnings are errors in spirit.** `-Wall -Wextra -Wpedantic` must be silent, and items that
  touch memory or arithmetic must also pass under `-fsanitize=address,undefined`
  (`cmake -DLADDER_SANITIZE=ON`).

Rust items have the same shape with the language's own idioms: `Cargo.toml` plus
`src/main.rs` or `src/lib.rs`, at least one `#[test]` (or `#[tokio::test]`, `#[actix_web::test]`),
and a `// SAFETY:` note on every `unsafe` block or function.

## `CMakeLists.txt`

Two lines, no more:

```cmake
add_executable(generic_binary_search main.cpp)
add_test(NAME generic_binary_search COMMAND generic_binary_search --selftest)
```

The target name is the slug; the test runs the same binary the umbrella project builds, so
`ctest` and a hand-run `./generic_binary_search --selftest` exercise identical code. A C++ item
without `add_test()` is reported as debt by `verify.py --strict`.

## `README.md`

Four sections are mandatory — they are the study contract, and `verify.py --strict` fails without
them:

| section | what it must answer |
|---|---|
| `## Problem` | what is asked, and the input/output shape |
| `## Why this design` | the tradeoffs chosen, and the alternatives rejected |
| `## Complexity` | time/space per operation, and what it costs |
| `## What breaks` | edge cases a naive implementation gets wrong |

Three more sections are conventional and expected in every item written after the retrofit wave:

* `## Interface` — the API as code, so a reader can see the shape before the reasoning.
* `## Drills` — the drill ids the manifest reserves for the row (`D14`, `S06`, …), each with the
  concrete exercise rather than the drill's title.
* `## Provenance` — where the code came from: the seed file under `cpp/examples/` for `action =
  "move"`, or an explicit "no seed snippet, `action = new`". Never claim a source that does not
  exist.

Claims that can be measured must be measured: an item that says "`reserve` avoids reallocation"
ships a test that counts copies, and the README quotes what the test asserts.

## Enforcement

```sh
python3 catalog/gen_index.py            # regenerate 000 --- INDEX.md and the counts
python3 catalog/verify.py              # schema, directories, artefacts, links, indexes
python3 catalog/verify.py --strict     # the same, with quality debt promoted to failure
python3 catalog/verify.py --audit      # comment/why density per item
```

`--strict` is the release gate: no missing README section, no item without a registered test, no
`TODO`, no missing `// SAFETY:` note. `gen_index.py` must be re-run before `verify.py` whenever a
row changes state, because the check is "the committed INDEX matches what the manifest generates",
not "the INDEX looks plausible".
