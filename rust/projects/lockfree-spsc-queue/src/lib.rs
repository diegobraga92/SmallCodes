//! A lock-free single-producer single-consumer queue: two atomics, a ring of `MaybeUninit`, and `unsafe` in four
//! places, each with a `SAFETY:` note that says why.
//!
//! * **Why `unsafe` is unavoidable here.** The queue hands a `T` from the producer thread to the consumer thread
//!   through a slot neither of them owns exclusively: no `&T` is ever shared, and that ownership transfer cannot be
//!   expressed through `&self` in safe code. Item 038's `Mutex<VecDeque>` is the safe answer, and it pays a lock per
//!   operation; this item shows what the lock costs and what removing it costs.
//! * **Two indices, and only the producer writes `tail`.** `tail` is written by the producer, `head` by the consumer,
//!   so neither index is contended: a `fetch_add` would be wasted, a `store` is enough. That is what makes this the
//!   one lock-free structure a person can hold in their head.
//! * **The orderings are the whole exercise.** The producer reads its own `tail` with `Relaxed` (only it writes it)
//!   but reads the consumer's `head` with `Acquire` (it must see the slot being freed). Publishing is a `Release`
//!   store to `tail`; the consumer reads `tail` with `Acquire`, which is what makes the slot's contents visible. Get
//!   one of those four wrong and the bug appears as a torn read on one architecture and never on yours.
//! * **Slot reuse comes from the mask, not from a wrap-around branch.** Indices are monotonic counters masked with
//!   `capacity - 1`, so "full" is `tail - head == capacity` (wrapping subtraction stays correct after the counters
//!   overflow) and there is no `if index == capacity { index = 0 }` to get wrong.
//! * **`MaybeUninit` plus a manual `Drop` is what makes the drop count exact.** A `Vec<Option<T>>` would be safe and
//!   would carry a tag per slot; with `MaybeUninit` only occupied slots are initialised, and `Drop` walks
//!   `[head, tail)` — so a queue holding three of four items drops exactly three. The test measures it with a drop
//!   counter, because "it does not leak" is not something to take on faith from a `Drop` impl.
//! * **`Send`/`Sync` are hand-written, and the bound is `T: Send`, not `T: Sync`.** The queue transfers ownership of a
//!   `T` between threads and never shares a reference to one, so `Send` is exactly the requirement. Demanding `Sync`
//!   too would exclude payloads holding a `Cell` that are perfectly safe to move across threads.

use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct SpscQueue<T> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    /// `capacity - 1`, for the index masking. Capacity is a power of two so `&` is a modulo.
    mask: usize,
    /// Consumer index: only the consumer stores to it.
    head: AtomicUsize,
    /// Producer index: only the producer stores to it.
    tail: AtomicUsize,
}

// SAFETY: the queue moves a `T` from the producer thread to the consumer thread and never lets two threads touch the
// same slot, so `T: Send` is the exact requirement. `Sync` is required on the queue because both ends share `&self`;
// with `T: Send` no `&T` is ever produced for another thread, so sharing `&SpscQueue<T>` is sound.
unsafe impl<T: Send> Send for SpscQueue<T> {}
unsafe impl<T: Send> Sync for SpscQueue<T> {}

