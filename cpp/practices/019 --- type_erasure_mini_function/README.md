# 019 — Type-erased callable (mini `std::function`)

## Problem

Implement a `std::function`-shaped wrapper: one class that can hold *any* callable with a given
signature — a lambda, a function pointer, a hand-written functor, even another `std::function` —
and call it through one uniform `operator()`. The two constraints that make it a design exercise
rather than an exercise in `auto`:

* **Small callables must not allocate.** A lambda capturing one `int` should cost nothing on the
  heap; a lambda capturing 64 bytes should cost exactly one allocation, and moving the wrapper
  afterwards should cost none.
* **The target must survive copies and moves correctly.** State inside a `mutable` lambda belongs to
  the callable, not to the wrapper; a wrapper that stores its target in an inline buffer has to
  re-seat its internal pointer when it moves, or every moved wrapper dangles.

Everything else — `reset`, `swap`, `operator bool`, `target_type`, `target<T>()`, throwing
`bad_function_call` on an empty call — is the surface `std::function` has, and is included because
each member is one more question the type-erasure table has to answer.

## Interface

```cpp
template <class Signature>
class mini_function;

template <class R, class... Args>
class mini_function<R(Args...)> {
public:
    static constexpr std::size_t inline_size  = 3 * sizeof(void*);          // 24 bytes
    static constexpr std::size_t inline_align = alignof(std::max_align_t);

    mini_function() noexcept = default;
    mini_function(std::nullptr_t) noexcept;

    template <class F>
        requires(!std::is_same_v<std::remove_cvref_t<F>, mini_function> &&
                 std::is_invocable_r_v<R, std::remove_cvref_t<F>&, Args...>)
    mini_function(F&& function);                    // the perfect-forwarding constructor

    mini_function(const mini_function&);
    mini_function(mini_function&&) noexcept;
    mini_function& operator=(const mini_function&);
    mini_function& operator=(mini_function&&) noexcept;
    ~mini_function();

    R operator()(Args... args) const;               // throws bad_function_call when empty

    bool empty() const noexcept;
    explicit operator bool() const noexcept;
    void reset() noexcept;
    void swap(mini_function& other) noexcept;

    const std::type_info& target_type() const noexcept;
    template <class F> F* target() noexcept;
    template <class F> const F* target() const noexcept;

    static std::size_t allocations() noexcept;      // heap targets constructed so far
    static void reset_allocations() noexcept;
};

template <class F>
mini_function(F) -> mini_function<typename detail::signature_of<std::remove_cvref_t<F>>::type>;
```

The erased layer, which is the whole mechanism:

```cpp
namespace detail {
template <class R, class... Args>
struct ops {                                        // one table per (target type, signature)
    R (*invoke)(void*, Args&&...);
    void (*destroy)(void*, bool heap) noexcept;
    void* (*move_into)(void* destination, void* source) noexcept;
    void* (*copy_into)(void* destination, const void* source);   // nullptr: not copyable
    const std::type_info* type;
};

template <class F, class R, class... Args>
inline constexpr ops<R, Args...> ops_for{ /* five lambdas, one per slot */ };
}
```

## Why this design

**Type erasure is a table, not a type.** `mini_function<R(Args...)>` has exactly three data members
— a table pointer, a target pointer and a 24-byte buffer — and never mentions the callable it holds.
The callable appears only in `ops_for<F, R, Args...>`, a *variable template*: one `ops` object per
(target type, signature) pair, emitted once per instantiation and folded by the linker across
translation units. This is the structure `std::function` uses (libstdc++ calls the pointers
`_M_manager`/`_M_invoker`, libc++ hides them in `__base`), and writing it once is what stops the
library's version looking like magic.

**The table has five slots because those are the five runtime questions.** Invoke it, destroy it,
move it into a buffer, copy it, name its type. Every member of `std::function` maps onto one of
them; `target<T>()` is *only* possible because the table carries a `type_info`.

**Storage is decided by the model, not by the wrapper.** `copy_into` constructs either in the buffer
it was handed or on the heap, because only the model knows `sizeof(F)`. The wrapper classifies the
result with `target_ == buffer_` — one pointer comparison, no flag — and the same comparison decides
the `heap` argument to `destroy`.

