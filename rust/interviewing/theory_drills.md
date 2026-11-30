# Refreshers Theory Drills — Time-Boxed Exercises

Time-boxed, hands-on drills that map **one-to-one onto every chapter** of
[`../Refreshers/`](../Refreshers). Where [`exercises.md`](exercises.md) answers
"what would a senior interviewer ask?", this file answers "how do I *fixate* the
theory?" — each chapter gets at least one drill, and each drill fits a block you
can actually find in a day.

**Relationship to the other docs**

| Need | Go to |
|------|-------|
| Interview-shaped problems, priorities, API sketches | [`exercises.md`](exercises.md) |
| 30-day sequence | [`practice_plan.md`](practice_plan.md) |
| Pass/fail checklist | [`readiness_scorecard.md`](readiness_scorecard.md) |
| Fixate one theory chapter in 15–90 minutes | this file |

Everything here is **stable Rust, edition 2024**, `cargo` + `rustc` only. Drills that
need extra crates (tokio, axum, sqlx, clap, tracing) say so; the few that need a
nightly toolchain (`cargo miri`) are marked **nightly** and carry a stable substitute.

## How to practise — the fixation ladder

Run every drill in the same five steps. The point is **recall before reference**:
if you open the Refreshers file first, you are reading, not fixating.

| Step | Budget | What you do |
|------|--------|-------------|
| 1. Recall | first 5 min | Write the signature, the rule, or the answer from memory. `Refreshers` stays closed. |
| 2. Build | bulk of the block | Write the code the drill asks for. `cargo clippy -- -D warnings` must pass. |
| 3. Break | last 5 min | Trigger the failure the chapter warns about — move after use, aliasing bug, `!Send` leak, deadlock, UB under Miri. Keep the diagnostic. |
| 4. Explain | 5 min, out loud | Semantics, complexity, guarantee, tradeoff — as if asked in a review. |
| 5. Productionise | 2 min note | One line: what would change in real code, and what you would monitor. |

Rules of the ladder:

- **Close `../Refreshers` first**, then diff against it at the end. Differences are
  the actual study material.
- Every drill ends in **something that runs** — a `#[test]` or a `main` with assertions.
- In Rust the "Break" step is usually a **compile error**: prefer the version the borrow
  checker or trait solver rejects, and paste the error code (E0382, E0502, E0499, E0038,
  E0373, E0597). Only `unsafe`/concurrency drills need a runtime failure.
- "Break" steps that are UB go behind `cargo +nightly miri test` (nightly) and a comment;
  the stable substitute is `--release` plus a written explanation of what you cannot see.
- One line per drill in a log file: date, drill ID, what surprised you, re-run date.
- Re-run the same drill **unaided at D+2 and D+7**. Fixation is spacing, not volume.

## Coverage matrix

`Status` is relative to the pre-existing catalogue: `covered` = [`exercises.md`](exercises.md)
already exercises it; `drill` = this file adds it; `P3 optional` = deliberately deferred.

### Chapters 00–11

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `00_basics.rs` | `let`/`mut`/shadowing, scalars, tuples/arrays, `&str` vs `String`, casts, ranges, `if`/`match`/loops | W01, W02 | drill (was uncovered) |
| `01_ownership.rs` | moves, `Copy`/`Clone`, borrow rules, NLL, lifetimes, structs holding references, slices | W03, W04, W05, X01 | drill (was partial) |
| `02_stdlib_basics.rs` | `Vec`, `String`, `HashMap`/`BTreeMap`, `Option`/`Result`, formatting | W02, S03, S07, D01 | covered (LRU, TTL) + drill |
| `03_memory_types.rs` | stack vs heap, `Box`/`Rc`/`RefCell`/`Arc`, size/alignment, `Drop`, niche optimisation | W06, X01, P04 | drill (was partial) |
| `04_functions.rs` | signatures, generics, closures as parameters, `impl Trait`, diverging fns, `const fn` | W07 | drill (was uncovered) |
| `05_traits_generics.rs` | traits, default methods, bounds, associated types, `dyn Trait`, derive, blanket impls | W08, S01, S06, S07 | covered (plugin row) + drill |
| `06_error_handling.rs` | `Option`/`Result`, `?`, custom errors, `From`, panic vs `Result` | W09, D05, X09 | covered (custom error) + drill |
| `07_concurrency.rs` | threads, `Arc`/`Mutex`, `Condvar`, `Barrier`, `RwLock`, atomics + orderings, `Send`/`Sync` | S04, S08, D02, X02, X03, X04 | covered (queue, counter, pool) + drill |
| `08_async.rs` | futures, `async`/`await`, `Pin`, tokio tasks, channels | S09, S10, X05, P01 | covered (async worker) + drill |
| `09_iter_closures.rs` | `Iterator`, adapters/consumers, laziness, `Fn`/`FnMut`/`FnOnce`, capture | W10, W11, S05 | covered (adapter, `custom_iter`) + drill |
| `10_tools.rs` | cargo, features, profiles, clippy, fmt, doc, test, bench | W13, W14 | drill (was tangential) |
| `11_unsafe.rs` | raw pointers, `unsafe fn`/`trait`, `MaybeUninit`, `transmute`, `Pin`, FFI, soundness | W14, D06, X06, X07, P04 | drill (was partial) |

### Chapters 12–21 and extras

| Chapter | Topic | Drill(s) | Status |
|---------|-------|----------|--------|
| `12_macros.rs` | `macro_rules!`, repetition, hygiene, proc macros (derive/attribute/function-like) | D07, D08, P02 | drill (was uncovered) |
| `13_web_frameworks.rs` | axum/actix, routing, extractors, state, tower middleware, `IntoResponse` | D09, P05 | covered (routers, JWT, CRUD) + drill |
| `14_advanced_testing.rs` | unit/integration/doc tests, quickcheck, criterion, mockall, coverage, fuzz | S11, D13, P03 | covered (unit tests) + drill |
| `15_error_handling_strategies.rs` | `thiserror` vs `anyhow`, domain enums, context, HTTP mapping, panic policy | S02, X09 | drill (was partial) |
| `16_design_patterns.rs` | newtype, builder, `PhantomData`, visitor/observer/command via `dyn`, RAII guards | S06, S12, D01, D05 | drill (was partial) |
| `17_database_integration.rs` | sqlx/diesel, pooling, transactions, migrations, compile-time-checked queries | D10 | covered (PostgreSQL row) + drill |
| `18_observability.rs` | `log`/`env_logger`, `tracing` spans, `#[instrument]`, metrics, health | D11 | drill (was uncovered) |
| `19_deployment_production.rs` | release profile, musl static build, Docker, config, health, graceful shutdown | D04, D14, X07, X10 | drill (was uncovered) |
| `20_cli_applications.rs` | `clap` derive, subcommands, config precedence, exit codes, streams | D12 | drill (was uncovered) |
| `21_tokio_deep_dive.rs` | runtime `Builder`, `select!`, `spawn_blocking`, timers, channels, `JoinHandle` | S09, S10, D03, X05, X08, P01 | drill (was tangential) |
| `_rust_review.rs` | question bank §0a–0i: `Send`/`Sync`, `Arc`/`Mutex`/atomics, `Box`/`Rc`/`Cow`, traits, errors, async, tokio, channels | W03, S10, X02 | covered (review bank) |
| `examples/axum.rs` | axum router, extractors, responses | D09, P05 | covered (routers) + drill |
| `examples/actix-web.rs` | actix-web handlers, state, extractors | P05 | drill (was uncovered) |
| `examples/async.rs` | async tasks, runtime, channels | S09, X05 | drill (was uncovered) |
| `examples/ffi.rs` | `extern "C"`, `#[no_mangle]`, `*mut c_char`, manual free | X07 | drill (was uncovered) |
| `modules/` | `lib.rs`, `mod` tree, `pub`/`pub(crate)`, `pub use` re-exports | W12 | drill (was uncovered) |
| `play/` | scratch crate for experiments: dependency graph, `cargo tree -d` | W13 | tooling only |

**Coverage check:** 22 numbered chapters + `_rust_review.rs` + four `examples/` files +
`modules/` + `play/` = 29 entries, 29 rows above. No chapter is left without an exercise.

## Block overview

| Block | Length | Count | Total | Purpose |
|-------|--------|-------|-------|---------|
| **W** warm-up | 15 min | 14 | 3.5 h | One rule, one snippet, one compiler error — language recall. |
| **S** standard | 30 min | 12 | 6 h | One utility built and tested end-to-end. |
| **D** deep | 45–60 min | 14 | ~13 h | Two chapters combined into a small, real artefact. |
| **X** systems | 60–90 min | 10 | ~12 h | Concurrency/unsafe/async work you can only learn by running it. |
| **P** peripheral | 90+ min | 5 | ~7.5 h | Specialised topics; P2/P3, do after the rest. |

