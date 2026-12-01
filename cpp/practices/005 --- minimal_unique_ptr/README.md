# 005 — Minimal `unique_ptr`

## Problem

Own one object, exactly. That means: no copy, a move that transfers, a destructor that frees,
and `reset`/`release` behaving as the standard ones do — while staying **one pointer in size**,
because every byte of state on a smart pointer is a byte paid by every user.

## Interface

```cpp
template <class T>
class UniquePtr {
    constexpr UniquePtr() noexcept;
    explicit constexpr UniquePtr(T*) noexcept;
    ~UniquePtr();                                   // deletes
    UniquePtr(const UniquePtr&) = delete;           // sole ownership
    UniquePtr& operator=(const UniquePtr&) = delete;
    UniquePtr(UniquePtr&&) noexcept;                // nulls the source
    UniquePtr& operator=(UniquePtr&&) noexcept;     // deletes the target's old value
    UniquePtr& operator=(std::nullptr_t) noexcept;

    [[nodiscard]] T* get() const;  T& operator*() const;  T* operator->() const;
    [[nodiscard]] explicit operator bool() const;
    [[nodiscard]] T* release() noexcept;            // gives up ownership
    void reset(T* = nullptr) noexcept;              // deletes, then takes
    void swap(UniquePtr&) noexcept;
};
```

## Why this design

1. **Two `= delete`s are the whole safety argument.** Everything else is convenience; the
   copy operations are what would create two owners and a double `delete`.
2. **`sizeof(UniquePtr<T>) == sizeof(T*)` is asserted, not described.** No deleter type, no
   stored state: the moment someone adds a debug member, the `static_assert` fails. This is the
   same reasoning that makes `indexmap`-style containers store a `hashbrown` table instead of
   a separate hash array.
3. **`reset` assigns before it deletes.** `T* old = std::exchange(pointer_, pointer); delete
   old;` — the owner already holds the new value while the destructor of the old object runs,
   which matters because a destructor is allowed to call back into the owner.
4. **`explicit operator bool`.** Implicit conversion to `bool` lets `if (p1 == p2)` compare
   pointers to bools; `explicit` forces `if (p)` or `static_cast<bool>(p)` and keeps
   `p1 == p2` comparing addresses.
5. **The vector test is the acceptance test.** `std::vector<UniquePtr<int>>` only relocates by
   move when the move is non-throwing — the same requirement as item 001's `Buffer`.

## Complexity

| | |
|---|---|
| construction, move, `release` | O(1) |
| `reset`, destruction | O(1) plus the destructor of `T` |
| size | one pointer, `static_assert`ed |

## What breaks

- **`reset(get())` is not guarded.** It stores the pointer it is about to free — the same
  hazard `std::unique_ptr::reset` has. The first version of this item *asserted* that
  self-reset was safe; it is not, and the test was wrong, not the code.
- **No deleter support** (arrays, `fclose`, custom allocators). That is item 002's `File` and
  the standard `unique_ptr<T, D>`; a deleter would double the size, which is the trade this
  item deliberately refuses.
- **`make_unique` is absent**, so callers write `UniquePtr<T>(new T)`. The exception-safety
  argument for `make_unique` (no leak between `new` and the constructor) therefore does not
  apply to this type.
- **`const UniquePtr<T>` gives `T*`, not `const T*`**, exactly like `std::unique_ptr`: constness
  does not propagate through the pointer.

## Drills

[`W10`](../../README.md#w10--newdelete-discipline),
[`S10`](../../README.md#s10--operator-set-for-a-value-type) in
[§5](../../README.md#5-theory-drills).

## Provenance

From `examples/Performance/shared_ptr.cpp` and `examples/ptr_wrapper.cpp`: a hand-rolled
pointer wrapper that made the pointer copyable and had no `release`/`reset` pair. Now seven
tests, five `static_assert`s, and a size assertion.
