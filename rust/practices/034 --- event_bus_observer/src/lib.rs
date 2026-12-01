//! A typed event bus whose subscribers are **weak**: publishing never keeps an observer alive.
//!
//! * **`Weak<dyn EventHandler<E>>` is Rust's `weak_ptr`.** The C++ version of this item stores
//!   `std::weak_ptr` observers so that a dead subscriber cannot be called and cannot leak. The Rust
//!   translation is `Arc` + `Weak`: `subscribe` stores a `Weak`, an observer is removed from the bus simply by
//!   dropping its last `Arc`, and the expired entry is pruned on the next publish. No `unsubscribe` call is
//!   required for correctness — which is exactly the property that makes an observer pattern survivable in a
//!   long-running process.
//! * **One bus per event type, not a `HashMap<TypeId, Box<dyn Any>>`.** A typed `Bus<OrderPlaced>` cannot be
//!   published to with the wrong event type, needs no downcast at delivery, and costs nothing at runtime. The
//!   "untyped bus" is what forces `Any` into an API and turns a compile error into a runtime `downcast_ref`
//!   that returns `None` at 3 a.m.
//! * **The lock is never held across a handler.** `publish` snapshots the live handlers under the mutex, drops
//!   the guard, and only then calls them. Holding it would deadlock the moment a handler published (the
//!   re-entrant publish wants the same mutex) or unsubscribed itself — both of which are normal things for a
//!   handler to do, and both are tests here.
//! * **Publish is a snapshot, so delivery is deterministic.** A handler that subscribes another handler during
//!   an event does not cause the newcomer to receive that in-flight event; it receives the next one. That is a
//!   decision, not an accident: the alternative (re-reading the subscriber map between callbacks) makes the
//!   delivery set depend on delivery order, which no test can pin down.
//! * **Delivery order is subscription order.** Subscribers live in a `BTreeMap<SubscriptionId, _>` keyed by a
//!   monotonically increasing id, so handlers are invoked oldest-first every time. A `HashMap` here would make
//!   the order random per process and turn "A ran before B" into a heisenbug.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// Identifies one subscription for `unsubscribe`.
pub type SubscriptionId = u64;

/// Anything that can receive an event. Blanket-implemented for `Fn(&E)`, so a closure is a handler.
pub trait EventHandler<E>: Send + Sync {
    fn handle(&self, event: &E);
}