Full coverage ≈ **40 focused hours**. The [`20-hour route`](#20-hour-route-p0p1-only)
below covers the highest-signal half.

## W — Warm-up blocks (15 minutes)

### W01 · Scalars, shadowing, overflow
*[`00_basics.rs`](../Refreshers/00_basics.rs) · 15 min*

- **Build:** a table of every scalar width (`i8`…`u128`, `f32`/`f64`, `bool`, `char`)
  using `size_of`, `MIN` and `MAX`; a shadowing chain that changes type
  (`let x = "42"; let x: u32 = x.parse().unwrap();`); `wrap_add_u8(a, b)` via
  `wrapping_add`; a second function via `checked_add` returning `Option<u8>`.
- **Break:** `let n: u8 = 300;` (E0308, literal out of range); `255u8 + 1` panics with
  `attempt to add with overflow` in debug and silently wraps under `--release`;
  `3.9_f64 as i32` truncates to 3 while `3.9_f64.round() as i32` is 4.
- **Explain:** why overflow behaviour differs by profile (`overflow-checks`,
  `debug-assertions`), what `as` silently does that `TryFrom` refuses, and why
  shadowing is not mutation.
- **Done when:** the four-family table (`wrapping_*`, `checked_*`, `saturating_*`,
  `overflowing_*`) records the same `255 + 1` four different ways.

### W02 · `&str`, `String`, `Cow`, UTF-8
*[`00_basics.rs`](../Refreshers/00_basics.rs) ·
[`02_stdlib_basics.rs`](../Refreshers/02_stdlib_basics.rs) · 15 min*

- **Build:** `fn normalize(input: &str) -> Cow<'_, str>` that returns `Borrowed` when
  the input is already lowercase and `Owned` otherwise; a table of `bytes()`,
  `chars()` and `char_indices()` counts for `"naive"`, `"naïve"`, `"日本語"` and an emoji.
- **Break:** `s[0]` on a `String` (E0277, no `Index<usize>` implementation);
  `&s[0..1]` on `"é"` panics with `byte index 1 is not a char boundary`;
  `s.len() != s.chars().count()` in your own printed table.
- **Explain:** what UTF-8 guarantees, why `len()` counts bytes, when `Cow` saves an
  allocation and when it does not (`to_lowercase` allocates regardless).
- **Done when:** you have observed a `Cow::Borrowed` return and quoted the panic.

### W03 · Moves, `Copy`, `Clone`
*[`01_ownership.rs`](../Refreshers/01_ownership.rs) · 15 min*

- **Build:** `takes_ownership(String)`, `takes_borrow(&String)`,
  `returns_owned(String) -> String`; a `#[derive(Copy, Clone)] struct Meters(u32)`
  passed by value twice; a `Vec<String>` consumed with `into_iter()` in a loop.
- **Break:** use a `String` after passing it by value (E0382 `borrow of moved value`);
  `#[derive(Copy)]` on a struct holding a `String` (E0204); move the same value inside a
  loop body twice, so the second iteration fails to compile.
- **Explain:** what a move is at the ABI level (bytes copied, source binding invalidated,
  no destructor at the source site), why `Copy` and `Drop` are mutually exclusive, and
  why `Clone` is explicit rather than implicit.
- **Done when:** the E0382 message is pasted next to the `help: consider cloning`
  suggestion, and you can say why accepting that suggestion would be the wrong fix here.

### W04 · Aliasing XOR mutation, NLL
*[`01_ownership.rs`](../Refreshers/01_ownership.rs) · 15 min*

- **Build:** `fn drain_sum(v: &mut Vec<i64>) -> i64` that sums then clears; a case
  needing two mutable halves via `split_at_mut`; an NLL example where
  `let r = &v[0]; println!("{r}"); v.push(1);` compiles because the borrow dies at the
  `println!`.
- **Break:** bind `let first = &v[0];`, call `v.push(1)`, then use `first` (E0502);
  return a reference to a function-local `String` (E0515, or a missing lifetime
  specifier when the signature suggests one).
- **Explain:** the aliasing-XOR-mutability rule, why `split_at_mut` exists when `unsafe`
  could do the same thing in one line, and how NLL changed which programs are accepted
  without changing the rule itself.
- **Done when:** both errors are recorded with the exact line that caused them, and the
  `split_at_mut` version compiles without `unsafe`.

### W05 · Lifetimes: elision and a borrowing struct
*[`01_ownership.rs`](../Refreshers/01_ownership.rs) · 15 min*

- **Build:** `fn longest<'a>(x: &'a str, y: &'a str) -> &'a str`;
  `struct TextFinder<'a> { text: &'a str }` with `fn new(text: &'a str) -> Self` and
  `fn find_first(&self, keyword: &str) -> Option<&'a str>` (mirror the `011 --- text_index_lifetimes` crate);
  then write `fn first_word(s: &str) -> &str` and its full explicit expansion.
- **Break:** delete `<'a>` from the struct and read E0106; return a reference to a
  `String` created inside the function (E0515); store a `&'a str` borrowed from a
  shorter-lived `String` (E0597 `does not live long enough`).
- **Explain:** the three elision rules by name, why `'static` means "contains no
  borrows" rather than "lives forever", and that lifetimes are erased at codegen.
- **Done when:** each elision rule has one line of elided code plus its explicit form.

### W06 · Stack, heap, `Box`, `Rc<RefCell>`
*[`03_memory_types.rs`](../Refreshers/03_memory_types.rs) · 15 min*

- **Build:** a recursive `enum List { Nil, Cons(i32, Box<List>) }`;
  `Rc<RefCell<Vec<i32>>>` shared by two owners, printing `Rc::strong_count` before and
  after a clone; a `size_of` table for `Option<Box<Node>>`, `Option<&Node>`, `(u8, u64)`
  and a `#[repr(C)]` struct.
- **Break:** build an `Rc` cycle (two `Rc<RefCell<Node>>` pointing at each other) and
  show `strong_count == 2` with no `Drop` ever running; fix it with `Weak` +
  `upgrade()`. Also call `borrow_mut()` twice and read the `BorrowMutError` panic.
- **Explain:** what lives on the stack vs the heap for each type, why
  `Option<Box<T>>` is pointer-sized (niche optimisation), and how `RefCell` moves a
  borrow error from compile time to run time.
- **Done when:** the cycle leaks, the `Weak` version prints the expected drop order, and
  the size table is in your notes.

### W07 · Generics, `impl Trait`, closures as parameters
*[`04_functions.rs`](../Refreshers/04_functions.rs) · 15 min*

- **Build:** `fn largest<T: PartialOrd + Copy>(items: &[T]) -> Option<T>`;
  `fn apply(f: impl Fn(i32) -> i32, x: i32) -> i32` and the `&dyn Fn(i32) -> i32` twin;
  `fn evens(limit: u32) -> impl Iterator<Item = u32>`; a `const fn` computing a table size.
- **Break:** return two *different* concrete types from two `return` statements in one
  `impl Trait`-returning function (E0308 — RPIT is one hidden type); pass a capturing
  closure where `fn(i32) -> i32` is required (E0308 — closures are not fn pointers).
- **Explain:** monomorphisation vs vtable dispatch, why `impl Trait` in return position
  is opaque but unboxed, and why a closure that captures can never coerce to `fn`.
- **Done when:** both errors are captured, and
  `cargo rustc --release -- --emit=llvm-ir` shows two monomorphised copies of `largest`.

### W08 · Traits, associated types, object safety
*[`05_traits_generics.rs`](../Refreshers/05_traits_generics.rs) · 15 min*

- **Build:** a `Shape` trait with a required `area` and a default `describe`; an
  `Iterator`-style trait with an associated type next to the same trait with a generic
  parameter; `Vec<Box<dyn Shape>>` called through the vtable; a blanket
  `impl<T: std::fmt::Display> Describe for T`.
- **Break:** add `fn clone_box(&self) -> Self` (or a generic method) to `Shape` and read
  E0038 `the trait cannot be made into an object`; call a `dyn` method that requires
  `Self: Sized` without the bound.
- **Explain:** the object-safety rules (no `Self` return, no generic methods,
  `where Self: Sized` as the documented escape hatch), and when generics beat `dyn`
  (perf, static dispatch) versus when only `dyn` works (heterogeneous collections).
- **Done when:** E0038 is quoted and the `where Self: Sized` fix sits next to it.

### W09 · `Option`, `Result`, `?` desugaring
*[`06_error_handling.rs`](../Refreshers/06_error_handling.rs) · 15 min*

- **Build:** `fn parse_pair(s: &str) -> Result<(u32, u32), PairError>` with
  `PairError: From<ParseIntError>`; a `?` chain over three calls; a
  `let Some(x) = opt else { return None };`; `.map`/`.and_then`/`.unwrap_or_else` applied
  to the same `Option` three times.
- **Break:** use `?` in a function returning a different error type with no `From` impl
  (E0277); `.unwrap()` on the `Err` path and read the panic message plus the
  `RUST_BACKTRACE=1` hint; use `?` in a `fn` returning `()` (E0308).
- **Explain:** the exact desugaring of `?` (`match` + `From::from` + early `return`), why
  `let else` flattens nested `match`es, and when `unwrap` is honest (tests, proven
  invariants) versus a latent 500.
- **Done when:** you have written the desugaring by hand and it compiles.

### W10 · Iterator laziness and its cost
*[`09_iter_closures.rs`](../Refreshers/09_iter_closures.rs) · 15 min*

- **Build:** the same filter/map/sum pipeline as a `for` loop and as adapters; a custom
  adapter that bumps an `AtomicUsize` in `next()`, proving `map` runs zero times until
  consumed; `iter().filter(..).count()` vs `iter().filter(..).collect::<Vec<_>>().len()`.
- **Break:** reuse an iterator after `count()` (E0382 — `count` takes `self`); call
  `.next()` on a `map` result that was moved into `sum()`; then compare
  `flat_map`+`Result` against a `for` loop with `?` and explain the cost.
- **Explain:** what "zero-cost abstraction" actually promises (no *runtime* overhead, not
  no *compile-time* cost), which adapters fuse and which do not, and when `collect`
  is the allocation you should have avoided.
- **Done when:** a call-count table from your instrumented adapter proves laziness, and
  the E0382 on `count()` is recorded.

### W11 · `Fn`, `FnMut`, `FnOnce`, `move`
*[`09_iter_closures.rs`](../Refreshers/09_iter_closures.rs) · 15 min*

- **Build:** three closures — a pure `Fn` (`|x| x + 1`), a `FnMut` counter, an `FnOnce`
  consuming a `String`; `fn call_once<F: FnOnce() -> String>(f: F) -> String`; a `move`
  closure sent to `std::thread::spawn`.
- **Break:** call an `FnOnce` closure twice (E0382 `use of moved value`); return a
  closure that borrows a local without `move` (E0373 `closure may outlive the current
  function`).
- **Explain:** how capture analysis picks the weakest of the three traits, why `move`
  relocates the captured values yet the closure can still be `FnMut`, and the call-site
  cost of `dyn Fn` versus a generic `F`.
- **Done when:** all three traits are written for the same closure and both errors are
  pasted with their codes.

### W12 · Modules, visibility, re-exports
*[`modules/`](../Refreshers/modules) · 15 min*

- **Build:** recreate the `modules/` layout — a crate root with `pub mod network;` and
  `pub mod utils;`, a `network/mod.rs` holding `pub mod client;`, an inline
  `pub mod server` and a `pub use client::Client;`, a `pub use utils::format_data;` at the
  root so the public path is `mylib::Client`, plus a private `mod internal` exposing a
  `pub(crate)` helper; then run `cargo doc --no-deps` and read the generated API tree.
- **Break:** drop the `pub` from `pub use client::Client;` and call `Client` from outside
  the module (E0603 `module is private`); then, in a scratch copy, delete `pub mod utils;`
  *and* every `utils::` reference and observe that the compiler says nothing at all about
  the orphaned `utils.rs` — the lesson is that silence, not an error message.
- **Explain:** why the module tree is independent of the file tree (`mod.rs` vs
  `network.rs` + `network/`), what `pub use` buys for semver stability, and when
  `pub(crate)` beats `pub`.
- **Done when:** the doc tree shows exactly the public surface you intended.

### W13 · Cargo features, profiles, dependency graph
*[`10_tools.rs`](../Refreshers/10_tools.rs) · [`play/`](../Refreshers/play) · 15 min*

- **Build:** a crate with `[features] default = ["fast"]`, `fast = []`,
  `extra = ["dep:serde"]` and `#[cfg(feature = "extra")]` code; build with
  `--no-default-features` and `--all-features`, and diff `cargo tree -e features`; then run
  `cargo tree -d` in the real `play/` crate and explain the duplicate it already has
  (`base64` 0.22 via `reqwest` next to 0.23 via `actix-http`).
- **Break:** enable a feature that pulls a dependency you forgot to mark
  `optional = true` (resolution error); add `lto = "fat"` and `codegen-units = 1` to
  `[profile.release]` and measure the build-time and binary-size delta.
- **Explain:** why features must be *additive* (enabling one must never break another),
  why the `dep:` syntax exists, and why profile settings belong in the workspace root
  rather than in a library.
- **Done when:** both `cargo tree` outputs, the duplicate you named in `play/`, and the
  size/time delta are in your notes.

### W14 · clippy, fmt, miri, audit — the tool gauntlet
*[`10_tools.rs`](../Refreshers/10_tools.rs) ·
[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) · 15 min*

- **Build:** run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo audit` and `cargo outdated` on one existing crate; fix two real lints
  (`needless_range_loop`, `redundant_clone`) and keep the before/after diff.
- **Break:** write a three-line `unsafe` out-of-bounds read and run it under
  `cargo +nightly miri test` (nightly) to get `Undefined Behavior: pointer out of
  bounds`; stable substitute: run it under `--release` and watch the read "succeed" —
  the point being that only Miri sees it.
- **Explain:** what each tool catches that `rustc` does not — clippy (correctness and
  style lints), fmt (no semantics at all), audit (RUSTSEC advisories in the lockfile),
  outdated, Miri (UB inside `unsafe`).
- **Done when:** clippy is clean and one Miri diagnostic (or the documented stable
  substitute) is in your notes.

## S — Standard blocks (30 minutes)

### S01 · Newtype, `Display`, `FromStr`
*[`00_basics.rs`](../Refreshers/00_basics.rs) ·
[`05_traits_generics.rs`](../Refreshers/05_traits_generics.rs) · 30 min*

- **Build:** `struct Email(String)` with a validating `TryFrom<&str>` (the `010 --- newtype_and_tryfrom`
  crate is the starting shape), `impl Display`, `impl FromStr` with a named `type Err`,
  `impl AsRef<str>`, and a test matrix of valid and invalid inputs.
- **Break:** implement `Deref<Target = String>` on it and then explain why that defeats
  the newtype (every `String` method becomes part of your API); add `#[derive(Debug)]`
  and show it leaking the raw value into logs.
- **Explain:** why `TryFrom` beats `From` for fallible conversion, why `FromStr::Err`
  should be a named type rather than `String`, and how a newtype prevents the
  argument-swap bug that two `&str` parameters invite.
- **Done when:** the crate's tests pass and your `Deref` decision is written down with a
  reason.

### S02 · Error enum with `thiserror` and a source chain
*[`15_error_handling_strategies.rs`](../Refreshers/15_error_handling_strategies.rs) · 30 min*

- **Build:** a domain enum with `#[error("...")]` variants, `#[from]` for `io::Error`
  and `ParseIntError`, and one `#[source]` boxed variant; a `?` chain crossing three
  layers; then a hand-rolled version (no `thiserror`) implementing `Display` and
  `Error::source` so you see what the macro generates.
- **Break:** add `#[from]` twice for the same type (E0119 conflicting implementations);
  drop the `source` impl and show the cause chain printing as `None` in the log.
- **Explain:** `thiserror` for libraries vs `anyhow` at the binary edge, why
  `Box<dyn Error>` loses the ability to `match`, and what a caller can do with
  `source()` that it cannot do with `to_string()`.
- **Done when:** the error tree prints all three layers with `{:#}` chaining.

### S03 · Zero-copy line parser
*[`02_stdlib_basics.rs`](../Refreshers/02_stdlib_basics.rs) ·
[`09_iter_closures.rs`](../Refreshers/09_iter_closures.rs) · 30 min*

- **Build:** the 19-line `009 --- zero_copy_csv_parser` crate already parses lazily — its 7-line
  `sum_csv_line` uses `split` + `filter` + `try_fold` — but it returns `ParseIntError`,
  skips empty fields by accident and has no field iterator. Add
  `fn fields(line: &str) -> impl Iterator<Item = &str>`, a `ParseError` enum that names the
  offending field index, and a second `Vec<&str>`-returning version for comparison; keep
  zero allocations in the iterator path.
- **Break:** return `&str` slices of a locally built `String` (E0515), then fix it by
  making the function generic over an input lifetime `<'a>`; feed `"1,,3"` (today it is
  silently skipped) and `"9223372036854775808"` (parse error: out of `i64` range) and
  `"9223372036854775807,1"` (the `acc + n` in `try_fold` panics in debug, wraps in
  release), then switch the accumulator to `checked_add` and add an `Overflow` variant.
- **Explain:** why `split` yields `&str` (borrowed, zero-copy), where zero-copy must end
  (any unescaping forces a `Cow` or `String`), and which of your two versions allocates
  per field.
- **Done when:** the iterator and `Vec` versions agree on all inputs and you can state
  their allocation difference without measuring.

### S04 · Bounded blocking queue with `Condvar`
*[`07_concurrency.rs`](../Refreshers/07_concurrency.rs) · 30 min*

- **Build:** rebuild `BoundedQueue<T>` from memory — `Mutex<VecDeque<T>>` plus two
  `Condvar`s (not-full, not-empty), `push` blocking when full, `pop` blocking when empty —
  then compare with `030 --- bounded_blocking_queue`, which is the answer key. Extend it with the parts
  it lacks: `close()` waking every waiter and a `Drop` that drains.
- **Break:** replace the predicate `while` with a single `if` and demonstrate a lost
  wake-up with two consumers; lock a second mutex while holding the first and deadlock
  two threads; panic inside one thread and watch `lock()` return `Err` (poisoning).
- **Explain:** the CV protocol (`lock` → `while !pred { wait }` → mutate → `notify_all`),
  why two condvars beat one, and what `close` must do that `Drop` cannot.
- **Done when:** ten runs with 4 producers and 4 consumers lose no items, and the
  poisoning behaviour is documented.

### S05 · Iterator adapter with lifetimes
*[`09_iter_closures.rs`](../Refreshers/09_iter_closures.rs) · 30 min*

- **Build:** `struct Windows<'a, T> { slice: &'a [T], size: usize }` implementing
  `Iterator<Item = &'a [T]>`, plus a `DedupBy` adapter needing
  `FnMut(&T, &T) -> bool`; give both a `size_hint` and a `Debug` impl.
- **Break:** implement `next()` via `self.slice.chunks(n).next()` and watch the borrow of
  `self` escape (E0515 / lifetime mismatch) — the fix is an index cursor plus
  `split_at`; then implement `ExactSizeIterator::len` wrongly and let a test catch it.
- **Explain:** why adapters are structs with a stored cursor, what `size_hint` is used
  for by `collect`, and why `Iterator` cannot yield references into its own state
  without a lending-iterator design.
- **Done when:** `windows(3)` over `[1, 2, 3, 4, 5, 6]` yields exactly
  `[1,2,3] [2,3,4] [3,4,5] [4,5,6]` and clippy is clean.

### S06 · Trait-object plugin registry
*[`05_traits_generics.rs`](../Refreshers/05_traits_generics.rs) ·
[`16_design_patterns.rs`](../Refreshers/16_design_patterns.rs) · 30 min*

- **Build:** `trait Plugin { fn name(&self) -> &'static str; fn run(&self, input: &str)
  -> Result<String, PluginError>; }` and a
  `Registry { plugins: HashMap<&'static str, Box<dyn Plugin + Send + Sync>> }` with
  `register`/`get`/`run_all`; two implementations and a test that runs both.
- **Break:** give one plugin a `Cell<i32>` field and try to move the registry into a
  thread — read the `Cell<i32> cannot be shared between threads safely` error; then drop
  `Send + Sync` from the boxed type and watch the same boundary fail.
- **Explain:** why the object type must be `Box<dyn Plugin + Send + Sync>`, what `&dyn`
  costs per call, and why `HashMap<&'static str, _>` beats `HashMap<String, _>` for
  static names.
- **Done when:** two plugins run through the registry in parallel and the auto-trait
  error is quoted.

### S07 · Generic cache and coherence
*[`02_stdlib_basics.rs`](../Refreshers/02_stdlib_basics.rs) ·
[`05_traits_generics.rs`](../Refreshers/05_traits_generics.rs) · 30 min*

- **Build:** `struct Cache<K, V> { map: HashMap<K, V>, capacity: usize }` with
  `impl<K: Eq + Hash, V> Cache<K, V>`; a `get_or_insert_with(&mut self, k: K,
  f: impl FnOnce() -> V) -> &V` that avoids a double lookup; a `V: Clone` variant that
  returns owned values next to it.
- **Break:** add `impl<T> Cache<T, T>` and read the E0119 coherence conflict with the
  blanket `impl<K, V>`, then split it into a distinct wrapper type; try to return `&V`
  from a closure that needs `&mut self` and see why the entry API exists.
- **Explain:** why the borrow checker forces a choice between returning `&V` and
  calling a `FnOnce` that could itself need the cache, and what `HashMap::entry`
  solves that `get` + `insert` does not.
- **Done when:** `get_or_insert_with` compiles without `clone()` and the coherence
  error is explained in one sentence.

### S08 · `Arc<Mutex>` vs `Arc<Atomic>` vs `RwLock`, measured
*[`07_concurrency.rs`](../Refreshers/07_concurrency.rs) · 30 min*

- **Build:** the same counter as `Arc<Mutex<u64>>`, `Arc<AtomicU64>` with
  `fetch_add(1, Relaxed)`, and a read-mostly `Arc<RwLock<Vec<u64>>>`; 4 threads × 1M
  increments timed with `Instant`; a fourth version with per-thread shards summed at the
  end.
- **Break:** use `Relaxed` for a flag that publishes data and explain the resulting bug
  (then re-run with `Release`/`Acquire`); hold the mutex while calling `println!` inside
  the critical section and show throughput collapse.
- **Explain:** when a mutex's uncontended fast path is fast enough, why atomics win on
  a single counter but lose on multi-field invariants, and why `RwLock` is not
  automatically faster.
- **Done when:** a four-row table (time and ops/sec per version) plus a one-sentence
  recommendation is in your notes.

### S09 · Tokio tasks: `spawn`, `join!`, `select!`
*[`08_async.rs`](../Refreshers/08_async.rs) ·
[`21_tokio_deep_dive.rs`](../Refreshers/21_tokio_deep_dive.rs) · 30 min*

- **Build:** a `#[tokio::main]` with three tasks — a `tokio::spawn` returning a value,
  `tokio::join!` over two futures, and a `tokio::select!` racing `sleep` against a
  channel receive; print the winning branch and cancel the loser.
- **Break:** drop a `JoinHandle` and show the task keeps running (detached); put a
  non-cancellation-safe future in a `select!` branch and lose a half-read message;
  call `block_on` inside async context (panic `Cannot start a runtime from within a
  runtime`).
- **Explain:** why `select!` takes `&mut`/`Unpin` futures, what "cancellation is
  dropping the future" implies for cleanup, and when a detached task is really a leak.
- **Done when:** the cancellation-safety finding names the specific future that was
  unsafe to cancel.

### S10 · `Send` boundaries and guards across `.await`
*[`08_async.rs`](../Refreshers/08_async.rs) ·
[`_rust_review.rs`](../Refreshers/_rust_review.rs) §0a · 30 min*

- **Build:** a `struct Job { id: u64, payload: String }` moved onto another thread; a
  `struct NotSend { rc: Rc<u32> }` you try to send; an async fn taking
  `Arc<Mutex<Vec<u8>>>` that holds the guard only inside a scoped block.
- **Break:** hold a `std::sync::MutexGuard` across `.await` and read `future cannot be
  sent between threads safely` / `MutexGuard<'_, _> is not Send`; fix with a scope or
  `tokio::sync::Mutex`; put an `Rc` in a spawned task and read
  `Rc<u32> cannot be sent between threads safely`.
- **Explain:** why `Rc` is `!Send`, why `MutexGuard` is `!Send` (unlocking must happen
  on the locking thread), and why `tokio::sync::Mutex` is slower uncontended.
- **Done when:** both diagnostics are quoted and the guard-scoping fix is visible in the
  diff.

### S11 · The four test kinds
*[`14_advanced_testing.rs`](../Refreshers/14_advanced_testing.rs) · 30 min*

- **Build:** a unit test in `#[cfg(test)] mod tests`, an integration test in
  `tests/api.rs` using only the public API, a doc test in a `///` example, and a
  `#[should_panic(expected = "...")]` test; add one `mockall` mock for a trait dependency.
- **Break:** write a test that passes for the wrong reason (asserting only `is_ok()`),
  then tighten it; make the doc test fail by omitting the `use my_crate::...` line; run
  `cargo test --doc` alone to see what you had been skipping.
- **Explain:** which harness runs where (`--lib`, `--test`, `--doc`), why integration
  tests force the API to be honest, and what a mock cannot verify (behaviour of the
  real dependency).
- **Done when:** `cargo test` runs all four kinds and each one fails once when you
  deliberately break the code.

### S12 · Typestate builder with `PhantomData`
*[`16_design_patterns.rs`](../Refreshers/16_design_patterns.rs) · 30 min*

- **Build:** `struct Connection<S> { state: PhantomData<S>, host: String }` with
  `Connection<Disconnected>::connect(self) -> Result<Connection<Connected>, io::Error>`
  and `Connection<Connected>::query(&self, sql: &str)`. `16_design_patterns.rs` already
  ships the reference typestate (`HttpRequestBuilder<Stage>` with `NoUrl`/`NoMethod`); this
  drill differs in one way that matters — the transition is fallible, so the state change
  returns a `Result` and the failure path must not lose the connection.
- **Break:** call `query` on a `Connection<Disconnected>` (E0599 `no method named
  query`); add an "escape hatch" that bypasses the state and explain why that voids the
  design; add `#[must_use]` and watch the warning when a state is discarded.
- **Explain:** why typestate is a zero-cost state machine (no runtime enum), why
  `PhantomData` is required when the state exists only in the type, and where typestate
  is over-engineering (a builder with twenty fields).
- **Done when:** the invalid call fails to compile and the error names the state type.

## D — Deep blocks (45–60 minutes)

### D01 · Unsafe-free O(1) LRU
*[`02_stdlib_basics.rs`](../Refreshers/02_stdlib_basics.rs) ·
[`16_design_patterns.rs`](../Refreshers/16_design_patterns.rs) · 45–60 min*

- **Build:** an LRU with `HashMap<K, usize>` plus an intrusive doubly linked list stored in
  a `Vec` and addressed by index (`Option<usize>` links) — O(1) `get`/`put` with no
  `unsafe` and no `linked_hash_map` (rebuild the `019 --- lru_cache` crate by hand); tests for
  eviction order, capacity 1, and repeated `get` on the same key.
- **Break:** rewrite the list with `Rc<RefCell<Node>>` and hit a double `borrow_mut`
  panic during a re-link, then leak via the `Rc` cycle; measure index version vs
  `Rc<RefCell>` in a quick loop and state the difference.
- **Explain:** why the index design is both safe and cache-friendlier, what you gave up
  (a monotonic node arena that only grows), and how `get` must mutate recency while
  still returning `&V` (the reason `get_refresh` takes `&mut self`).
- **Done when:** eviction order matches `019 --- lru_cache` and each design's tradeoff fits in one
  sentence.

### D02 · Thread pool with graceful shutdown
*[`07_concurrency.rs`](../Refreshers/07_concurrency.rs) · 45–60 min*

- **Build:** `ThreadPool::execute<F: FnOnce() + Send + 'static>` over
  `mpsc::channel` + `Arc<Mutex<Receiver<Job>>>`, with `Drop` that drops the sender, joins
  every worker and cannot hang; a test submitting 100 jobs and asserting all ran via
  `Arc<AtomicUsize>` (the `031 --- thread_pool` crate is the reference).
- **Break:** drop the sender and receiver in the wrong order so workers block forever,
  and watch the hang; panic inside one job and show the pool survives (the panic is
  contained in that worker), then panic while holding the mutex and show the receiver
  is poisoned.
- **Explain:** why all three bounds (`FnOnce`, `Send`, `'static`) are required, why
  `Arc<Mutex<Receiver>>` is the classic workaround (alternatives: crossbeam's MPMC
  channel, `async_channel`), and what shutdown ordering `Drop` must respect.
- **Done when:** ten runs end cleanly with no leaked threads and the panic-in-job
  behaviour is documented.

### D03 · Tokio `JoinSet`, backpressure, cancellation
*[`21_tokio_deep_dive.rs`](../Refreshers/21_tokio_deep_dive.rs) · 45–60 min*

- **Build:** a worker pool with a bounded `tokio::sync::mpsc`, a `JoinSet` of N consumer
  tasks, a `Semaphore` gating downstream calls, and a `CancellationToken` (or a `watch`
  plus `select!`) that stops intake and drains. The chapter stops at `Builder`,
  `select!` and `spawn_blocking`; `JoinSet` and cancellation tokens are your additions.
- **Break:** swap the bounded channel for `unbounded_channel`, push a million messages
  and watch memory grow; abort a task mid-write and show the partial state; forget
  `join_next()` during shutdown and show the futures never run their cleanup.
- **Explain:** how backpressure propagates from the bounded channel back to the producer,
  why `JoinSet::join_next` is how you observe panics, and the difference between `abort`
  and cooperative cancellation.
- **Done when:** every task is accounted for at shutdown and the unbounded-memory
  experiment is recorded.

### D04 · Graceful shutdown service
*[`19_deployment_production.rs`](../Refreshers/19_deployment_production.rs) ·
[`21_tokio_deep_dive.rs`](../Refreshers/21_tokio_deep_dive.rs) · 45–60 min*

- **Build:** an axum service with a SIGTERM handler (`tokio::signal::unix` behind
  `#[cfg(unix)]`) and a `with_graceful_shutdown` future; in-flight requests drain, a
  background reaper stops, the SQL pool closes, and start/stop are logged with timestamps.
- **Break:** SIGKILL the process and show no shutdown path runs; send SIGTERM twice and
  show the second is ignored while draining; drop the reaper's `JoinHandle` and show it
  outlives shutdown.
- **Explain:** what "graceful" must guarantee (stop accepting, drain, flush), why the
  signal future must be `Send + 'static`, and how Kubernetes'
  `terminationGracePeriodSeconds` interacts with your drain timeout.
- **Done when:** a scripted run shows accepting → draining → closed in the log, in order.

### D05 · Typestate job lifecycle
*[`16_design_patterns.rs`](../Refreshers/16_design_patterns.rs) ·
[`06_error_handling.rs`](../Refreshers/06_error_handling.rs) · 45–60 min*

- **Build:** a backup-job state machine as an enum *and* as a typestate
  (`Created → Scanning → Uploading → Verified`, plus `Failed(Error)`), with transitions
  returning `Result<Next, TransitionError>`; a `TryFrom<PersistedStatus>` for reloading a
  row, with an explicit illegal-transition error.
- **Break:** allow `Verified → Scanning` and show why that breaks idempotency; panic
  mid-upload and show the job stuck in `Uploading` with no recovery path, then add a
  persisted state plus a reconcile loop.
- **Explain:** enum state machine (runtime, data-driven) vs typestate (compile-time), why
  persisted states must be an enum with a `TryFrom`, and how to model "crashed
  mid-flight".
- **Done when:** illegal transitions fail in a test and the crash-recovery path is
  described.

### D06 · Sound `unsafe` wrapper
*[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) ·
[`03_memory_types.rs`](../Refreshers/03_memory_types.rs) · 45–60 min*

- **Build:** `SparseVec<T>` over `Box<[MaybeUninit<T>]>` plus `len`, with
  `push`/`get`/`Drop`; a `# Safety` section on every `unsafe fn`; any
  `unsafe impl Send`/`Sync` justified in a comment (the `049 --- safe_wrapper_over_ffi` crate's
  `VirtualBuffer` shows the shape).
- **Break:** drop a `T` twice (manual `drop_in_place` plus the slice's own drop); create
  two `&mut T` to the same slot via `get` and `get_unchecked_mut`; run both under
  `cargo +nightly miri test` (nightly) and collect two distinct reports.
- **Explain:** the invariant list (`len <= capacity`, `[0, len)` initialised, no aliasing
  `&mut`), why `MaybeUninit` is required for a partially initialised buffer, and what
  `unsafe impl Send` actually promises.
- **Done when:** Miri is clean on the final version and you can name the invariant each
  broken version violated.

### D07 · `macro_rules!` with repetition and `tt` munching
*[`12_macros.rs`](../Refreshers/12_macros.rs) · 45–60 min*

- **Build:** `assert_between!(x, 1, 10)`, `map_of! { "a" => 1, "b" => 2 }` (repetition
  with `$(...)*`), and a `tt`-muncher parsing `sum!(1 + 2 * 3)` into a left-associative
  structure; expand with `cargo rustc -- -Zunpretty=expanded` (nightly) and read the
  output before writing your explanation.
- **Break:** reference a caller-scope identifier from inside the macro (hygiene saves
  you), then defeat it deliberately with `paste`-style name construction; capture
  `$x:expr` and use it in type position (parse error, and a lesson in what a fragment
  matcher is).
- **Explain:** `$x:expr` vs `$($t:tt)*`, what hygiene covers (values and types, not
  field names or method names from a trait), and why `macro_rules!` cannot inspect
  tokens the way a proc macro can.
- **Done when:** all three macros work and the hygiene experiment is documented.

### D08 · A derive macro you write yourself
*[`12_macros.rs`](../Refreshers/12_macros.rs) · 45–60 min*

- **Build:** a two-crate workspace — `describe-macro` (`proc-macro = true`, `syn` +
  `quote`) implementing `#[derive(Describe)]` that emits
  `impl Describe for X { fn describe(&self) -> String }` from the field list — and a
  consumer crate that derives it on a struct with generics and a lifetime.
- **Break:** emit the impl without `split_for_impl()` on a generic struct (unconstrained
  generics in the expansion) and read the error pointing into *your* generated code; then
  emit a method that collides with a hand-written impl (E0592) — the "macros must not
  surprise" lesson.
- **Explain:** the `TokenStream` pipeline (`DeriveInput` → `quote!` → `TokenStream`), why
  `syn` 2.x separates `generics.split_for_impl()`, and why proc macros must live in their
  own crate.
- **Done when:** the consumer's `cargo test` exercises the derived impl and you can
  explain the E0592 collision you caused.

### D09 · Axum CRUD, extractors, Tower tests
*[`13_web_frameworks.rs`](../Refreshers/13_web_frameworks.rs) · 45–60 min*

- **Build:** a `Router` with `GET/POST/PUT/DELETE`, `State<Arc<AppState>>` over a
  `Mutex<HashMap>`, `Path<u64>`, a `Json<CreateUser>` body, an `AppError` implementing
  `IntoResponse` with correct status codes, one `tower_http::trace` layer, and a
  `tower::ServiceExt::oneshot` test per route (`054 --- simple_router/axum` is the starting shape).
  `13_web_frameworks.rs` stops at routers and extractors, so the trace layer is your
  addition — `19_deployment_production.rs` shows one.
- **Break:** return `Json<Value>` with status 200 on a validation failure and show a
  client cannot distinguish success from error; post without `Content-Type` and read
  the 415; remove the state's `Clone` bound and read the extractor error.
- **Explain:** extractor ordering (the body-consuming extractor must be last), why
  `IntoResponse` is the only sensible error-mapping seam, and how `oneshot` tests avoid
  binding a socket.
- **Done when:** five route tests pass without a port and the error table
  (variant ↔ status) is written down.

### D10 · SQLx layer with a transaction
*[`17_database_integration.rs`](../Refreshers/17_database_integration.rs) · 45–60 min*

- **Build:** a `SqlitePool` (or Postgres if available), a migration, `sqlx::query!` /
  `query_as!` compile-time-checked statements, a transfer running two `UPDATE`s inside
  `pool.begin()` that rolls back on error, and an error enum mapping `sqlx::Error` →
  domain error → HTTP status; `#[sqlx::test]` or an in-memory fixture.
- **Break:** make the second update fail and prove the balance is unchanged (rollback
  works); remove the `WHERE balance >= ?` guard and show a lost update with two
  concurrent transfers; change a column name and watch `cargo build` fail — that is the
  entire value of `query!`.
- **Explain:** `pool.begin()` vs `&mut *tx`, why compile-time checking needs a live
  database or `.sqlx` offline data, and what optimistic `version` columns buy over
  `SERIALIZABLE`.
- **Done when:** the rollback and lost-update experiments are both logged, and offline
  mode (`cargo sqlx prepare`) is documented.

### D11 · `tracing` and metrics retrofit
*[`18_observability.rs`](../Refreshers/18_observability.rs) · 45–60 min*

- **Build:** `tracing_subscriber` with `EnvFilter`, `#[instrument(skip(state))]` on a
  handler, a `request_id` span field propagated through a middleware, a counter and a
  latency histogram (a hand-rolled `AtomicU64` histogram is fine), and a `/health` route.
- **Break:** log a token by putting `?user` in a span and showing it in the output, then
  fix with `skip` or a redacting `Debug`; emit an error event with no error field and
  show the log is useless mid-incident; collect 1k samples into a histogram with no
  buckets and show the summary is meaningless.
- **Explain:** span vs event, why `tracing` beats `log` in async code (span context
  follows the task, not the thread), what to instrument versus measure, and the
  cardinality trap in metric labels.
- **Done when:** one request produces a correlated span, a counter increment and a
  histogram observation sharing a `request_id`.

### D12 · `clap` CLI with config precedence
*[`20_cli_applications.rs`](../Refreshers/20_cli_applications.rs) · 45–60 min*

- **Build:** a `clap` derive CLI with a subcommand enum (`serve`, `migrate`, `export`),
  `--config`, `--port`, counted `-v`, precedence flag > env > file (`016 --- config_loader` shows
  the file shape) > default; documented exit codes (0 ok, 1 runtime error, 2 usage);
  `--json` output for `export`.
- **Break:** make a required argument optional and let an `unwrap` panic on the `None`
  path (run with `RUST_BACKTRACE=1`), then move the check into `clap` validation;
  write the progress output to stdout and show that piping breaks the machine-readable
  stream.
- **Explain:** why precedence must be documented and tested, why `clap` exits 2 while
  your runtime errors exit 1, and what `fn main() -> anyhow::Result<()>` changes about
  the error output.
- **Done when:** a precedence test matrix and a scripted `--json` run are in your notes.

### D13 · Benchmarking: dispatch cost and an allocation hotspot
*[`14_advanced_testing.rs`](../Refreshers/14_advanced_testing.rs) ·
[`09_iter_closures.rs`](../Refreshers/09_iter_closures.rs) · 45–60 min*

- **Build:** criterion benches comparing `fn sum_generic<I: Iterator<Item = u32>>` against
  `&mut dyn Iterator`, and `Vec<Box<dyn Fn()>>` dispatch against a generic visitor, on 1M
  items; a second bench for `push_str` in a loop versus `with_capacity`; save a baseline
  with `cargo bench -- --save-baseline before`.
- **Break:** bench in debug mode and show the numbers are meaningless; omit `black_box`
  so the optimiser deletes the work (0 ns), then add it and re-run for honest numbers.
- **Explain:** what criterion reports beyond a mean (variance, outliers, significance),
  when `dyn` dispatch is actually measurable, and how to present a benchmark in an
  interview without overclaiming.
- **Done when:** a before/after table with variance exists and you can name the
  abstraction that cost nothing measurable.

### D14 · Deployment artefact
*[`19_deployment_production.rs`](../Refreshers/19_deployment_production.rs) · 45–60 min*

- **Build:** a multi-stage `Dockerfile` (`rust:1-slim` builder → `debian:bookworm-slim`
  runtime, or `cargo build --target x86_64-unknown-linux-musl` for a static binary), a
  `[profile.release]` with `lto` and `strip`, env-based config, a `/health` route, and a
  `docker run -e ... -p ...` smoke test with `curl`.
- **Break:** copy `target/` into the image and compare sizes; run as root and show `id`
  inside the container; omit `--init`/signal handling and watch SIGTERM kill the process
  before the drain completes (ties back to D04).
- **Explain:** layer caching versus build time, musl vs glibc tradeoffs (DNS and
  `getaddrinfo` behaviour, static linking caveats), and why the runtime image must not
  contain a toolchain.
- **Done when:** the image builds, answers `/health`, and its size is reported next to
  the builder image's.

## X — Systems blocks (60–90 minutes)

### X01 · Borrow-checker archaeology
*[`01_ownership.rs`](../Refreshers/01_ownership.rs) ·
[`03_memory_types.rs`](../Refreshers/03_memory_types.rs) · 60 min*

- **Build:** one directed graph of 1000 nodes implemented four ways — index links
  (`Vec<Node { edges: Vec<usize> }>`), shared handles (`Rc<RefCell<Node>>`), an arena
  (`Vec<Node>`) with borrowed adjacency (`&'a`), and a `Weak` parent pointer for the
  tree case — running the same BFS over each.
- **Break:** take two `&mut` nodes at once in the index version (E0499); walk the
  `Rc<RefCell>` version recursively into a double borrow; return a `&Node` from a function
  that owns the arena (E0515). Each design has its signature failure.
- **Explain:** the four designs' axes (ownership, aliasing, deletion, serialisation),
  which one you would choose for a cache versus a parser AST versus a UI tree, and why
  "just use `Rc<RefCell>`" is both a performance and a correctness decision.
- **Done when:** all four run the BFS with identical results and the four failure modes
  are listed beside them.

### X02 · SPSC ring buffer with atomics
*[`07_concurrency.rs`](../Refreshers/07_concurrency.rs) ·
[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) · 75 min*

- **Build:** a fixed-capacity SPSC ring over `UnsafeCell<[MaybeUninit<T>; N]>` with
  `AtomicUsize` head/tail, an `Acquire`/`Release` pair per slot handoff, and
  `unsafe impl Sync`; move 1M `u64`s through it; then the same test over a crossbeam
  channel as the reference implementation.
- **Break:** downgrade the orderings to `Relaxed` and explain why it may still pass on
  x86 (and what that hides), then run it under `cargo +nightly miri test` (nightly) or a
  `loom` model; make the index arithmetic wrap and show the empty/full ambiguity.
- **Explain:** exactly which two orderings are load-bearing, why x86 hides most ordering
  bugs, and what `loom` explores that a stress test does not.
- **Done when:** the stress test passes 100 runs and you can point at the two atomics
  that make the handoff sound.

### X03 · Contention migration with measurements
*[`07_concurrency.rs`](../Refreshers/07_concurrency.rs) · 60 min*

- **Build:** one counter service in four generations — `Mutex<u64>`, `RwLock<u64>` on a
  90/10 read/write mix, `AtomicU64`, and sharded
  `Vec<CachePadded<AtomicU64>>`; 8 threads, 1M operations, ops/sec reported per
  generation.
- **Break:** strip the `#[repr(align(64))]` padding and watch false sharing return; put a
  `println!` inside the mutex's critical section and watch throughput collapse; drive
  `fetch_update` in a retry loop and show it can starve under contention.
- **Explain:** why `RwLock` loses on write-heavy mixes, what false sharing is at
  cache-line granularity, and when sharding is worth the read-side complexity.
- **Done when:** the four-generation table with ops/sec and a one-paragraph
  recommendation exist.

### X04 · Deadlock and poisoning lab
*[`07_concurrency.rs`](../Refreshers/07_concurrency.rs) · 60 min*

- **Build:** two `Mutex<()>`s locked in opposite order by two threads, with a `Barrier`
  between the two locks so the deadlock is deterministic; a watchdog that reports which
  thread holds what by polling `try_lock` with a timeout; then the fixed, ordered version.
- **Break:** reproduce the deadlock; remove the predicate loop so a `Condvar` handoff
  loses a wake-up; panic while holding a lock and handle the resulting `PoisonError`
  (`into_inner()` versus propagating).
- **Explain:** which Coffman conditions your deadlock satisfies, why Rust's `Mutex` is not
  reentrant, and what poisoning actually protects (logical invariants, not memory safety).
- **Done when:** the deadlock reproduces on demand and the fixed build runs 100
  iterations clean.

### X05 · Async traps lab
*[`08_async.rs`](../Refreshers/08_async.rs) ·
[`21_tokio_deep_dive.rs`](../Refreshers/21_tokio_deep_dive.rs) · 75 min*

- **Build:** a small tokio service with a bounded channel, a `select!` loop, a
  `spawn_blocking` step for CPU work, a `tokio::time::timeout` around a call that can
  hang, and a test that drops a future mid-flight.
- **Break:** (a) `std::fs::read` inside an async fn and measure a ticking task stalling;
  (b) a `MutexGuard` held across `.await` (E0277 at the await point); (c) an unbounded
  channel filling memory; (d) `select!` cancelling a non-cancellation-safe operation and
  losing data.
- **Explain:** why the runtime needs cooperative yields, what `spawn_blocking`'s pool
  shares with the async scheduler, and the "cancellation = drop + cleanup in `Drop`" model.
- **Done when:** all four traps are reproduced with a measurement or an error, and each
  has a written fix.

### X06 · Miri deep dive (**nightly**)
*[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) · 75 min*

No chapter mentions Miri — that is the point: it tests the claims the chapter makes.

- **Build:** a crate with three deliberate bugs — an out-of-bounds `read_volatile` on a
  slice pointer, two `&mut` derived from one `&mut T` via raw-pointer aliasing, and a
  `MaybeUninit` read before `write` — run `cargo +nightly miri test` and archive the
  three diagnostics verbatim; then fix all three to a clean run.
- **Break:** measure the slowdown (two or more orders of magnitude) and shrink the test to
  a minimal repro; disable `-Zmiri-strict-provenance` and note which bug it stops
  catching.
- **Explain:** what Miri models (the abstract machine, provenance, stacked/tree borrows)
  and what it cannot see (FFI, syscalls, real-thread interleavings unless you use seeds).
- **Done when:** three distinct UB reports are archived and the fixed version passes Miri.

### X07 · FFI boundary
*[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) ·
[`examples/ffi.rs`](../Refreshers/examples/ffi.rs) · 75 min*

- **Build:** a `cdylib` exporting `#[unsafe(no_mangle)] pub extern "C" fn` versions of
  the `examples/ffi.rs` add/greet/free trio, a hand-written C header, a `catch_unwind`
  guard so a panic cannot cross the boundary, and a `ctypes` or C caller that links it
  and runs the round trip.
- **Break:** let a panic escape into C and observe the abort; add the guard and show the
  process surviving with an error code; free a `CString` twice, and return a pointer to a
  local `String` and read the dangling value.
- **Explain:** what `extern "C"` fixes (calling convention, no name mangling), why
  `#[no_mangle]` requires `unsafe` in edition 2024, and the ownership contract every
  `*mut c_char` return value creates.
- **Done when:** the foreign caller runs the round trip and the panic-safety guard is
  demonstrated.

### X08 · Tokio internals
*[`21_tokio_deep_dive.rs`](../Refreshers/21_tokio_deep_dive.rs) · 75 min*

- **Build:** the same four CPU-heavy tasks on `#[tokio::main]` (multi-thread) and on
  `Builder::new_current_thread().enable_all()`, timed; 32 blocking jobs submitted to
  `spawn_blocking` on a 2-worker runtime; a task-local versus a thread-local read from
  the same task (neither is in the chapter); a `JoinHandle::abort` observed through a
  `Drop` guard.
- **Break:** starve the current-thread runtime with a synchronous loop and show timers
  firing late; call `block_on` from inside a task (panic); abort a task holding a
  `Mutex` guard and inspect the `Drop`/poison aftermath.
- **Explain:** work-stealing versus current-thread scheduling, why `spawn_blocking` is
  not for long CPU work, and how the timer's millisecond granularity bounds your latency.
- **Done when:** a two-runtime timing table plus the abort/`Drop` observation are
  recorded.

### X09 · Error strategy refactor
*[`06_error_handling.rs`](../Refreshers/06_error_handling.rs) ·
[`15_error_handling_strategies.rs`](../Refreshers/15_error_handling_strategies.rs) · 60 min*

- **Build:** take a small binary returning `Box<dyn Error>` everywhere and refactor it to
  a `thiserror` domain enum in the library plus `anyhow::Context` at `main`; write the
  error → HTTP status table; mark the enum `#[non_exhaustive]` and test the `Display`
  strings.
- **Break:** keep `Box<dyn Error>` in a library API and show a caller cannot `match` on
  it; add a variant without `#[non_exhaustive]` and show a downstream exhaustive `match`
  break; `.unwrap()` inside a request path and read the 500 with no context in the log.
- **Explain:** the library/binary split (`thiserror` vs `anyhow`), why `source()` matters
  more than the message, and which errors deserve a retry (`is_retryable` on the enum).
- **Done when:** the refactor diff and the status table are both in your notes.

### X10 · Cross-platform split
*[`19_deployment_production.rs`](../Refreshers/19_deployment_production.rs) ·
[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) · 75 min*

- **Build:** a `PlatformFile` abstraction with a `#[cfg(unix)]` module (`FileExt`) and a
  `#[cfg(windows)]` module (`HANDLE` via `windows-sys`, as the `049 --- safe_wrapper_over_ffi` crate does),
  a `#[cfg]`-free business layer, `Path`/`OsStr` throughout, and a
  `cargo check --target x86_64-pc-windows-gnu` run (install the target once).
- **Break:** call `std::os::unix` from the Windows module — the error appears only for a
  Windows build; hard-code `\` in a path; use `to_string_lossy` and show a non-UTF-8
  filename silently mangled.
- **Explain:** why `cfg` is not `#ifdef` over an include path (all modules are still
  parsed), why `OsStr` exists, and what a CI matrix would have to cover.
- **Done when:** the business layer contains zero `cfg` attributes and both platform
  modules at least type-check.

## P — Peripheral blocks (90+ minutes)

### P01 · Mini async executor
*[`08_async.rs`](../Refreshers/08_async.rs) ·
[`21_tokio_deep_dive.rs`](../Refreshers/21_tokio_deep_dive.rs) · 90+ min*

- **Build:** hand-written `Future` impls for `YieldNow` and a `Timer`, a `Waker` built from
  `RawWaker`/`Arc<WakerState>`, and an executor polling a `VecDeque` of tasks that parks
  on a `Condvar` when empty; `block_on` it.
- **Break:** drop a `Waker` without waking so the task never completes (prove it with a
  timeout); poll after `Poll::Ready`; move a self-referential future after pinning and let
  Miri catch it.
- **Explain:** what `Pin` guarantees, why `RawWaker` needs manual `clone`/`wake`/`drop`,
  and how Tokio's scheduler differs from your 60-line one.
- **Done when:** two concurrent timers run to completion and the hang experiment is
  demonstrated.

### P02 · Proc-macro crate
*[`12_macros.rs`](../Refreshers/12_macros.rs) · 90+ min*

- **Build:** one `proc-macro` crate containing a derive (`#[derive(Describe)]`, reused from
  D08), an attribute macro (`#[timed]` wrapping the function body in `Instant::now()` plus a
  `tracing` event), and a function-like macro (`sql_like!` checking parameter count at
  expansion time); test the compile-fail behaviour with `trybuild`.
- **Break:** expand into code that does not compile and note where the error points
  (into the macro, not the caller) — fix with `quote_spanned!`; shadow `Result` inside the
  expansion and watch the caller's code break (proc-macro hygiene is *not* automatic).
- **Explain:** the `proc_macro` types (`TokenStream`, `Span`, `Ident`), why spans decide
  error quality, and why `trybuild` is the only honest way to test compile-fail output.
- **Done when:** all three macros work and one `trybuild` compile-fail test is green.

### P03 · quickcheck and fuzzing
*[`14_advanced_testing.rs`](../Refreshers/14_advanced_testing.rs) · 90+ min*

- **Build:** `quickcheck` properties for S03's parser (the sum of fields equals the loop
  result; encode/decode round-trips for a TLV frame) with `Arbitrary` generators covering
  empty, Unicode, and boundary-length input; then a `cargo-fuzz` target (nightly) or a
  seeded random harness with manual shrinking over the same decoder.
