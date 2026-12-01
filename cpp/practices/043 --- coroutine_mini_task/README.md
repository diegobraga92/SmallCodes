# 043 · C++20 coroutine mini task

A `Task<T>` in 120 lines: lazy on creation, chainable with `co_await`, exceptions stored in the promise and
rethrown at the await site, frames destroyed by the task's destructor — and no scheduler, which the README says
out loud rather than implying an executor it does not have.

## Problem

- `Task<T>` is a coroutine return type: `promise_type` provides `get_return_object`, `initial_suspend`
  (`suspend_always`, so the body is lazy), `final_suspend` (`suspend_always`, so the promise outlives the body),
  `return_value`, and `unhandled_exception`.
- `co_return value` stores into the promise; `co_await other_task` runs the child to completion and yields its
  value; an exception in the child is rethrown at the parent's `co_await`.
- `run(task)` drives a lazy task to completion on the calling thread and returns its value (or rethrows).
- `Task` is move-only: the frame is destroyed exactly once, by `~Task`. `take()` moves the value out and refuses
  to hand it out twice.
- `frame_allocations()` counts `promise_type::operator new` calls, so "the frame is heap allocated" is a
  measurement: one invocation, one frame, unless the compiler elides it.

## Interface

```cpp
inline std::size_t& frame_allocations() noexcept;   // counted frame allocations

template <class T>
class Task {
public:
    struct promise_type {
        std::optional<T> value;
        std::exception_ptr error;
        [[nodiscard]] Task get_return_object() noexcept;
        [[nodiscard]] std::suspend_always initial_suspend() const noexcept;  // lazy
        [[nodiscard]] std::suspend_always final_suspend() const noexcept;    // frame outlives the body
        void return_value(T result);
        void unhandled_exception() noexcept;
        static void* operator new(std::size_t bytes);                        // counted
        static void operator delete(void* pointer) noexcept;
    };

    Task(Task&&) noexcept;                     // move-only: one owner per frame
    ~Task();                                   // destroys the frame
    [[nodiscard]] bool done() const noexcept;
    void resume() const;                       // drives the frame
    [[nodiscard]] T take();                    // moves the value out, or rethrows

    // awaiter interface
    [[nodiscard]] bool await_ready() const noexcept;
    void await_suspend(std::coroutine_handle<> parent) const;   // resume child, then parent
    [[nodiscard]] T await_resume();
};

template <class T>
[[nodiscard]] T run(Task<T> task);
```

## Why this design

1. **`initial_suspend` is `suspend_always` because a task has to be buildable before it runs.** A created task
   that starts running immediately has already begun its side effects at the call site, which makes passing one
   around a race. The test proves the laziness: `touched == 0` after construction, `1` after `run`.
2. **`final_suspend` is `suspend_always` because the value has to outlive the body.** With `suspend_never` the
   frame is destroyed the instant the coroutine returns, and `take()` reads freed memory. The price is that the
   frame is destroyed by `~Task` instead — and that is exactly why `Task` is move-only: two owners, two
   `destroy()` calls, one double free.
3. **`await_suspend` must resume the parent, not just the child.** A `void`-returning `await_suspend` leaves the
   parent suspended; with no event loop, nobody will ever wake it. The first version of this file did exactly
   that and hung on `take()` with "the task finished without a value" — the fix is one line (`parent.resume()`)
   and the lesson is the whole difference between a coroutine and a scheduler-driven runtime.
4. **The price of no scheduler is stack depth.** Resuming the parent from inside the child's `await_suspend`
   makes each `co_await` a nested call, so a chain of a million links overflows the stack where a real runtime
   would use symmetric transfer and a constant-stack loop. Stated in the header, not hidden.
5. **Exceptions live in the promise's `exception_ptr`.** `unhandled_exception()` stores rather than rethrows,
   because rethrowing there leaves the coroutine in a broken state. `take()` rethrows at the point of use, so
   the caller sees the exception where the `co_await`/`run` was — the same place a plain call would have thrown.
