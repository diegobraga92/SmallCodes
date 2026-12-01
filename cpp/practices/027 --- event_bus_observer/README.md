# 027 · Event bus with `weak_ptr` observers

A typed publish/subscribe bus that never keeps a subscriber alive. `subscribe<Event>(owner, handler)`
stores the handler strongly and the `owner` token weakly, so a subscriber that goes out of scope
silently stops receiving events — no `unsubscribe` call to forget, no dangling callback, no
`shared_ptr` cycle.

## Problem

- `subscribe<Event>(std::shared_ptr<const void> owner, Handler)` registers a handler for one event
  type and returns a move-only `Subscription`; dropping the `Subscription` disconnects immediately.
- `publish(event)` invokes every live observer of that exact type, in subscription order, and returns
  how many were invoked. A type with no channel costs one map lookup and invokes nobody.
- An observer whose `owner` token has expired is skipped and dropped; `prune_expired<Event>()`
  removes those slots explicitly and returns how many it removed.
- Observers are `void(const Event&)`. Events are values; the bus copies nothing and stores no event.
- A handler may publish, subscribe, or disconnect from inside a dispatch — including disconnecting
  itself — without deadlocking.
- A throwing observer propagates to the publisher; later observers in that dispatch are skipped, and
  the bus stays consistent.
- Dispatches from several threads at once are safe; `observer_count()` / `channel_count()` are
  snapshot queries.

## Interface

```cpp
class Subscription {                       // move-only RAII handle
public:
    Subscription() noexcept;               // empty: connects to nothing
    ~Subscription();                       // disconnect()
    void disconnect();                     // idempotent
    bool connected() const noexcept;
};

class EventBus {
public:
    EventBus();                            // non-copyable, non-movable

    template <class Event, class Handler>  // Handler: void(const Event&)
    Subscription subscribe(std::shared_ptr<const void> owner, Handler handler);

    template <class Event>
    std::size_t publish(const Event& event);          // how many observers ran

    template <class Event> std::size_t observer_count() const;
    template <class Event> std::size_t prune_expired();
    std::size_t observer_count() const;               // across all channels
    std::size_t channel_count() const;
};

namespace detail {
    class ChannelBase { ... };                        // type-erased: deliver/remove/prune/size
    template <class Event> class Channel final : public ChannelBase { ... };
}
```

## Why this design

1. **A strong handler plus a weak owner is the only combination that has both lifetimes right.** The
   handler must outlive the `subscribe` call (a temporary lambda would otherwise dangle), and the
   *interest* in the event must not outlive the subscriber. `std::function` gives the first;
   `std::weak_ptr<const void>` gives the second. `examples/observer.cpp` instead stores
   `shared_ptr<Observer>` in the subject — that is D08's cycle, and the reason this item exists.
2. **The owner token is deliberately untyped.** `shared_ptr<const void>` accepts any `shared_ptr<T>`,
   so the subscriber does not have to inherit from an `Observer` interface, does not have to be a
   class at all, and cannot be called through the bus. It is an ownership token, nothing more.
3. **`typeid` as the key, `void*` as the transport.** `publish<Event>` looks up
   `std::type_index{typeid(Event)}` and hands `&event` to a `detail::ChannelBase`. The cast back to
   `const Event&` happens in exactly one place — `Channel<Event>::deliver` — reached only through the
   lookup keyed by that same type. Type safety is preserved at both ends; the erasure is confined to
   the middle.
4. **Channels are `unique_ptr`-owned in an `unordered_map`, which makes pointers stable.** The map may
   rehash when a new event type appears, but the `ChannelBase` objects never move, so an in-flight
   dispatch cannot be invalidated by a concurrent `subscribe<OtherEvent>`.
5. **`publish` copies the handler list under the lock and invokes outside it.** This is the single
   decision that makes the re-entrancy tests pass: a handler can publish, subscribe, or unsubscribe
   because no bus or channel lock is held while it runs. A `std::recursive_mutex` would also stop the
   deadlock, but it would still hold the registry while user code runs — a handler that blocks would
   freeze every publisher.
6. **The snapshot's cost is named: an observer removed mid-dispatch may still run in that dispatch.**
   The alternative — checking liveness per slot between invocations — trades it the other way: more
   locking, an unpredictable order, and a handler that can observe a half-applied unsubscribe.
   "Delivery is a snapshot taken at publish time" is a rule a caller can reason about.
7. **`prune_expired` exists because "skipped" is not "forgotten".** `publish` already drops expired
   slots it walks past, but a channel that receives no events would otherwise hold dead
   `std::function`s forever. The explicit `prune` makes cleanup observable and testable.