- **Break:** plant an off-by-one in the length check and let quickcheck find it; read the
  shrunk counterexample and explain why shrinking is the real value; fuzz until a panic
  appears and minimise the input by hand.
- **Explain:** property versus example tests, what a corpus buys across runs, and how to
  phrase an invariant so that a generator can falsify it.
- **Done when:** one property fails, shrinks to a minimal input, is fixed, and the input is
  kept as a regression test.

### P04 · Windows and `unsafe` deep dive — **P3, optional**
*[`03_memory_types.rs`](../Refreshers/03_memory_types.rs) ·
[`11_unsafe.rs`](../Refreshers/11_unsafe.rs) · 90+ min*

- **Build:** a `VirtualBuffer` over `VirtualAlloc`/`VirtualFree` with a `# Safety` section,
  a justified `unsafe impl Send`, and a `Drop` that asserts the pointer is non-null;
  cross-check with `cargo check --target x86_64-pc-windows-gnu`.
- **Break:** free twice; drop the wrapper then use the slice (show that Miri cannot see
  FFI, but `-Zsanitizer=address` on nightly can); `mem::forget` the buffer and show the OS
  reclaiming at exit, which is why leaks are survivable but still wrong.
- **Explain:** why the allocation can be `Send` but not `Sync`, and why this whole drill is
  P3 unless the target role is Windows systems work.