6. **`run` is deliberately trivial: `resume()` then `take()`.** It exists so no test has to touch a
   `coroutine_handle`, and it documents the two-step protocol the type requires (drive, then read).
7. **The allocation is counted, not assumed.** `promise_type::operator new` increments a counter, and the test
   asserts one frame per invocation. A coroutine frame can be elided by the compiler, but only when it can prove
   the handle does not escape — which a task passed to `run` and stored in a local cannot. The test asserts a
   range (`3..4`) for the chain precisely because elision is the compiler's decision, not the type's promise.
8. **`take()` is one-shot and says so.** The `optional` is reset after the move, so a second read gives an empty
   optional and a `std::logic_error` instead of a silently moved-from `T`. One-shot is the honest contract for a
   frame that is about to be destroyed.

## Complexity

| operation | cost |
|---|---|
| creating a task | one coroutine frame allocation (`promise_type::operator new`), no body execution |
| `run` | one `resume()` of the frame, plus the body's own work |
| `co_await` | one child `resume()` and one parent `resume()`, both direct calls, plus stack depth |
| `take` | one move of `T`, one `optional::reset`, no allocation |
| destruction | one `handle.destroy()`: the frame, its locals, and the promise |
| memory | one frame per live coroutine invocation; nothing on the heap besides that frame |

A chain of `n` awaits costs `n` frames and `2n` resumes, and its stack depth is `n` — that last number is the
one that makes this a teaching artefact rather than a runtime.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `initial_suspend` returning `suspend_never` | the body runs at creation, before the caller decided to await it | `test_a_task_does_not_run_until_it_is_awaited` (`touched == 0` after construction) |
| `final_suspend` returning `suspend_never` | the frame dies when the body returns, and `take()` reads freed memory | ASan-clean under `-fsanitize=address` (the frame is destroyed by `~Task`, after `take`) |
| `await_suspend` resuming only the child | the parent never continues; `run` reports "finished without a value" | `test_a_task_can_await_another_task` (the chain returns 12) |
| A copyable `Task` | two owners call `destroy()` on one frame: double free | `Task(const Task&) = delete` |
| Storing a raw `T` instead of an `optional` | `take()` on a task that finished without a value reads uninitialised memory | `take()` throws `std::logic_error`; `return_value` is the only writer |
| Rethrowing inside `unhandled_exception` | the coroutine is left suspended mid-frame, and the exception escapes twice | `test_an_exception_in_a_task_reaches_the_caller` (rethrown at `run`, exactly once) |
| Claiming the frame is free | a benchmark shows an allocation per invocation | `test_each_coroutine_invocation_allocates_one_frame` (counted through `operator new`) |
| Awaiting a finished task twice | a moved-from `T` is silently returned | the `optional` reset in `take()` |

## Drills

**P01 · Object lifetime and ownership.** The coroutine frame is the drill's most awkward object: it is allocated
by the compiler, owned by whoever holds the handle, and destroyed by an explicit call. Exercise: draw the
lifetime of the frame in `sum_of_children` — created at the call, resumed at the `co_await`, suspended at
`final_suspend`, destroyed by `~Task` at end of scope — and then break it deliberately (make `Task` copyable) and
watch ASan report the double free.

**X09 · Async and executors.** The item is the first half of an executor and stops there on purpose. Exercise:
turn `await_suspend` into symmetric transfer (`std::coroutine_handle<> await_suspend(...)` returning the child
handle) and observe two things — the chain no longer grows the stack, and the *ordering* of the demo's prints
changes, because symmetric transfer returns to the resumer rather than continuing inline. Then write down what a
real executor would have to add: a ready queue, a `resume` loop, and a way to suspend on I/O.

## Provenance

No seed snippet of code: the manifest reserves `refreshers/15_async.cpp` as the row's source, and that chapter is
where the coroutine mechanics (promise, handle, suspension points) are covered. Written for this item: the
lazy/one-shot `Task<T>` with its counter-instrumented frame allocation, `run`, the awaiter interface including
the parent-resume that makes `co_await` work without a scheduler, and the six tests — including the allocation
count and the ASan-clean teardown.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
