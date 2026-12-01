# 059 · Typestate / enum state machine

An order whose state is a **type parameter**: `Order<Draft>` has `submit`, `Order<Submitted>` has `pay` and `cancel`,
`Order<Paid>` has only `ship`. "Cancel a paid order" is not a runtime check that might be missing — it is a program
that does not compile.

## Problem

- `Order::new(id).add_item(name, price)` → `Order<Draft>`, with `total` maintained as items are added.
- `submit()` → `Result<Order<Submitted>, (Self, TransitionError)>`; an empty order is refused **and handed back**.
- `pay(amount)` → `Result<Order<Paid>, (Self, TransitionError)>`; an underpayment is refused and handed back.
- `cancel()` exists only on `Order<Submitted>`; `ship()` only on `Order<Paid>`.
- `to_record()` / `from_record()` project the state into `StateName` for storage, where the guarantee ends.

## Interface

```rust
pub struct Draft(()); pub struct Submitted(()); pub struct Paid(()); pub struct Shipped(()); pub struct Cancelled(());
pub enum StateName { Draft, Submitted, Paid, Shipped, Cancelled }
pub enum TransitionError { EmptyOrder, Underpaid { total: u64, paid: u64 }, UnknownState(String) }

pub struct Order<S> { pub id: u64, pub items: Vec<Item>, pub total: u64, state: PhantomData<S> }

impl Order<Draft>     { fn new(id: u64) -> Self; fn add_item(self, ..) -> Self; fn submit(self) -> Result<Order<Submitted>, (Self, TransitionError)>; }
impl Order<Submitted> { fn pay(self, amount: u64) -> Result<Order<Paid>, (Self, TransitionError)>; fn cancel(self) -> Order<Cancelled>; }
impl Order<Paid>      { fn ship(self) -> Order<Shipped>; }
impl<S: StateMarker>  { fn state_name(&self) -> StateName; fn to_record(&self) -> OrderRecord; }
pub fn from_record(OrderRecord) -> Result<Order<Draft>, TransitionError>;
```

## Why this design

1. **The state is the type, not a field.** A `state: State` column plus `if state == Paid { return Err(..) }` is a
   check that every call site must remember. `Order<Paid>` simply has no `cancel`, so the mistake cannot be written.
   Every transition takes `self` and returns the next type, which makes the old state unrepresentable afterwards.
2. **Unconstructible markers are what make it sound.** `Draft(())` with a private field cannot be built outside the
   module, so no caller can forge an `Order<Paid>` — the pattern is only as strong as the fact that a caller cannot
   mint the state type.
3. **A failed transition returns the order.** `pay(self) -> Result<Order<Paid>, (Self, TransitionError)>` is unusual
   and deliberate: consuming the value is the whole mechanism, so a rejected payment must give it back or the caller
   loses a valid order and has to reconstruct it. The error tuple is the typestate equivalent of `&mut self` failure.
4. **Runtime validation still exists, and is not replaced by the type.** The type says *which* transitions are
   possible; the data says whether one is allowed. An empty order cannot be submitted and an underpayment cannot be
   paid, and both are tested with the order recovered and retried.
5. **Persistence is where the guarantee stops, and the README says so.** A database column cannot hold a type
   parameter, so `to_record()` projects to `StateName` and `from_record()` turns it back — and *that* function is the
   only place an invalid state could enter the system. It therefore refuses anything that is not a draft rather than
   silently downgrading, because a shipped order is not a draft with extra history.
6. **`PhantomData<S>` makes the state free.** `size_of::<Order<Draft>>() == size_of::<Order<Shipped>>()`, asserted in
   a test: typestate costs nothing at runtime, only at compile time. The `PhantomData` field (rather than a type alias)
   exists because `S` must otherwise appear in a field.
7. **`StateName::parse` returns `Option`.** An unknown state read from storage (a newer version wrote it — item 046's
   problem) is `None`, not a panic and not a silent fallback into `Draft`.

## Complexity

| operation | time | space |
|---|---|---|
| `add_item`, `submit`, `pay`, `cancel`, `ship` | O(1) (`add_item` amortised for the `Vec`) | O(1) — the state is zero-sized |
| `to_record` / `from_record` | O(items) — a clone | O(items) |
| `state_name` | O(1) — a constant folded at compile time | — |

The typestate's cost is compile time: each transition is a distinct monomorphisation of `Order<S>`, and a generic
function over all states is impossible (which is the point — and occasionally the annoyance).

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `state: State` field plus runtime checks | one forgotten `if` cancels a paid order | the design: no `cancel` on `Order<Paid>` |
| Markers with a public field | a caller mints `Paid` and forges the state | the private `()` in each marker |
| Transitions taking `&mut self` | both states are usable at once, so the old one stays valid | every transition takes `self` |
| A failed transition swallowing the value | a rejected payment destroys a valid order | `an_underpayment_is_refused_and_the_order_comes_back` |
| Validation "handled by the type" | empty orders and underpayments slip through | `an_empty_draft_cannot_be_submitted_and_comes_back` |
| `from_record` accepting any state | a shipped order becomes a draft and the history is lost | `a_non_draft_record_is_not_silently_downgraded` |
| `StateName::parse` falling back to `Draft` | an unknown future state silently becomes the most permissive one | `state_names_round_trip_through_strings` |
| A `PhantomData`-free design | `Order` carries a state byte it never reads | `the_states_carry_no_runtime_payload` |

## Follow-ups

- **Compile-fail tests** with `trybuild`: the claim "you cannot cancel a paid order" is only fully proven by a test
  that *fails to compile*. That crate is not in this offline cache, so the property is documented and the demo shows
  the commented-out line — the honest gap.
- **`Order<S>` across an async boundary**: a long-lived order in a task needs the state to be an enum again (a task
  cannot be generic over a runtime-decided state), which is exactly the projection this item already has.
- **A history table**: every transition appends `(from, to, at)`, which is what an audit trail needs and what
  `from_record` would use to rebuild state safely after a version upgrade.

## Drills

**S12 · Typestate and ownership; D05 · State machines.** Exercise: uncomment `paid.cancel()` in `src/main.rs` and read
the error (`no method named cancel found for Order<Paid>`) — that message is the deliverable of this item. Then add a
`Refund` state with a `refund()` on `Order<Paid>` and `Order<Shipped>` but not on `Order<Draft>`, and notice that the
`impl` blocks are the state machine's transition table.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The typestate pattern is
long-standing Rust folklore; what this item adds is the honest accounting — the error-returns-the-value shape, the
persistence boundary where the guarantee ends, and the compile-fail gap. Written for this item: the marker types, the
`(Self, TransitionError)` failures, the record projection, and the eight tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