- **Done when:** the wrapper type-checks for Windows and the safety argument is written
  down.

### P05 · Axum versus Actix bake-off
*[`13_web_frameworks.rs`](../Refreshers/13_web_frameworks.rs) ·
[`examples/axum.rs`](../Refreshers/examples/axum.rs) ·
[`examples/actix-web.rs`](../Refreshers/examples/actix-web.rs) · 90+ min*

- **Build:** the same `GET /users/:id` plus `POST /users` plus error mapping in both
  frameworks (`054 --- simple_router/axum` and `054 --- simple_router/actix` are the starting shapes — the
  actix starter is only a `web::Path` GET and a bodyless POST, so the JSON extractor is
  yours to add), a shared `trait UserStore` injected into both, and the same two tests per
  framework.
- **Break:** port a handler 1:1 and hit the extractor/ownership differences
  (`Data<Arc<_>>` vs `State`, `web::Json` vs `Json`, `Result<_, Error>` vs
  `IntoResponse`); load-test both (`oha` or `wrk`) and state whether the difference is
  meaningful.
- **Explain:** which framework you would pick for a new service and why, how each
  middleware model differs, and what the benchmark does *not* tell you.
- **Done when:** both implementations pass the same tests and the comparison fits one page.

## Six-week schedule

Runs alongside [`practice_plan.md`](practice_plan.md); the "Plan days" column points at that
file's day numbers so nothing has to be renumbered.

