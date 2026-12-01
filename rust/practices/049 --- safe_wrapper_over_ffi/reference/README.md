# reference — the raw FFI boundary

Three projects, none of them built by the ladder. The item's own `src/main.rs` is a safe RAII
wrapper around a Windows allocation with a `// SAFETY:` note on every block; these files are
the boundary in its unvarnished form, kept so that contract has something concrete to be
compared against.

| Directory | Direction | What it shows |
|-----------|-----------|---------------|
| `c_dll_to_rust/` | C → Rust | `mathlib.cpp` + `mathlib.h` export `add`/`multiply` with C linkage; `main.rs` declares them in `extern "C"` and links the archive. |
| `cpp_adv_dll_to_rust/` | C++ → Rust | `example.cpp` exports `extern "C" void run_worker()`, which uses `std::async` and a detached `std::thread`; `main.rs` sleeps five seconds because the call returns before the work is done. |
| `rust_dll_to_cpp/` | Rust → C++ | `crate-type = ["cdylib"]` builds `librustlib.so`; `rustlib.h` is the hand-written header, `main.cpp` the caller. |

## Building them

All three were built and run on Linux; these are the commands that worked.

```sh
# C -> Rust (a static archive is the simplest link here)
cd c_dll_to_rust
g++ -c mathlib.cpp -o mathlib.o && ar rcs libmathlib.a mathlib.o
rustc main.rs -L . -l mathlib -o demo && ./demo
# add: 5 / multiply: 20

# C++ -> Rust (shared library, so the loader needs the directory)
cd ../cpp_adv_dll_to_rust
g++ -shared -fPIC example.cpp -o libexample.so
rustc main.rs -L . -l example -o demo
LD_LIBRARY_PATH=. ./demo
# File processed. Char count: N   then   C++ shared library executed

# Rust -> C++
cd ../rust_dll_to_cpp
cargo build --release
g++ main.cpp -L target/release -lrustlib -o demo
LD_LIBRARY_PATH=target/release ./demo
# add: 30 / multiply: 21
```

`example.cpp` still builds as the standalone program it started as:
`g++ -DSTANDALONE example.cpp -o standalone && ./standalone in.txt out.txt`.

## Why they are not numbered

Each needs a second toolchain and a manual two-step link, and the interesting artefact is the
*safe* side. Numbering a build recipe would drag a `g++` dependency into a Rust ladder that
`verify.sh` runs with `cargo test` alone.

## Repairs made when these moved here

- `rust_dll_to_cpp/Cargo.toml` had `lib.rs` at the crate root with no `[lib] path`, so
  `cargo build` failed with *can't find library `rustlib`*. The path is now spelled out.
- `cpp_adv_dll_to_rust/example.cpp` defined no `run_worker` at all, so linking failed with
  *undefined symbol: run_worker*. It now exports one — `extern "C"`, which is what stops C++
  name mangling — and the original argv-driven `main` is behind `#ifdef STANDALONE`.