impl<E, F> EventHandler<E> for F
where
    F: Fn(&E) + Send + Sync,
{
    fn handle(&self, event: &E) {
        self(event);
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub published: u64,
    pub delivered: u64,
    /// Subscriptions pruned because their observer had been dropped.
    pub expired: u64,
}

struct BusInner<E> {
    next_id: SubscriptionId,
    /// `BTreeMap` for subscription order; `Weak` so the bus is not an owner.
    subscribers: BTreeMap<SubscriptionId, Weak<dyn EventHandler<E>>>,
    stats: Stats,
}

/// A publish/subscribe channel for one event type.
pub struct EventBus<E> {
    inner: Mutex<BusInner<E>>,
}

impl<E> Default for EventBus<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E> EventBus<E> {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(BusInner {
                next_id: 0,
                subscribers: BTreeMap::new(),
                stats: Stats::default(),
            }),
        }
    }

    /// why: recovery instead of `unwrap()`. A panicking handler poisons the bus, and every later `publish`
    /// would then panic on the poisoned lock -- turning one bad observer into a dead event loop. The inner
    /// state is a map plus counters, both updatable atomically enough that a poisoned guard is still usable.
    fn lock(&self) -> MutexGuard<'_, BusInner<E>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Registers an observer. The bus keeps only a `Weak`, so the returned id is not an ownership handle.
    pub fn subscribe(&self, handler: Arc<dyn EventHandler<E>>) -> SubscriptionId {
        let mut inner = self.lock();
        let id = inner.next_id;
        inner.next_id += 1;
        inner.subscribers.insert(id, Arc::downgrade(&handler));
        id
    }

    /// Removes a subscription. Returns `false` if it was already gone (unsubscribed twice, or pruned).
    pub fn unsubscribe(&self, id: SubscriptionId) -> bool {
        self.lock().subscribers.remove(&id).is_some()
    }

    /// Delivers `event` to every live observer; returns how many were called.
    pub fn publish(&self, event: &E) -> usize {
        // Snapshot under the lock, deliver outside it: `why:` above explains the deadlock this avoids.
        let live = self.live_handlers();

        for handler in &live {
            handler.handle(event);
        }

        let mut inner = self.lock();
        inner.stats.published += 1;
        inner.stats.delivered += live.len() as u64;
        live.len()
    }

    /// Upgrades every weak reference, pruning the dead ones (and counting them).
    fn live_handlers(&self) -> Vec<Arc<dyn EventHandler<E>>> {
        let mut inner = self.lock();
        let mut live = Vec::with_capacity(inner.subscribers.len());
        let mut expired = 0u64;
        inner.subscribers.retain(|_, weak| match weak.upgrade() {
            Some(handler) => {
                live.push(handler);
                true
            }
            None => {
                expired += 1;
                false
            }
        });
        inner.stats.expired += expired;
        live
    }

    /// Live subscribers, pruning dead ones first so the number is not a stale upper bound.
    pub fn subscriber_count(&self) -> usize {
        self.live_handlers().len()
    }

    pub fn stats(&self) -> Stats {
        let _ = self.live_handlers();
        self.lock().stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A handler that appends a tag to a shared log, so delivery *order* is observable.
    fn tagged(
        log: &Arc<Mutex<Vec<&'static str>>>,
        tag: &'static str,
    ) -> Arc<dyn EventHandler<u32>> {
        let log = Arc::clone(log);
        Arc::new(move |_event: &u32| log.lock().unwrap().push(tag))
    }

    #[test]
    fn a_publish_reaches_every_live_subscriber() {
        let bus: EventBus<u32> = EventBus::new();
        let log = Arc::new(Mutex::new(Vec::new()));
        let first = tagged(&log, "first");
        let second = tagged(&log, "second");
        bus.subscribe(Arc::clone(&first));
        bus.subscribe(Arc::clone(&second));

        assert_eq!(bus.publish(&7), 2);
        assert_eq!(*log.lock().unwrap(), ["first", "second"]);
        assert_eq!(bus.stats().published, 1);
        assert_eq!(bus.stats().delivered, 2);
    }

    #[test]
    fn delivery_follows_subscription_order() {
        let bus: EventBus<u32> = EventBus::new();
        let log = Arc::new(Mutex::new(Vec::new()));
        let handlers: Vec<Arc<dyn EventHandler<u32>>> = ["a", "b", "c", "d"]
            .iter()
            .map(|tag| tagged(&log, tag))
            .collect();
        let _ids: Vec<SubscriptionId> = handlers
            .iter()
            .map(|h| bus.subscribe(Arc::clone(h)))
            .collect();

        bus.publish(&1);
        assert_eq!(*log.lock().unwrap(), ["a", "b", "c", "d"]);
    }

    #[test]
    fn dropping_an_observer_stops_delivery_without_an_unsubscribe() {
        let bus: EventBus<u32> = EventBus::new();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let handler: Arc<dyn EventHandler<u32>> = Arc::new(move |_: &u32| {
            counter.fetch_add(1, Ordering::Relaxed);
        });
        bus.subscribe(Arc::clone(&handler));
        assert_eq!(bus.publish(&1), 1);

        drop(handler); // the only strong reference
        assert_eq!(bus.publish(&2), 0, "the dead observer is not called");
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(bus.stats().expired, 1, "and the entry was pruned");
        assert_eq!(bus.subscriber_count(), 0);
    }

    #[test]
    fn unsubscribe_works_and_is_idempotent() {
        let bus: EventBus<u32> = EventBus::new();
        let log = Arc::new(Mutex::new(Vec::new()));
        let handler = tagged(&log, "gone");
        let id = bus.subscribe(Arc::clone(&handler));
        assert!(bus.unsubscribe(id));
        assert!(!bus.unsubscribe(id), "the second call finds nothing");
        assert_eq!(bus.publish(&1), 0);
        assert!(log.lock().unwrap().is_empty());
    }

    #[test]
    fn a_handler_dropped_immediately_is_never_called() {
        // The sharp edge of not owning observers, pinned so nobody rediscovers it in production: the
        // temporary `Arc` dies at the end of the statement, so the subscription is born dead.
        let bus: EventBus<u32> = EventBus::new();
        bus.subscribe(Arc::new(|_: &u32| panic!("a dead observer must never run")));
        assert_eq!(bus.publish(&1), 0);
        assert_eq!(bus.stats().expired, 1);
    }

    #[test]
    fn a_handler_may_unsubscribe_itself_during_a_publish() {
        let bus: Arc<EventBus<u32>> = Arc::new(EventBus::new());
        let log = Arc::new(Mutex::new(Vec::new()));

        let inner = Arc::clone(&bus);
        let once = Arc::clone(&log);
        let id_slot = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&id_slot);
        let handler: Arc<dyn EventHandler<u32>> = Arc::new(move |_: &u32| {
            once.lock().unwrap().push("self-removing");
            if let Some(id) = *slot.lock().unwrap() {
                inner.unsubscribe(id);
            }
        });
        let id = bus.subscribe(Arc::clone(&handler));
        *id_slot.lock().unwrap() = Some(id);
        let tail = tagged(&log, "tail");
        bus.subscribe(Arc::clone(&tail));

        // Why it cannot deadlock: `publish` holds no lock while calling handlers.
        assert_eq!(bus.publish(&1), 2);
        assert_eq!(bus.publish(&2), 1, "the self-removing handler is gone");
        assert_eq!(*log.lock().unwrap(), ["self-removing", "tail", "tail"]);
    }

    #[test]
    fn a_handler_may_publish_reentrantly() {
        let bus: Arc<EventBus<u32>> = Arc::new(EventBus::new());
        let seen = Arc::new(Mutex::new(Vec::new()));

        let inner = Arc::clone(&bus);
        let log = Arc::clone(&seen);
        let recursive: Arc<dyn EventHandler<u32>> = Arc::new(move |event: &u32| {
            log.lock().unwrap().push(*event);
            if *event == 0 {
                inner.publish(&1);
            }
        });
        let _id = bus.subscribe(Arc::clone(&recursive));

        assert_eq!(bus.publish(&0), 1);
        assert_eq!(
            *seen.lock().unwrap(),
            [0, 1],
            "the nested publish was delivered"
        );
        assert_eq!(bus.stats().published, 2);
    }

    #[test]
    fn a_new_subscriber_does_not_receive_the_event_in_flight() {
        let bus: Arc<EventBus<u32>> = Arc::new(EventBus::new());
        let log = Arc::new(Mutex::new(Vec::new()));

        let inner = Arc::clone(&bus);
        let installer = Arc::clone(&log);
        let late_slot: Arc<Mutex<Option<Arc<dyn EventHandler<u32>>>>> = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&late_slot);
        let handler: Arc<dyn EventHandler<u32>> = Arc::new(move |_: &u32| {
            let log = Arc::clone(&installer);
            let newcomer: Arc<dyn EventHandler<u32>> =
                Arc::new(move |_: &u32| log.lock().unwrap().push("late"));
            // The bus keeps only a `Weak`, so the newcomer has to be owned by someone: the slot does it.
            inner.subscribe(Arc::clone(&newcomer));
            *slot.lock().unwrap() = Some(newcomer);
        });
        bus.subscribe(Arc::clone(&handler));

        bus.publish(&1);
        assert!(
            log.lock().unwrap().is_empty(),
            "subscribed mid-publish: snapshot semantics"
        );
        bus.publish(&2);
        assert_eq!(*log.lock().unwrap(), ["late"]);
    }

    #[test]
    fn an_empty_bus_publishes_to_nobody() {
        let bus: EventBus<String> = EventBus::new();
        assert_eq!(bus.publish(&String::from("nobody is listening")), 0);
        assert_eq!(bus.stats().published, 1);
        assert_eq!(bus.stats().delivered, 0);
        assert_eq!(bus.subscriber_count(), 0);
    }

    #[test]
    fn two_buses_of_different_event_types_are_independent() {
        let numbers: EventBus<u32> = EventBus::new();
        let strings: EventBus<&'static str> = EventBus::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&hits);
        let number_handler: Arc<dyn EventHandler<u32>> = Arc::new(move |_: &u32| {
            counter.fetch_add(1, Ordering::Relaxed);
        });
        numbers.subscribe(Arc::clone(&number_handler));

        let text_handler: Arc<dyn EventHandler<&'static str>> = Arc::new(|_: &&'static str| {});
        strings.subscribe(Arc::clone(&text_handler));
        assert_eq!(numbers.publish(&1), 1);
        assert_eq!(strings.publish(&"unrelated"), 1);
        assert_eq!(hits.load(Ordering::Relaxed), 1);
    }
}
