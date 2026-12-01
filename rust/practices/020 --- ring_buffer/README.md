# 020 · Ring buffer

A fixed-capacity FIFO that overwrites its oldest element when full: one `head` index, one modulo, no allocation
after `new`, and an order that survives the wrap-around.

## Problem

- `RingBuffer::new(capacity)` allocates the slots once; a `capacity` of zero panics, because a ring that cannot
  hold anything would silently drop every write.
- `push(value)` writes at `(head + len) % capacity` and returns the element it displaced — `Some(oldest)` when
  the buffer was full, `None` otherwise.
- `pop_front()` returns the oldest element in O(1); `get(index)`, `front()`, `back()` read without removing.
- `iter()` yields **oldest to newest**; `extend` behaves like a sequence of `push`es and therefore also
  overwrites.
- `len()`, `is_empty()`, `is_full()`, `capacity()`, `clear()`.
- No `unsafe`, no `MaybeUninit`: every slot is an `Option<T>`, so dropping a partly full buffer drops each live
  value exactly once.

## Interface

```rust
pub struct RingBuffer<T> { /* slots, head, len */ }

impl<T> RingBuffer<T> {
    pub fn new(capacity: usize) -> Self;          // panics when capacity == 0
    pub fn capacity(&self) -> usize;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn is_full(&self) -> bool;
    pub fn push(&mut self, value: T) -> Option<T>;   // Some(displaced) when full
    pub fn pop_front(&mut self) -> Option<T>;
    pub fn get(&self, index: usize) -> Option<&T>;   // 0 = oldest
    pub fn front(&self) -> Option<&T>;
    pub fn back(&self) -> Option<&T>;
    pub fn clear(&mut self);
    pub fn iter(&self) -> impl Iterator<Item = &T>;  // oldest to newest
}

impl<T> Extend<T> for RingBuffer<T>;                 // pushes
impl<'a, T> IntoIterator for &'a RingBuffer<T>;      // yields &T
```

## Why this design

1. **The modulo is the entire data structure.** `(head + len) % capacity` for the write slot, `head` for the
   read slot: no shifting on `pop`, no `VecDeque` dance, no allocation. Getting it wrong is not a crash but a
   reordering, which is why `order_survives_the_wrap` pushes five values into three slots and then checks the
   *contents* rather than the length.
2. **Overwriting is the contract, and the return value makes it visible.** A ring buffer is chosen precisely
   because the caller wants "the last N"; silently discarding the N+1-th-from-last is fine, but a caller cannot
   even count losses unless `push` says what it dropped. `Some(1)` on the fourth push into three slots is that
   signal.
3. **`Option<T>` per slot instead of `MaybeUninit`.** The memory cost is a discriminant per slot; the benefit is
   that `Drop` is correct by construction — including the case nobody tests until it leaks: a buffer dropped
   while holding two of three slots. The `Dropper` test counts exactly two drops, which is the assertion that
   `unsafe`-based versions get wrong first.
4. **`get(index)` is bounds-checked against `len`, not `capacity`.** Reading the unfilled part of a ring is not
   "reading an empty slot", it is asking for an element that does not exist; the test asserts `get(3) == None`
   on a full three-slot ring and `get(len) == None` in general.
5. **Iteration is oldest-to-newest, and it is implemented as `get` in a loop.** The obvious alternative (walk
   `slots` from `head`) needs a second loop to continue after the wrap and gets the direction wrong easily;
   `(0..len).filter_map(get)` is slower by a modulo per step and impossible to get wrong. Correctness first, at
   a cost that shows up only in a profile.
6. **A zero capacity panics with a message that names the problem.** `#[should_panic(expected = "a ring buffer
   needs a positive capacity")]` is the test, so the message is part of the contract rather than an accident.

## Complexity

| operation | cost |
|---|---|
| `new` | O(capacity) allocation and initialisation, once |
| `push` | O(1): one modulo, one move, one possible `take` |
| `pop_front` | O(1) |
| `get` / `front` / `back` | O(1) |
| `iter` | O(len) with one modulo per element |
| `clear` | O(capacity) drops |
| memory | `capacity * (size_of::<T>() + discriminant)`; no growth, ever |

The constant per element is the honest cost of the `Option`: `size_of::<Option<String>>()` is 24 bytes because
the niche of `String`'s pointer absorbs the discriminant, but `Option<u32>` is 8 bytes rather than 4. Item 048
(`lockfree_spsc_queue`) is where that arithmetic gets squeezed, with `unsafe` and a `// SAFETY:` note per block.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Shifting elements down on `pop` | O(n) per pop, which is the thing a ring buffer exists to avoid | the whole design; `push`/`pop_front` do one modulo each |
| Forgetting to move `head` when overwriting | the buffer returns elements in the wrong order after `capacity` pushes | `a_full_buffer_overwrites_the_oldest_element` and `order_survives_the_wrap` |
| Bounds-checking `get` against `capacity` | reads of never-written slots look like valid elements | `order_survives_the_wrap` (`get(3) == None` on a full ring) |
| `MaybeUninit` without careful drops | dropping a partly full buffer leaks or double-drops | `dropping_a_partly_full_buffer_drops_each_live_value_once` (exactly two) |
| Allowing capacity zero | every push is silently discarded | `a_zero_capacity_is_refused_with_a_named_message` |
| Iterating newest-to-oldest | every consumer reverses it, and one of them forgets | `pushes_and_pops_in_fifo_order` (contents `[1, 2, 3]`) |
| Reusing slots without clearing on `clear` | stale values resurrect after the next push | `clear_empties_without_leaking_slots` |

## Follow-ups

- **`drain(..n)` / `retain`** for window operations: a metric window periodically discards old samples.
- **`RingBuffer::from_iter` with a capacity**, truncating to the last `capacity` items, which is the shape a
  "tail of a log file" helper wants.
- **`unsafe` + `MaybeUninit`** as a second version, with the drop test kept unchanged as the proof that the
  optimisation did not change semantics. That is a good pairing with item 048.

## Drills

**W05 · Collections and their invariants.** Take the drill's checklist and apply it: what is the invariant
here (`head + len <= capacity`, and `len == number of live slots`), where is it established (only
`push`/`pop_front`/`clear`), and what happens under `clone` (it copies the slots, so a clone is independent —
which the `#[derive(Clone)]` gives for free but is worth confirming with a test). Then break the invariant on
purpose: let `push` stop moving `head` and predict which test fails first.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ ladder's item 010 is
the same data structure with explicit construction and destructor bookkeeping; this version uses `Option<T>` so
that the lifetime rules are the compiler's problem, and says what that costs. Written for this item: the
displaced-element return, the oldest-first `get`/`iter`, the `Dropper` test, and the seven tests in total.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
