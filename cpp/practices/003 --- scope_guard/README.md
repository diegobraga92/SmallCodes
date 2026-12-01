# 003 — Scope guard

## Problem

Run a cleanup action when a scope ends, for *every* way a scope can end: fall-through,
`return`, `break`, or an exception unwinding through it — without writing the same cleanup
line at each exit.

## Interface

```cpp
template <class Action>
class ScopeGuard {
    explicit ScopeGuard(Action action) noexcept;   // stores, armed
    ~ScopeGuard();                                 // runs the action unless disarmed
    ScopeGuard(const ScopeGuard&) = delete;        // running it twice is the bug
    ScopeGuard(ScopeGuard&&) noexcept;             // transfers, disarms the source
    ScopeGuard& operator=(ScopeGuard&&) = delete;
    void dismiss() noexcept;                       // the commit path
    [[nodiscard]] bool armed() const noexcept;
};

template <class Action>
[[nodiscard]] ScopeGuard<Action> make_scope_guard(Action action) noexcept;
```

## Why this design

1. **Templated on the action, not `std::function<void()>`.** No type erasure, no allocation,
   no indirect call: the whole guard optimises to the inlined body plus a `bool`. The cost of
   the alternative shows up in every scope of a hot loop.
2. **Move-only, and moving disarms the source.** Two armed guards holding one action run it
   twice; `std::exchange(other.armed_, false)` makes the transfer exactly-once. Move
   *assignment* is deleted: a guard's identity is its scope, and overwriting one would either
   fire the old action early or drop it silently.
3. **`dismiss()` is the success path.** A guard that always rolls back is a special case; the
   useful shape is "roll back unless we reach the end", which is `commit_or_rollback` in the
   tests: three exits, one `dismiss()`, zero duplicated cleanup.
4. **The destructor must not throw.** Destructors are implicitly `noexcept`, so an action that
   throws calls `std::terminate`. That is deliberate: cleanup failing must not mask the
   exception already in flight. The action is therefore modelled as `noexcept` in the docs and
   the tests use `noexcept` actions (`Increment::operator()`).

## Complexity

| | |
|---|---|
| construction | O(1), no allocation (`sizeof(Action) + 1` bytes on the stack) |
| scope exit | O(action) |
| `dismiss`, move | O(1) |

## What breaks

- **A `const` guard cannot be dismissed** — `dismiss()` is non-const, so a `const auto guard`
  fails to compile the moment you add a commit path. The tests hit this and now say why.
- **LIFO order is destruction order, not declaration order** — inner guards run first, and
  guards declared *before* a resource can run *after* the resource is destroyed. Declaring a
  guard after the thing it cleans up is the whole contract.
- **`std::uncaught_exceptions()` is not used here.** Rolling back only on exceptions (rather
  than on every early return) needs `std::uncaught_exceptions()` compared against the value
  captured at construction; that variant is not implemented.
- **Not a substitute for `std::unique_ptr` with a deleter.** For "free this pointer" the
  dedicated owner is clearer; the guard is for actions without a resource type.

## Drills

[`S03`](../../README.md#s03--lambda-capture-matrix) in [§5](../../README.md#5-theory-drills).

## Provenance

Built from `S03` (RAII beyond `unique_ptr`) rather than from an existing snippet — the ladder
had no scope-guard code to retrofit. Six tests: normal exit, dismissal, exception unwinding,
LIFO nesting, move transfer, and the commit/rollback idiom.
