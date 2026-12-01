# 060 · Plugin system on trait objects

A registry holds plugins of *different types* in one collection, finds them by name, chains them in a deterministic
order, and is safe to share across threads — the case where a trait object is the right tool and the erasure is the
point.

## Problem

- `Plugin: Send + Sync` — `name() -> &'static str`, `transform(&str) -> Result<String, PluginError>`.
- `Registry` — `register`, `names`, `len`, `is_empty`, `get`, `run`, `run_all`, `concrete_type`.
- `RegistryError::Duplicate` for registration; `RunError::{Unknown, Plugin}` for running.
- Chain semantics: registration order, stop at the first failure.

## Interface

```rust
pub trait Plugin: Send + Sync {
    fn name(&self) -> &'static str;
    fn transform(&self, input: &str) -> Result<String, PluginError>;
}
pub struct PluginError { pub plugin: &'static str, pub why: String }
pub enum RegistryError { Duplicate(&'static str) }
pub enum RunError { Unknown(String), Plugin(PluginError) }

pub struct Registry { plugins: Vec<Box<dyn Plugin>>, index: BTreeMap<&'static str, usize>, concrete: Vec<&'static str> }
impl Registry {
    fn register<P: Plugin + 'static>(&mut self, plugin: P) -> Result<(), RegistryError>;
    fn names(&self) -> impl Iterator<Item = &'static str> + '_;
    fn get(&self, name: &str) -> Result<&dyn Plugin, RunError>;
    fn run(&self, name: &str, input: &str) -> Result<String, RunError>;
    fn run_all(&self, input: &str) -> Result<String, PluginError>;
    fn concrete_type(&self, name: &str) -> Result<&'static str, RunError>;
}
```

## Why this design

1. **`Vec<Box<dyn Plugin>>` is the only storage that matches the requirement.** A generic `Registry<P: Plugin>` can hold
   exactly one implementation type; the registry's whole job is holding several it never heard of. So the type is erased
   at that one boundary and nowhere else — `run_all` still calls `transform` through the vtable, which is the cheapest
   thing that can work for "N unknown behaviours".
2. **`Send + Sync` are supertraits, not bounds on `register`.** A bound on `register` would let a non-`Sync` plugin into
   a registry that later fails to cross a thread; the supertrait makes the obligation the implementor's from the first
   line, and `a_registry_is_shared_across_threads` (four threads, 100 calls) pins it at the use site.
3. **`&self` on `transform` forces state into the plugin.** A `&mut self` signature would need the registry to hand out
   exclusive access, which serialises every plugin behind one lock — a registry that cannot be shared. `Counting` keeps
   its counter in an `Arc<AtomicUsize>` and the test asserts the exact count, so "interior mutability, not `&mut`" is
   demonstrated rather than asserted.
4. **Two error enums, because "no such plugin" and "the plugin failed" are different bugs.** Collapsing them (the first
   draft returned `RegistryError::Unknown(PluginError.plugin)`) reported a plugin's *own name* as if the caller had
   mistyped it — a 500 logged as a 404. `RunError::Unknown` owns the requested `String`; `RunError::Plugin` carries the
   stage that failed. The split is visible in the demo: `Err(Unknown("nope"))` versus a `PluginError` with
   `plugin: "require_long"`.
5. **Duplicate names are refused, not shadowed.** `run("upper", …)` must resolve to exactly one behaviour; shadowing
   makes the result depend on registration order across crates, which is unreproducible in production. `register`
   returns `Err(Duplicate)` and keeps the original.
6. **The chain stops at the first failure.** `run_all` is a pipeline: feeding a half-transformed string to the next
   plugin turns one failure into two, with the second plugin's error masking the first. The test asserts the plugin
   *after* the failure saw zero calls.
7. **The concrete type is captured at registration, because the erasure is total.** Measured: `type_name_of_val` on a
   `&dyn Plugin` answers `dyn trait_object_plugin_system::Plugin`, not `Uppercase`. So `register` — where `P` is still
   concrete — stores `type_name::<P>()`, and `concrete_type` reports it. That is the honest version of "trait objects
   lose the type": you can have the name, but only if you write it down at the boundary. Real downcasting (`Any` +
   `&dyn Plugin` → `&dyn Any`) is deliberately avoided: nothing here needs to call an inherent method, so nothing needs
   the type back.

