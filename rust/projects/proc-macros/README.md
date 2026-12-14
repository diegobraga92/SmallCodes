# proc-macros

A two-crate workspace showing how to write and consume a procedural derive
macro on stable Rust:

- `derive/` — a `proc-macro = true` crate using `syn` and `quote` to implement
  `#[derive(Describe)]`.
- `app/` — a normal binary/library crate that defines the `Describe` trait and
  uses the generated implementation.

## Run

```sh
cd rust/projects/proc-macros
cargo test --offline
```

The macro crate cannot export ordinary items; the trait lives in the consumer,
which is the usual split.