impl<T> SpscQueue<T> {
    /// Creates a queue holding at most `capacity` items. `capacity` must be a non-zero power of two.
    ///
    /// # Panics
    ///
    /// If `capacity` is zero (nothing could ever be pushed) or not a power of two (the mask would not be a modulo,
    /// and the ring would silently alias slots).
    pub fn with_capacity(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        assert!(
            capacity.is_power_of_two(),
            "capacity must be a power of two so that masking is a modulo"
        );
        let slots = (0..capacity)
            .map(|_| UnsafeCell::new(MaybeUninit::uninit()))
            .collect::<Box<[_]>>();
        Self {
            slots,
            mask: capacity - 1,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.mask + 1
    }

    /// Items currently in the queue. Only meaningful from one side at a time, which is all SPSC promises.
    pub fn len(&self) -> usize {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Relaxed);
        tail.wrapping_sub(head)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Pushes `value`, returning it back if the queue is full.
    ///
    /// Returning the value instead of dropping it or spinning is a decision: the caller knows whether to block
    /// (item 038), retry later (050) or drop it (a metrics queue).
    pub fn push(&self, value: T) -> Result<(), T> {
        // Only the producer writes `tail`: `Relaxed` is enough to read back its own store.
        let tail = self.tail.load(Ordering::Relaxed);
        // `Acquire`: the producer must see the consumer's slot release before reusing the slot.
        let head = self.head.load(Ordering::Acquire);
        if tail.wrapping_sub(head) == self.capacity() {
            return Err(value);
        }
        let index = tail & self.mask;
        // SAFETY: this slot belongs to the producer. It is not in `[head, tail)` (the queue is not full), so the
        // consumer cannot be reading it, and only this thread runs `push`. `UnsafeCell` is what allows writing
        // through `&self`.
        unsafe {
            (*self.slots[index].get()).write(value);
        }
        // `Release`: everything above (the slot write) happens-before the consumer's `Acquire` load of `tail`.
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    /// Pops the oldest item, or `None` if the queue is empty.
    pub fn pop(&self) -> Option<T> {
        // Only the consumer writes `head`: `Relaxed` is enough to read back its own store.
        let head = self.head.load(Ordering::Relaxed);
        // `Acquire`: pairs with the producer's `Release` store, so the slot's value is visible here.
        let tail = self.tail.load(Ordering::Acquire);
        if head == tail {
            return None;
        }
        let index = head & self.mask;
        // SAFETY: the slot is in `[head, tail)`, so the producer initialised it and will not touch it again until
        // `head` advances past it (which cannot happen while this call holds `head` and is the only consumer).
        // `assume_init_read` moves the value out, leaving the slot uninitialised exactly as the ring expects.
        let value = unsafe { (*self.slots[index].get()).assume_init_read() };
        // `Release`: the slot is now free, and the producer's `Acquire` load of `head` will see that.
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(value)
    }
}

impl<T> Drop for SpscQueue<T> {
    fn drop(&mut self) {
        // `get_mut` is sound here: `&mut self` proves no other reference to the queue exists.
        let head = *self.head.get_mut();
        let tail = *self.tail.get_mut();
        for index in head..tail {
            // SAFETY: slots in `[head, tail)` are initialised, and `&mut self` guarantees the producer and consumer
            // are gone, so dropping them exactly once is sound. Slots outside that range are never dropped.
            unsafe {
                (*self.slots[index & self.mask].get()).assume_init_drop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;
    use std::thread;

    /// Counts its own drops, so "the queue drops exactly the items it holds" is measurable.
    struct Tracked {
        drops: Arc<AtomicUsize>,
        value: u32,
    }

    impl Tracked {
        fn new(drops: &Arc<AtomicUsize>, value: u32) -> Self {
            Self {
                drops: Arc::clone(drops),
                value,
            }
        }
    }

    impl Drop for Tracked {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn fifo_order_is_preserved() {
        let queue = SpscQueue::with_capacity(4);
        for value in 1..=3 {
            assert!(queue.push(value).is_ok());
        }
        assert_eq!(queue.pop(), Some(1));
        assert_eq!(queue.pop(), Some(2));
        assert_eq!(queue.pop(), Some(3));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn a_full_queue_returns_the_item() {
        let queue = SpscQueue::with_capacity(2);
        assert_eq!(queue.push(String::from("a")), Ok(()));
        assert_eq!(queue.push(String::from("b")), Ok(()));
        assert_eq!(
            queue.push(String::from("c")),
            Err(String::from("c")),
            "the caller gets its value back, not a dropped item"
        );
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.pop(), Some(String::from("a")));
        assert_eq!(
            queue.push(String::from("c")),
            Ok(()),
            "room again after one pop"
        );
    }

    #[test]
    fn the_ring_wraps_without_corrupting_order() {
        // Capacity 4, 100 items: the mask has to reuse slots 96 times without losing the sequence.
        let queue = SpscQueue::with_capacity(4);
        for round in 0..100 {
            assert_eq!(queue.push(round), Ok(()));
            assert_eq!(queue.pop(), Some(round));
            assert!(queue.is_empty());
        }
    }

    #[test]
    fn dropping_the_queue_drops_only_the_items_it_holds() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let queue = SpscQueue::with_capacity(8);
            for value in 0..3 {
                assert!(queue.push(Tracked::new(&drops, value)).is_ok());
            }
            // Pop one, so the queue holds two and the caller owns the third.
            let taken = queue.pop().expect("one item");
            assert_eq!(taken.value, 0);
            drop(taken);
            assert_eq!(drops.load(Ordering::Relaxed), 1);
        }
        assert_eq!(
            drops.load(Ordering::Relaxed),
            3,
            "the two remaining items were dropped exactly once each, not the whole buffer"
        );
    }

    #[test]
    fn an_empty_queue_drops_nothing() {
        let drops = Arc::new(AtomicUsize::new(0));
        {
            let queue = SpscQueue::with_capacity(4);
            assert!(queue.push(Tracked::new(&drops, 1)).is_ok());
            assert!(queue.pop().is_some());
        }
        assert_eq!(
            drops.load(Ordering::Relaxed),
            1,
            "only the popped item was dropped"
        );
    }

    #[test]
    fn a_producer_and_a_consumer_across_threads_see_every_item_in_order() {
        const ITEMS: u32 = 50_000;
        let queue = Arc::new(SpscQueue::with_capacity(64));

        let producer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || {
                let mut next = 0;
                while next < ITEMS {
                    if queue.push(next).is_ok() {
                        next += 1;
                    } else {
                        // Full: spin. A real caller would park (item 038) or drop (item 045).
                        std::hint::spin_loop();
                    }
                }
            })
        };

        let consumer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || {
                let mut received = Vec::with_capacity(ITEMS as usize);
                while received.len() < ITEMS as usize {
                    match queue.pop() {
                        Some(value) => received.push(value),
                        None => std::hint::spin_loop(),
                    }
                }
                received
            })
        };

        producer.join().expect("producer finished");
        let received = consumer.join().expect("consumer finished");
        assert_eq!(received.len(), ITEMS as usize);
        assert_eq!(received[0], 0);
        assert_eq!(received[ITEMS as usize - 1], ITEMS - 1);
        assert!(
            received.windows(2).all(|pair| pair[0] < pair[1]),
            "the sequence was not delivered in order"
        );
        assert!(queue.is_empty());
    }

