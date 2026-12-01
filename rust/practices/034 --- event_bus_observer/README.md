# 034 · Event bus with subscribe/publish

A typed publish/subscribe channel whose subscribers are `Weak`. The two things worth learning are **who owns an
observer's lifetime** (nobody — that is the point) and **why the mutex must not be held while a handler runs**.

## Problem

- `EventBus<E>` is a channel for one event type: `subscribe`, `unsubscribe`, `publish`.
- Subscribers are stored as `Weak<dyn EventHandler<E>>`, so dropping the observer's `Arc` unsubscribes it —
  no `unsubscribe` call required for correctness, and a dead observer never leaks.
- Delivery order is subscription order (oldest first), every time.
- A handler may publish re-entrantly or unsubscribe itself during delivery: neither deadlocks.
- A handler that subscribes during a publish does *not* receive the in-flight event (snapshot semantics).
- Stats: publishes, deliveries, pruned subscriptions.

## Interface

```rust
pub type SubscriptionId = u64;

pub trait EventHandler<E>: Send + Sync { fn handle(&self, event: &E); }
impl<E, F: Fn(&E) + Send + Sync> EventHandler<E> for F { /* ... */ }

impl<E> EventBus<E> {
    pub fn new() -> Self;
    pub fn subscribe(&self, handler: Arc<dyn EventHandler<E>>) -> SubscriptionId;
    pub fn unsubscribe(&self, id: SubscriptionId) -> bool;
    pub fn publish(&self, event: &E) -> usize;   // how many handlers ran
    pub fn subscriber_count(&self) -> usize;
    pub fn stats(&self) -> Stats;                // published, delivered, expired
}
```

## Why this design

1. **`Weak` is Rust's `weak_ptr`, and the obverse is the API's sharpest edge.** The bus never owns an observer,
   which is what stops a long-lived bus from pinning every object that ever subscribed. The price: the caller
   must keep its own `Arc` alive, because `bus.subscribe(Arc::new(...))` subscribes something that is already
   dead. That is not a wart to hide — it is the subscription contract, and
   `a_handler_dropped_immediately_is_never_called` pins it so nobody meets it in production first. (The tests
   caught exactly this trap while the item was being written: four of them were silently subscribing corpses.)
2. **One bus per event type.** `EventBus<OrderPlaced>` cannot be published to with the wrong type, needs no
   downcast at delivery time, and needs no `HashMap<TypeId, Box<dyn Any>>`. An untyped bus converts a compile
   error into a runtime `downcast_ref` returning `None` — a 3 a.m. bug in exchange for one saved type parameter.
3. **The lock is released before any handler runs.** `publish` snapshots the live handlers under the mutex,
   drops the guard, then calls them. Holding it would deadlock on the two most normal things a handler does:
   publishing another event (`a_handler_may_publish_reentrantly`) and unsubscribing itself
   (`a_handler_may_unsubscribe_itself_during_a_publish`). Both tests exist because both are re-entrancy bugs a
   reader will otherwise write on the first try.
4. **Publish is a snapshot, so delivery is deterministic.** A handler that subscribes a newcomer during an event
   is registering for the *next* event. Re-reading the subscriber map between callbacks would make the delivery
   set depend on delivery order — untestable, and different across runs once the map is unordered.
5. **`BTreeMap<SubscriptionId, _>` for delivery order.** Subscribers are invoked oldest-first because the map is
   ordered by a monotonic id. `HashMap` here would make "A ran before B" true in one process and false in the
   next; `delivery_follows_subscription_order` is the test that would go flaky.
6. **Poison recovery.** A panicking handler poisons the mutex; `unwrap()` on every later `publish` would turn one
   bad observer into a dead event loop. The inner state (a map plus counters) cannot be left half-updated, so
   `PoisonError::into_inner` is sound and keeps the failure local.
7. **The blanket `impl EventHandler<E> for F: Fn(&E)`** means a closure is a handler: no wrapper struct, no
   adapter, and the `Send + Sync` bounds on the trait are what make `Arc<dyn EventHandler<E>>` shareable.

## Complexity

| operation | time | space |
|---|---|---|
| `subscribe` | O(log n) — one `BTreeMap` insert | O(1) |
| `unsubscribe` | O(log n) | O(1) |
| `publish` | O(n log n) to snapshot + O(n) handler calls | O(n) for the snapshot |
| pruning | O(n) per publish (upgrade attempts), amortised O(1) per dead entry | — |

`retain` over the `BTreeMap` on every publish is O(n) even when nothing is dead. For a bus with a handful of
observers that is free; for hundreds it is the cost of not having a background pruner, and the alternative
(prune every k-th publish) is a two-line change with a latency bound attached.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Storing `Arc` instead of `Weak` | the bus owns every observer forever: leaks and phantom subscribers | `dropping_an_observer_stops_delivery_without_an_unsubscribe` |
| Subscribing a temporary (`Arc::new` inline) | the entry is born dead and silently never fires | `a_handler_dropped_immediately_is_never_called` |
| Holding the mutex across `handle` | deadlock the moment a handler publishes or unsubscribes | `a_handler_may_publish_reentrantly` |
| Re-reading the subscriber map between callbacks | the delivery set depends on order; a newcomer gets a half-event | `a_new_subscriber_does_not_receive_the_event_in_flight` |
| `HashMap` for subscribers | delivery order varies per process; "A before B" becomes a heisenbug | `delivery_follows_subscription_order` |
| Calling a dead observer | panic or use-after-free in C++; silently wrong here if `upgrade` is ignored | `dropping_an_observer_stops_delivery...` |
| No pruning | `subscriber_count` grows forever and every publish pays for dead entries | `bus.stats().expired` assertions |
| `unwrap()` on a poisoned lock | one panicking handler kills the bus for everyone | the `lock()` helper |

## Follow-ups

- **Event ordering across threads**: keep a `Vec<Arc<...>>` snapshot plus an `AtomicU64` sequence so a concurrent
  publisher cannot interleave deliveries of the same event.
- **Async handlers** (item 051): `subscribe` takes an `Arc<dyn AsyncEventHandler>`, `publish` awaits each — and
  the "don't hold the lock across the callback" rule becomes "don't hold a `std` `Mutex` across an `await`",
  which is the same bug in a new shape.
- **Filtered topics**: `subscribe_to(Filter, handler)` with the filter evaluated before the snapshot, so a busy
  bus does not upgrade every weak reference per event.

## Drills

**S06 · `Arc`, `Weak` and ownership in observer patterns.** Exercise: change `subscribe` to take the `Arc` by
reference (`handler: &Arc<dyn EventHandler<E>>`) and re-run the tests — none of them change, which shows how much
of the API is about ownership rather than types. Then make the bus own its observers (`Arc` in the map) and watch
`dropping_an_observer_stops_delivery_without_an_unsubscribe` fail, then explain in one sentence which leak you
just introduced.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number is the `weak_ptr` observer example, and the translation is the interesting part: `Weak<dyn Trait>` plus a
`BTreeMap` snapshot replaces `weak_ptr<T>` plus a vector, and Rust needs no `unsubscribe` for correctness.
Written for this item: the snapshot publish with poison recovery, the deterministic delivery order, the
`Stats` counters, and the ten tests — four of which were rewritten after the weak-ownership contract caught the
first draft subscribing dead handlers.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
