# 010 — `shared_ptr` from scratch

**Time:** 60 min · **Topics:** smart-pointers, reference-counting, atomics, raii

## Problem

Implement `ladder::SharedPtr<T>` and `ladder::WeakPtr<T>` without using
`std::shared_ptr`, `std::weak_ptr`, or `std::enable_shared_from_this`.

Requirements:

- Shared ownership with an atomic strong count; the object is destroyed once,
  when the last strong owner goes away.
- Copy increments, move transfers ownership, `reset()` releases, `use_count()`
  reports the current strong count.
- `WeakPtr<T>` observes without owning: `lock()` returns an empty `SharedPtr`
  once the object is dead; `expired()` reports that state.
- The control block must outlive the object while weak references exist, and
  must be freed after the last weak reference drops.
- `make_shared<T>(args...)` constructs an object and returns a `SharedPtr<T>`.

## Follow-ups

- Why must the decrement in `release()` use acquire-release ordering?
- What is the race in `WeakPtr::lock()` and how does the optimistic
  `fetch_add` + rollback handle it?
- How does `std::make_shared` avoid the second allocation?

## Examples

```cpp
auto owner = ladder::make_shared<std::string>("hello");
ladder::WeakPtr<std::string> weak(owner);
auto copy = owner;        // use_count() == 2
copy.reset();             // use_count() == 1
owner.reset();            // weak.expired() == true
```

## Deliverable

Implement the header-only types in `shared_ptr_from_scratch.hpp` (the starter
declares the public API). The tests in `tests.cpp` are the contract.

```sh
cd "cpp/practices/010 --- shared_ptr_from_scratch"
cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
```

## Reference

The full reference implementation, demo and its build live in `solution/`; the
root keeps the starter header and `tests.cpp`. Attempt your own implementation
before opening `solution/`.