    #[test]
    fn items_are_dropped_exactly_once_across_threads() {
        let drops = Arc::new(AtomicUsize::new(0));
        let queue = Arc::new(SpscQueue::with_capacity(8));

        let producer = {
            let queue = Arc::clone(&queue);
            let drops = Arc::clone(&drops);
            thread::spawn(move || {
                for value in 0..1_000u32 {
                    let mut item = Tracked::new(&drops, value);
                    // Hand ownership to the queue, retrying until it fits, so the producer drops nothing.
                    loop {
                        match queue.push(item) {
                            Ok(()) => break,
                            Err(returned) => {
                                item = returned;
                                std::hint::spin_loop();
                            }
                        }
                    }
                }
            })
        };

        let consumer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || {
                let mut count = 0;
                while count < 1_000 {
                    if queue.pop().is_some() {
                        count += 1; // dropped here, at the end of the iteration
                    } else {
                        std::hint::spin_loop();
                    }
                }
            })
        };

        producer.join().expect("producer finished");
        consumer.join().expect("consumer finished");
        assert_eq!(
            drops.load(Ordering::Relaxed),
            1_000,
            "every payload dropped exactly once, none leaked and none double-dropped"
        );
    }

    #[test]
    fn the_capacity_is_reported_honestly() {
        let queue = SpscQueue::<u8>::with_capacity(64);
        assert_eq!(queue.capacity(), 64);
        assert_eq!(queue.len(), 0);
    }

    #[test]
    #[should_panic(expected = "power of two")]
    fn a_non_power_of_two_capacity_is_refused() {
        SpscQueue::<u8>::with_capacity(3);
    }
}