| Week | Theme | Drills | ≈ Time | Plan days |
|------|-------|--------|--------|-----------|
| 1 | Language reactivation | W01–W14 (two per day) | 3.5 h | 1–7 |
| 2 | Ownership, traits, errors | S01, S02, S03, S05, S07, D01, D05 | 4–4.5 h | 8–14 |
| 3 | Concurrency and async | S04, S08, S09, S10, D02, D03, X04 | 4.5–5 h | 15–21 |
| 4 | Backend, tooling, measurement | D09, D10, D11, D12, D13, S11 | ≈5 h | 22–28 |
| 5 | Systems, unsafe, deployment | X01, X02, X03, X05, X06, D06, D14 | ≈7.5 h | 29–30 + overflow |
| 6 | Spaced re-derivation | S06, S12, D07, X09 + 3 weakest re-run unaided | ≈4.5 h | after day 30 |

Cadence: **seven sessions per week** — one drill on each weekday, two at the weekend — and
the block length does the adjusting: 15 minutes in week 1, 45–60 in weeks 2–4, 60–90 in
week 5. If a week slips, drop from the bottom of that week's list; never drop the week-6
re-derivation, that is where fixation actually happens.

### 20-hour route (P0/P1 only)

When there is no time for the full catalogue, this subset carries the highest signal in
17.5–20 hours — 17.5 if every deep block stops at its stated minimum, 20 if they run long:

