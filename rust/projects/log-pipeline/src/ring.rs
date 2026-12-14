//! A fixed-capacity ring buffer, the only container this exercise hand-writes.
//!
//! * **The modulo is the ring.** `(head + len) % capacity` is the write slot,
//!   `head` is the read slot. No shifting, no `drain`, no allocation after `new`.
//! * **A full buffer overwrites the oldest element** and `push` returns the
//!   casualty, so a caller can count what it lost.
//! * **Iteration is oldest to newest**, which is the only order a FIFO makes
//!   sense in. The wrap test pins that decision.
//! * **`Vec<Option<T>>` rather than `MaybeUninit`**: one discriminant per slot
//!   buys a `Drop` that runs exactly once per live value, including when a
//!   partly full buffer is dropped. No `unsafe` is needed anywhere.
//!
//! This is the storage of [`crate::queue::BoundedQueue`] and of
//! [`crate::sink::TailSink`], so it is the first thing to get right.

/// A FIFO of the last `capacity` items pushed into it.
#[derive(Debug, Clone)]
pub struct RingBuffer<T> {
    slots: Vec<Option<T>>,
    head: usize,
    len: usize,
}

impl<T> RingBuffer<T> {
    /// Creates a buffer with room for exactly `capacity` items.
    ///
    /// # Panics
    ///
    /// Panics when `capacity` is zero: a ring that can never hold anything
    /// would silently drop every write, so a configuration error is reported at
    /// construction instead of being discovered later as missing data.
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "a ring buffer needs a positive capacity");
        Self {
            slots: (0..capacity).map(|_| None).collect(),
            head: 0,
            len: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.len == self.capacity()
    }

    /// Pushes at the tail, overwriting the oldest element when full.
    ///
    /// Returns the overwritten element, so the caller knows it discarded
    /// something: `Some(oldest)` when the buffer was full, `None` otherwise.
    pub fn push(&mut self, value: T) -> Option<T> {
        let slot = (self.head + self.len) % self.capacity();
        let overwritten = if self.is_full() {
            let replaced = self.slots[slot].take();
            self.head = (self.head + 1) % self.capacity();
            replaced
        } else {
            self.len += 1;
            None
        };
        self.slots[slot] = Some(value);
        overwritten
    }

    /// Removes and returns the oldest element in O(1).
    pub fn pop_front(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let value = self.slots[self.head].take();
        self.head = (self.head + 1) % self.capacity();
        self.len -= 1;
        value
    }

    /// The `index`-th element from the front, oldest first.
    pub fn get(&self, index: usize) -> Option<&T> {
        if index >= self.len {
            return None;
        }
        self.slots[(self.head + index) % self.capacity()].as_ref()
    }

    pub fn front(&self) -> Option<&T> {
        self.get(0)
    }

    pub fn back(&self) -> Option<&T> {
        if self.len == 0 {
            None
        } else {
            self.get(self.len - 1)
        }
    }

    /// Drops every live value and rewinds to the empty state.
    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.head = 0;
        self.len = 0;
    }

    /// Oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = &T> + '_ {
        (0..self.len).filter_map(move |index| self.get(index))
    }
}

impl<T> Extend<T> for RingBuffer<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for value in iter {
            let _ = self.push(value);
        }
    }
}

impl<'a, T> IntoIterator for &'a RingBuffer<T> {
    type Item = &'a T;
    type IntoIter = std::vec::IntoIter<&'a T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter().collect::<Vec<_>>().into_iter()
    }
}

/// Owned iteration, oldest to newest. Used by the queue and the tail sink to
/// hand their contents over without cloning.
impl<T> IntoIterator for RingBuffer<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        let mut this = self;
        let mut values = Vec::with_capacity(this.len);
        while let Some(value) = this.pop_front() {
            values.push(value);
        }
        values.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn pushes_and_pops_in_fifo_order() {
        let mut ring = RingBuffer::new(4);
        assert!(ring.is_empty());
        for value in 1..=3 {
            assert_eq!(ring.push(value), None, "nothing was overwritten yet");
        }
        assert_eq!(ring.len(), 3);
        assert_eq!(
            ring.iter().copied().collect::<Vec<_>>(),
            [1, 2, 3],
            "iteration is oldest to newest"
        );
        assert_eq!(ring.front(), Some(&1));
        assert_eq!(ring.back(), Some(&3));
        assert_eq!(ring.pop_front(), Some(1));
        assert_eq!(ring.pop_front(), Some(2));
        assert_eq!(ring.len(), 1);
    }

    #[test]
    fn a_full_buffer_overwrites_the_oldest_element() {
        let mut ring = RingBuffer::new(3);
        for value in 1..=3 {
            assert_eq!(ring.push(value), None);
        }
        assert!(ring.is_full());
        assert_eq!(ring.push(4), Some(1), "the push reports its casualty");
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), [2, 3, 4]);
        assert_eq!(ring.len(), 3, "the length stays at capacity");
    }

    #[test]
    fn order_survives_the_wrap() {
        let mut ring = RingBuffer::new(3);
        for value in 1..=5 {
            let _ = ring.push(value);
        }
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), [3, 4, 5]);
        assert_eq!(ring.get(0), Some(&3));
        assert_eq!(ring.get(2), Some(&5));
        assert_eq!(ring.get(3), None, "out of range, not a wrap-around read");

        ring.pop_front();
        ring.pop_front();
        let _ = ring.push(6);
        let _ = ring.push(7);
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), [5, 6, 7]);
    }

    #[test]
    fn clear_empties_without_leaking_slots() {
        let mut ring = RingBuffer::new(2);
        let _ = ring.push(String::from("a"));
        let _ = ring.push(String::from("b"));
        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.pop_front(), None);
        assert_eq!(ring.iter().count(), 0);
        let _ = ring.push(String::from("c"));
        assert_eq!(ring.front().map(String::as_str), Some("c"));
    }

    #[test]
    #[should_panic(expected = "a ring buffer needs a positive capacity")]
    fn a_zero_capacity_is_refused_with_a_named_message() {
        let _ = RingBuffer::<u8>::new(0);
    }

    #[test]
    fn extend_overloads_like_push_and_iterates_by_reference() {
        let mut ring = RingBuffer::new(4);
        ring.extend([10, 20, 30, 40, 50]);
        let seen: Vec<i32> = (&ring).into_iter().copied().collect();
        assert_eq!(seen, [20, 30, 40, 50], "the oldest two are gone");
    }

    #[test]
    fn owned_iteration_empties_the_buffer_oldest_first() {
        let mut ring = RingBuffer::new(3);
        ring.extend([1, 2, 3, 4]);
        let seen: Vec<i32> = ring.into_iter().collect();
        assert_eq!(seen, [2, 3, 4]);
    }

    #[test]
    fn dropping_a_partly_full_buffer_drops_each_live_value_once() {
        struct Dropper(Rc<RefCell<usize>>);
        impl Drop for Dropper {
            fn drop(&mut self) {
                *self.0.borrow_mut() += 1;
            }
        }

        let drops = Rc::new(RefCell::new(0));
        {
            let mut ring = RingBuffer::new(3);
            for _ in 0..2 {
                let _ = ring.push(Dropper(Rc::clone(&drops)));
            }
        }
        assert_eq!(*drops.borrow(), 2, "two live values, two drops");
    }
}