**The inline gate has three conditions, not one.** `fits_inline<F>` requires `sizeof(F) <= 24`,
`alignof(F) <= alignof(std::max_align_t)`, *and* `is_nothrow_move_constructible_v<F>`. The third is
easy to forget and matters most: the move constructor is `noexcept`, so moving a target with a
throwing move constructor inside the buffer would call `std::terminate`. The test
`test_throwing_move_goes_to_the_heap` stores a **one-byte** callable on the heap to pin that rule.

The alignment clause, by contrast, is documentation rather than a decision: `sizeof(F)` is always at
least `alignof(F)`, so with a 24-byte buffer and 16-byte `max_align` alignment, an over-aligned type
is already excluded by the size test. It stays because it names the invariant the buffer depends on.

**Heap allocation goes through C++17 aligned new when the target needs it.** `::operator new(size)`
guarantees only `alignof(std::max_align_t)` alignment, so a callable declared `alignas(32)` must use
`::operator new(size, std::align_val_t{alignof(F)})` — with the matching aligned `delete` in the
destroy slot, because an allocation must be released by the function that made it. This path exists
because over-aligned callables *do* reach the heap: an over-aligned object is at least as large as
its alignment, so it never fits a 24-byte buffer.

**Moving re-seats the pointer; it does not copy it.** For an inline target, `target_` points into
the object's own `buffer_`. The move path calls `move_into(buffer_, other.target_)`, which
constructs in the destination, destroys the source, and then zeroes the source so its destructor
does nothing. For a heap target the pointer is simply stolen and no allocation happens — which is
why `allocations()` does not move when a heap-held wrapper is moved.

**Perfect forwarding is load-bearing twice.** The constructor forwards `std::forward<F>` into
`std::construct_at` (or into `::operator new` + `construct_at`); without it, an rvalue argument is
copied. And `operator()` forwards `std::forward<Args>(args)...` into the invoke slot, so a
`std::string` parameter arrives by move rather than by copy. Both are counted rather than asserted
in prose: `Counting` records copies and moves of the *callable*, and `check_eq` on those counters
fails the moment the forward disappears.

**`operator()` is `const` and invokes through `void*`.** The invoke slot takes a non-const pointer
so that a `mutable` lambda — whose `operator()` is non-const — stays callable from a `const`
wrapper. That is what `std::function` does, and it is why `[n = 0]() mutable` works at all. A
`const void*` slot instead rejects every mutable lambda with a "passing `const lambda` as `this`"
error, which is a confusing way to learn this.

**Copying a move-only target yields an empty function.** The copy slot is `nullptr` for a target
that is not copy-constructible, and the copy constructor turns that into an empty function rather
than an exception. That choice lets `mini_function` hold a lambda capturing a `unique_ptr`, which
`std::function` cannot do at all — it stops the build with `static assertion failed: std::function
target must be copy-constructible` (libstdc++ 15, `std_function.h:441`). The price is silent state
loss on copy; the drills argue the alternative, which is a `static_assert` in the constructor and no
copy slot at all.

**Copy assignment copies through a temporary.** `mini_function copy(other); *this = std::move(copy);`
gives the strong exception guarantee — a throwing target copy leaves `*this` untouched — at the price
of never reusing an existing heap block. Reuse is a drill, not a feature.

**CTAD is a pattern match on `operator()`.** `signature_of<F>` reads `R(C::*)(Args...) const` and
peels the class and the cv-qualifiers off, so `mini_function twice = [](int v) { return v * 2; };`
needs no template argument. A generic lambda has no single `operator()` to inspect, so deduction
fails with `invalid use of incomplete type 'struct detail::signature<...lambda(auto:7)>'`: the
primary template is declared and deliberately left undefined so that the error names the problem.

## Complexity

