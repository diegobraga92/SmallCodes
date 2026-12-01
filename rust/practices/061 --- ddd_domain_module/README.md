# 061 · DDD aggregate module

An `Order` aggregate where an invalid value cannot be constructed, an illegal transition cannot be reached, the total
cannot drift from the lines, and every change leaves a domain event behind.

## Problem

- Value objects: `Quantity` (1..=1 000), `Money` (non-negative cents, checked arithmetic), `Sku` (normalised,
  validated).
- Entity: `OrderLine` — private fields, built only by the root.
- Root: `Order` — `place`, `add_line`, `total`, `submit`, `drain_events`, `peek_events`, plus read-only accessors.
- `Status::{Draft, Submitted}`, `OrderEvent::{LineAdded, OrderPlaced}`, `OrderError` (7 variants).

## Interface

```rust
pub struct Quantity(u32);   // new / get / MAX = 1000
pub struct Money(i64);      // from_cents/cents/checked_add/ZERO
pub struct Sku(String);     // new/as_str — trimmed, uppercased, <= 16 chars
pub struct OrderLine { sku: Sku, quantity: Quantity, unit_price: Money }  // private
pub enum Status { Draft, Submitted }
pub enum OrderEvent { LineAdded { sku, quantity, total }, OrderPlaced { total, lines } }
pub enum OrderError { InvalidQuantity(u32), NegativePrice(i64), InvalidSku(String), DuplicateLine(Sku), EmptyOrder, NotDraft, TotalOverflow }

pub struct Order { id: u64, lines: Vec<OrderLine>, status: Status, events: Vec<OrderEvent> }
impl Order {
    fn place(id: u64) -> Self;
    fn add_line(&mut self, sku: &str, quantity: Quantity, unit_price: Money) -> Result<(), OrderError>;
    fn total(&self) -> Result<Money, OrderError>;
    fn submit(&mut self) -> Result<(), OrderError>;
    fn drain_events(&mut self) -> Vec<OrderEvent>;
    fn peek_events(&self) -> &[OrderEvent];
}
```

## Why this design

1. **Value objects make the invalid value unrepresentable, so validation happens once.** `Quantity::new(0)` is an
   `Err`, and there is no other way to obtain a `Quantity`, so `add_line` never needs `if quantity == 0`, and neither
   does any future caller. The alternative — a `u32` parameter plus a guard in each function that takes it — spreads one
   rule across every call site; item `048` makes the same argument for id newtypes, here the payload has a range rule.
2. **The total is computed, never stored.** `total()` folds `line.subtotal()` over the lines with `try_fold` and
   `checked_add`. A cached field would need an invalidation rule for every mutation, and a missed invalidation is a
   wrong invoice — the kind of bug that is found by an accountant, not a test. `the_total_is_derived_from_the_lines`
   asserts the sum of the subtotals equals `total()` precisely because they are *not* independent facts.
3. **The aggregate checks *before* it mutates.** `add_line` computes the new total (hence the overflow) *before* pushing
   the line, so a refused line leaves the aggregate byte-identical — `an_overflowing_line_is_refused_before_it_enters_the_aggregate`
   asserts both the error and the unchanged `lines().len()`. The obvious implementation (`push`, then check) leaves a
   half-written aggregate that a caller who ignores the `Err` will happily persist.
4. **`submit` is the only door to `Submitted`.** No `set_status`, no `pub` field: the non-empty invariant and the
   immutability invariant are both enforced at the one transition, so a path that skips a check does not exist. The
   refusal leaves `Status::Draft` and emits nothing — `an_order_cannot_be_submitted_empty` pins both halves.
5. **Events are collected by the aggregate and drained by the caller.** `submit` captures the total *at that moment*
   into `OrderPlaced`, so a later price change in another aggregate cannot rewrite this order's history. `drain_events`
   uses `std::mem::take`, so the second call returns an empty `Vec` — the outbox gets each event exactly once — while
   `peek_events` gives tests a non-destructive view.
6. **The order of refusals is part of the contract.** Status first (an immutable order should not do arithmetic),
   then the duplicate SKU (a cheap comparison), then overflow (which needs a subtotal). So `add_line` on a submitted
   order reports `NotDraft` even when the SKU is also invalid — predictable errors are testable errors.