8. **`Subscription` is move-only and holds `EventBus*` plus `type_index`, not a channel pointer.**
   `disconnect()` re-looks-up the channel, so it cannot act on a channel that no longer exists and
   does not care what other event types arrived in the meantime. The invariant that remains, stated in
   the header: a `Subscription` must not outlive its `EventBus`.
9. **Move-assignment disconnects the old target first.** `sub = other;` otherwise leaks the previous
   registration, which is exactly the bug people write by hand when the handle is a bare id.
10. **Throwing observers are not caught here.** Swallowing turns a broken subscriber into silent data
    loss and forces this class to invent a logging policy. Letting it through means the publisher sees
    the failure with its own stack, and `publish`'s "skipped the rest" behaviour is tested rather than
    guessed.
11. **`observer_count()` counts *live* slots without mutating.** It walks the channel and tests
    `expired()`, so it is a pure query; only `prune` erases. That separation is what lets the tests
    assert "the count is already 0" *and* "prune removed 1" on the same state.

## Complexity

| operation | cost |
|---|---|
| `subscribe` | one bus lock (map lookup/insert) + one channel lock (append) + one `std::function` copy into the bus |
| `publish` | one bus lock (lookup) + one channel lock (*copy* of the live handler list) + one call per live observer, unlocked |
| expired-slot handling | ordinary publishes erase the expired slots they walk past; `prune_expired` erases them in one `remove_if` pass |
| `Subscription::disconnect` | one bus lock + one channel lock + O(slots) scan by id |
| memory | one `Channel<Event>` per event type ever published, one slot (~4 words + the `std::function`) per registration |

The per-publish copy of the handler vector is the deliberate cost of deadlock-free re-entrancy. For a
bus with a handful of observers it is noise; for a bus with thousands it is the reason real systems
publish a `shared_ptr<const Snapshot>` instead of a vector — the same idea with one atomic load.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Holding `shared_ptr` on both sides of the relationship | the observer never dies, its handler keeps firing; ASan reports the leak at exit | `test_expired_observer_is_skipped` (the token is the only owner) |
| Strong handler but no token, i.e. plain `std::function` slots | a dead subscriber keeps being called; `observer_count` never drops | `test_subscription_handle_disconnects` (count is 0 after the scope ends) |
| Weak handler (`weak_ptr<std::function>`) instead of weak *owner* | nothing ever fires: the temporary lambda is already gone | `test_observers_receive_the_event` |
| Dispatching while holding the bus lock | self-disconnect or nested publish deadlocks; ctest reports a timeout | `test_observer_may_unsubscribe_during_dispatch`, `test_observer_may_publish_during_dispatch` |
| Dispatching while holding the *channel* lock | same deadlock through `disconnect()`, which takes that lock | `test_observer_may_unsubscribe_during_dispatch` |
| Checking liveness only at subscribe time | expired handlers are called, or the channel grows without bound | `test_expired_observer_is_skipped` (`prune` returns 1, then 0) |
| A `void*` that leaks past `deliver` | undefined behaviour with an unrelated event type | not testable without UB; prevented by `Channel<Event>::deliver` being the only cast |
| Keying by name string instead of `type_info` | two unrelated `struct OrderCreated` in different TUs collide | `test_events_are_dispatched_by_type` (each type sees only its own events) |
| Catching observer exceptions inside `publish` | failures vanish; the publisher thinks everything worked | `test_throwing_observer_does_not_break_the_bus` (the exception must reach the caller) |
| Not disconnecting on move-assignment | a leaked registration nobody can remove | `test_subscription_handle_disconnects` (the old target is disconnected by the destructor path) |
| A `Subscription` that outlives the bus | use-after-free in `disconnect` | not testable without UB; documented as the handle's one invariant |

## Drills

**D08 · Pattern re-derivation (Observer, Strategy, CRTP).** This is the Observer third, and
specifically the drill's *break* half: hold `shared_ptr` on both sides, watch the leak, then fix it
with `weak_ptr` + `lock()`. The item goes one step past the drill by making the weak reference an
untyped *owner token* rather than the observer object itself, which is what lets a subscription come
from a lambda instead of a class. The Strategy and CRTP thirds are not re-derived here: item 021's
plugin boundary is the runtime-selection exercise, and no item in the ladder asks for a CRTP mixin, so
that part of the drill stays a paper exercise.

## Provenance

Seeded from `examples/observer.cpp` (attach/detach/notify, one `shared_ptr` per observer) and
`examples/event_dispatcher.cpp` (a `std::vector<std::function>` and a `dispatch` loop). Neither has a
notion of a subscriber going away, and the dispatcher's `dispatch` has no locking at all. Written for
this item: the `weak_ptr` owner token, the `type_index`-keyed type-erased channel registry, the
`Subscription` RAII handle, the snapshot-then-invoke dispatch, `prune_expired`, and the
exception-and-re-entrancy policy with the tests that pin it.