1. **Warm-ups, 2 h:** W01, W02, W03, W04, W05, W08, W09, W10.
2. **Standards, 3 h:** S01, S02, S04, S10, S11, S12.
3. **Deep, 8–11 h:** D01, D02, D03, D04, D05, D06, D09, D10, D11, D12, D14.
4. **Systems, 4–4.5 h:** X01, X04, X05, X09.

The P block is excluded on this route; it is P2/P3 by design.

## Re-verification rules

Every drill is re-run, not re-read. Use the same commands everywhere so results stay
comparable.

```sh
# inside any exercise crate: lints, formatting, tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test

# a single-file drill with no crate
rustc --edition 2024 -D warnings -g drill.rs -o /tmp/drill && /tmp/drill

# undefined behaviour inside unsafe code (needs a nightly toolchain)
rustup toolchain install nightly --component miri
cargo +nightly miri test

# dependency hygiene
cargo audit && cargo outdated

# "did that abstraction cost anything?" — save a baseline before changing code
cargo bench -- --save-baseline before
```

Log one line per drill — this is the only artefact that proves fixation:

```
2026-03-04  D06  SparseVec        surprise: drop_in_place + slice drop = double free (Miri caught it)
2026-03-06  D06  re-run D+2       from scratch, no notes: passed once the invariant list was written first
2026-03-11  D06  re-run D+7       passed; kept the three Miri reports in NOTES.md
```