7. **The aggregate has no I/O.** No `async`, no logger, no repository: it is a pure function of its own state, which is
   why ten tests run in microseconds. Persistence, outbox writes and transactions belong to the caller (compare item
   `058`, which injects the repository one layer out).

## Complexity

| operation | time | space |
|---|---|---|
| `add_line` | O(n) — duplicate scan + total recomputation | O(1) amortised (one line) |
| `total` | O(n) in lines | O(1) |
| `submit` | O(n) | O(1) |
| `drain_events` | O(k) in events | O(k), moved not copied |
| `Sku::new` | O(len ≤ 16) | one `String` |

`add_line` recomputing the total is O(n) per insert, O(n²) for n lines — deliberate: caching the total means caching an
invariant, and the aggregate is loaded per request with a handful of lines. If a 10 000-line order ever exists, the fix
is a `running_total: Money` field updated in `add_line` *and* recomputed in a `rehydrate` constructor, not a `pub`
setter.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A validated `u32` instead of a `Quantity` | every function that takes it repeats the range check, and one of them forgets | `Quantity::new`; `a_quantity_cannot_be_zero_or_huge` |
| A stored `total` field | drifts from the lines as soon as one mutation forgets to update it | `total()`; `the_total_is_derived_from_the_lines` |
| `push` then validate | a refused line stays in the aggregate, and a caller ignoring the `Err` persists it | total computed pre-push; `an_overflowing_line_is_refused_before_it_enters_the_aggregate` |
| An unchecked `+` on totals | wraps to a small positive number in release: a wrong invoice that never panics | `checked_add`; `TotalOverflow` |
| A `set_status` accessor | the non-empty invariant is enforceable only by convention | `submit` as the only transition; `an_order_cannot_be_submitted_empty` |
| Two SKUs spelled differently | `"ab-12"` and `" AB-12 "` become two lines of the same product | `Sku::new` normalises; `a_sku_is_normalised_so_two_spellings_are_one_sku` |
| Events kept after the drain | the outbox writes a duplicate on the next retry | `mem::take`; `events_are_drained_exactly_once` |
| Emitting `OrderPlaced` without capturing the total | a later price change rewrites the history of a submitted order | the total is a field of the event |

## Follow-ups

- **Rehydration.** There is no way to load an `Order` from storage without replaying every `add_line` (which would
  re-emit events). A `rehydrate(id, status, lines)` constructor — `pub(crate)`, used only by the repository — is the
  standard escape hatch, and it must skip event emission.
- **Persistence.** Item `058`'s `UserRepository` pattern applied here: `OrderRepository::load(id) -> Order` and
  `save(&Order, &[OrderEvent])` in one transaction, so the aggregate and its events cannot diverge.
- **An outbox and a broker.** `drain_events` is the seam; writing to an `outbox` table in the same transaction and
  relaying to a queue is what makes at-least-once delivery possible (item `052`'s supervisor and `045`'s relay are the
  neighbouring shapes).
- **Other invariants worth adding**: a maximum line count, an order-level total cap, a per-SKU stock check (which needs
  data from another aggregate — a domain service, not a field here).
- **Error ergonomics.** `OrderError` has seven variants and `Display` is not implemented; a real service maps it to
  `thiserror` and an HTTP status. Not added here to keep the crate dependency-free.

## Drills

**S03 · Structs, `Option`/`Result`, ownership.** Exercise: add `remove_line(&mut self, sku: &str)` with a `LineRemoved`
event, and make it refuse on a submitted order; then change `Money` to store `(i64, u8)` minor units plus a currency and
predict which tests break. Then add a `validate()` method to `Order` that returns `Ok(())` unconditionally and observe
that no test calls it — the point of invariants-at-the-transition.

## Provenance

No seed snippet, `action = new`. The aggregate shape is the domain model the backend sketch (`system_backend_prep`,
items `052`/`058`) never had: it stored rows and trusted its handlers. This item moves the rules into types, and the ten
tests exist because that is the only way to show the illegal states are genuinely unreachable. Written for this item.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