| operation | time | allocations |
|---|---|---|
| construct, inline target (≤ 24 B, nothrow-movable, not over-aligned) | O(1) | 0 |
| construct, large / over-aligned / throwing-move target | O(1) | 1 |
| call | one indirect call + the target's own work | 0 |
| copy, inline target | O(1) | 0 |
| copy, heap target | O(1) | 1 |
| copy *assignment* | O(1) | 1 (through the temporary) |
| move, either kind | O(1) | 0 |
| `reset()` / destructor | O(1) | −1 if the target is on the heap |
| `target_type()`, `target<F>()`, `operator bool` | O(1) | 0 |
| `swap` | three moves | 0 |

`sizeof(mini_function<int(int)>) == 48`: 8 bytes table, 8 bytes target pointer, 24 bytes buffer, and
8 bytes padding up to the 16-byte alignment. `std::function<int(int)>` is 32 bytes on the same
compiler: it spends its size on bookkeeping and keeps a smaller inline buffer — 16 bytes in
libstdc++ 15, measured by counting `operator new`: an 8-byte and a 16-byte capture allocate nothing,
a 24-byte capture allocates once. Neither number is specified by the standard: the small-buffer
optimisation is not required, and neither is the size.

## What breaks

Each of these was applied to this file and observed, not imagined. The counts are from this build
(GCC 15, `-std=c++23`, x86-64 Linux).

- **Drop the `std::forward` in the constructor.** It still compiles for copyable targets, and the
  counting tests fail: `FAILED: 5 failure(s)` — a prvalue now counts one copy and zero moves, and
  `Counting`'s moved-from marker is never set. For a move-only target the mutation does not even
  build: `no matching function for call to 'construct_at(MoveOnly*, MoveOnly&)'`.
- **Make the invoke slot take `const void*`.** Every `mutable` lambda stops compiling:
  `no match for call to '(const {anonymous}::test_copy_semantics_are_independent()::<lambda()>) ()'`.
  The whole `[n = 0]() mutable` idiom is rejected by a change that looks like extra const-correctness.
- **Skip `std::destroy_at` in the destroy slot.** Nothing misbehaves at runtime; the leak shows up
  only under LeakSanitizer: `Direct leak of 201 byte(s) in 1 object(s)` for a lambda capturing a
  200-character `std::string`.
- **Skip the empty check in `operator()`.** Not a throw, and not a crash at the call site:
  `runtime error: member access within null pointer of type 'const struct ops'`, immediately followed
  by `AddressSanitizer: SEGV on unknown address 0x000000000000`. A null vtable pointer and UB is the
  default behaviour; the exception is the feature.
- **Byte-copy the wrapper instead of calling `move_into`.** `test_move_re_seats_an_inline_target`
  shows the target's address *changes* when the wrapper moves, so a `memcpy` leaves `target_`
  pointing into the source object: the moved-to wrapper calls a target its source already destroyed,
  and the source's destructor destroys it a second time.
- **Swap the three members instead of moving three times.** Same root cause, other direction: after
  `std::swap(a.target_, b.target_)` each pointer refers to the *other* object's buffer, so the next
  destructor destroys one target twice and the other never. `swap` is three moves for that reason.
- **Use plain `::operator new` for an over-aligned target.** The standard promises only
  `alignof(std::max_align_t)`, so an `alignas(32)` callable can land on a 16-byte boundary; UBSan
  then reports `member access within misaligned address ... which requires 32 byte alignment`
  (reproduced with a forced 16-mod-32 pointer). On this machine the mutated build passed **12 runs
  out of 12** because glibc returned a 32-aligned block every time: the bug is real and usually
  invisible.
- **Drop the nothrow-move condition from `fits_inline`.** A target whose move constructor throws now
  lives in the buffer, and the wrapper's `noexcept` move calls `std::terminate` — no unwinding and no
  diagnostic beyond the terminate message.
- **Build with `-fno-rtti`.** The `type_info*` slot disappears, taking `target<T>()` and
  `target_type()` with it. The replacement is an address-unique token
  (`[] { static const char token; return &token; }()`), which is one of the drills.

## Drills

**D02 · Perfect forwarding factory** (45 min). `test_forwarding_into_storage` is the reduced form of
this drill: the constructor is a factory that forwards into an `ops` model's `construct_at`.

- write `make_widget(Args&&...)` forwarding into a `Widget` constructor, then give `mini_function` the
  same shape with a `make_from(Args&&...)` factory;