Rules:

- **D+2 and D+7 re-runs are unaided.** No `Refreshers`, no previous solution. If it does
  not compile from memory, that *is* the finding.
- A drill counts as done only when the "Break" step produced a diagnostic you can explain
  — an error code, a Miri report, a deadlock, a benchmark that lied. A green build alone
  means you typed, not learned.
- Keep the diagnostics (rustc errors, Miri reports, sanitizer output, `cargo tree` diffs)
  in the file as comments; they are the highest-value part of the notes.
- Re-run the week-6 set once a quarter; anything rusty goes back into rotation.

## Reverse index — chapter to drill

| Refreshers file | Drills |
|-----------------|--------|
| `00_basics.rs` | W01, W02, S01 |
| `01_ownership.rs` | W03, W04, W05, X01 |
| `02_stdlib_basics.rs` | W02, S03, S07, D01 |
| `03_memory_types.rs` | W06, X01, P04 |
| `04_functions.rs` | W07 |
| `05_traits_generics.rs` | W08, S01, S06, S07 |
| `06_error_handling.rs` | W09, D05, X09 |
| `07_concurrency.rs` | S04, S08, D02, X02, X03, X04 |
| `08_async.rs` | S09, S10, X05, P01 |
| `09_iter_closures.rs` | W10, W11, S05 |
| `10_tools.rs` | W13, W14 |
| `11_unsafe.rs` | W14, D06, X06, X07, X10, P04 |
| `12_macros.rs` | D07, D08, P02 |
| `13_web_frameworks.rs` | D09, P05 |
| `14_advanced_testing.rs` | S11, D13, P03 |
| `15_error_handling_strategies.rs` | S02, X09 |
| `16_design_patterns.rs` | S06, S12, D01, D05 |
| `17_database_integration.rs` | D10 |
| `18_observability.rs` | D11 |
| `19_deployment_production.rs` | D04, D14, X10 |
| `20_cli_applications.rs` | D12 |
| `21_tokio_deep_dive.rs` | S09, D03, D04, X05, X08, P01 |
| `_rust_review.rs` | W03, S10, X02 |
| `examples/axum.rs` | D09, P05 |
| `examples/actix-web.rs` | P05 |
| `examples/async.rs` | S09, X05 |
| `examples/ffi.rs` | X07 |
| `modules/` | W12 |
| `play/` | W13 |

Drill IDs are stable. If you restructure this file, keep the IDs and update the
cross-references in [`exercises.md`](exercises.md) (table B) and
[`readiness_scorecard.md`](readiness_scorecard.md) (theory-fixation section).