## Complexity

| operation | time | space |
|---|---|---|
| `register` | O(log n) — one `BTreeMap` insert, one `Vec` push (amortised O(1)) | O(1) per plugin + 16 B for the name |
| `get` / `run` | O(log n) lookup + one indirect call | O(1) |
| `run_all` | O(n) plugin calls + O(total input length) copies | O(output) |
| `names` | O(n) | O(1) |

`run_all` allocates a new `String` per stage. That is the cost of `transform(&str) -> String`: a plugin may widen its
input, so it cannot borrow. An in-place refactor (`transform(&mut String)`) trades the allocation for every plugin
having to be careful about aliasing, which is why the `String`-returning signature is the common one.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A generic `Registry<P: Plugin>` | only one plugin type can ever be stored; the "registry" is a variable | `Vec<Box<dyn Plugin>>`; `one_vec_holds_three_different_types` |
| `Send + Sync` added later as a `register` bound | the type checks until someone shares the registry, then the bound propagates to every caller | supertraits; `a_registry_is_shared_across_threads` |
| `transform(&mut self)` | the registry must own the plugin exclusively, so it cannot be shared or run concurrently | `&self` + `Arc<AtomicUsize>`; `a_stateful_plugin_keeps_its_state_between_calls` |
| Collapsing "unknown plugin" into "plugin failed" | a plugin's own name is reported as a caller typo (a 500 logged as a 404) | `RunError` has two variants; `an_unknown_name_is_its_own_error` |
| Shadowing a duplicate name | behaviour depends on registration order across crates | `Err(Duplicate)`; `a_duplicate_name_is_refused` |
| Continuing a chain after a failure | the second plugin's error masks the first, on data that was never valid | `run_all` returns early; `the_chain_stops_at_the_first_failure` |
| `concrete_type` via `type_name_of_val` on the `dyn` | prints `dyn …Plugin` for every plugin — the name of the *erased* type | capture in `register`; the same assertion runs in `the_concrete_type_is_still_recoverable_for_diagnostics` |
| Registering a borrowed plugin | `P: 'static` is required for `Box<dyn Plugin + 'static>` — a `&Plugin` will not compile | the `'static` bound on `register` |

## Follow-ups

- **Downcasting when it is genuinely needed.** `fn as_any(&self) -> &dyn Any` on the trait (or `Plugin: Any` plus the
  now-stable trait upcast) lets a caller recover the concrete type and call inherent methods. It costs a vtable slot per
  plugin and a `TypeId` comparison at every call site — worth it only for extension points that need configuration
  hooks, not for data paths.
- **Isolation.** A panic inside `transform` unwinds through the registry; `catch_unwind` per plugin (plus
  `AssertUnwindSafe`) would keep one bad plugin from taking the pipeline down.
- **Registration from configuration.** A `Box<dyn Plugin>` needs a constructor table (`HashMap<&str, fn() -> Box<dyn
  Plugin>>`) because a `dyn` type cannot be named by a string in a config file — the same shape item `009` uses for its
  dispatch table.
- **Dynamic loading.** `libloading` + `#[no_mangle] extern "C" fn plugin_entry()` returning a `Box<dyn Plugin>` is the
  real plugin story; it needs the `cdylib` crate type and a stable ABI, which is why it is not in this crate.
- **Cost of the vtable.** One indirect call per plugin, per call. For a hot path with a single implementation, generator
  code or a generic `apply<P: Plugin>` avoids it — the trade item `046` measures for its forwarding wrapper.

## Drills

**S06 · Traits, generics and object safety.** Exercise: add `fn transform_all<F: Fn(&str)>(&self, f: F)` to `Plugin` and
watch the `Box<dyn Plugin>` coercion fail with the object-safety error; then remove it and add `fn as_any(&self) ->
&dyn Any` instead, and use `downcast_ref::<Uppercase>()` from a test. Predict which of the eight tests needs changing
before running them.

## Provenance

No seed snippet, `action = new`. The registry shape is the "plugin table" the backend sketch (`system_backend_prep`,
items `052`/`058`) kept promising and never needed; the concrete-type capture exists because the first implementation
used `type_name_of_val` and the test printed `dyn …Plugin` — the failure is kept as an assertion instead of deleted.
Written for this item.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