- add the `f(T)` / `f(T&&)` overload pair that logs which value category arrived, plus a
  `forward_and_log<T>` that prints the deduced `T` — compare the deduced `T` for `Counting&` and for
  `Counting` in the existing test;
- write down the copy/move table this file asserts (prvalue → 0 copies/1 move, lvalue → 1/0,
  `std::move(lvalue)` → 1/0), then delete the `std::forward` and refill the table from the failure
  output;
- **break it:** `return std::move(local);` in a function that builds a `Widget`, and show with the
  same counters that the move constructor runs where elision had run nothing.

**S03 · Lambda capture matrix** (30 min). Every capture form can be stored in a `mini_function`; the
interesting part is what copying the *wrapper* then does.

- store one callable per form: `[=]`, `[&]`, `[n = 0]() mutable`, move-capture
  `[p = std::move(owning_ptr)]`, and an IIFE-built lookup table;
- assert the difference after copying the wrapper: the value copy diverges
  (`test_copy_semantics_are_independent`), the reference copy shares, and the move-capture target
  makes the wrapper uncopyable-but-usable, with the copy coming back empty;
- **break it:** capture a local by reference in a lambda that outlives it, then call it — ASan reports
  `stack-use-after-scope`, the same class of bug a `std::function` member holding `[&]` produces in
  production code;
- note what CTAD cannot do: a generic lambda has no single `operator()`, so
  `mini_function f = [](auto x) { return x; };` fails with `invalid use of incomplete type 'struct
  detail::signature<...lambda(auto:7)>'` and the signature has to be spelled out.

**Re-derivation drills.** (a) Reuse the heap block in copy assignment when both sides are on the
heap: `allocations()` drops from 3 to 2 in `test_heap_target_allocates_once`, at the cost of the
strong guarantee unless the target's copy constructor is `noexcept`. (b) Reimplement the type token
without RTTI and port `target<T>()` to it. (c) Delete the copy constructor, drop the copy slot, and
rename the class `move_only_function`: the move-only test passes unchanged and the copy test stops
compiling instead of returning an empty function — the trade the next reader should have in front of
them. (d) Find the largest capture that still avoids the heap and compare with `std::function` on the
same compiler (24 bytes versus 16 here). (e) Time 10⁷ calls through `mini_function<long(long)>`,
`std::function<long(long)>` and a direct lambda with `std::chrono::steady_clock` — in a scratch file,
not in `--selftest`, which has to stay deterministic.

## Provenance

Ladder row **`cpp` 019** — `type_erasure_mini_function`, tier *T2 abstraction*, priority P2, box
45–60 min, `action = "new"`, drills `D02` + `S03`. The row's `source` is
`refreshers/23_advanced_templates.cpp`; that file is 2471 lines of expression templates (five
repeated sections on `VecExpression`, CRTP-style operator forwarding, lazy evaluation) and contains
no type-erasure or `std::function` material — `grep -n 'std::function'` finds nothing there. The
citation is a *topic* pointer, not a seed, so nothing was ported: the design is written from
`[func.wrap.func]` and libstdc++'s implementation, and the two assigned drills supply the
surrounding material (D02 value-category counting, S03 capture semantics).

Facts pinned while writing this item, each re-checkable in one command:

- libstdc++ 15 inlines `std::function` targets up to 16 bytes and allocates at 24 (measured by
  replacing `operator new` and counting); `sizeof(std::function<int(int)>) == 32`.
- `std::function` refuses a move-only target at compile time with
  `static assertion failed: std::function target must be copy-constructible`
  (`bits/std_function.h:441`).
- The mutation results quoted under *What breaks* — 5 failing assertions without `std::forward`,
  `Direct leak of 201 byte(s)`, `SEGV on unknown address 0x000000000000`, and 12 out of 12 passing
  runs without the aligned allocation — come from mutated copies of this file.
- `--selftest` runs 13 test groups and prints `ok: 0 failure(s)`; the demo prints the pipeline
  `5 → 6 → 18 → 14`, `sizeof` 48 versus 32, and `small target: 0 allocation(s)` /
  `large target: 1 allocation(s)`.
