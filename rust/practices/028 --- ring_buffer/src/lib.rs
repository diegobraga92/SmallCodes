//! A fixed-capacity ring buffer: `Vec<Option<T>>` of the needed size, one `head`, and an index
//! computed modulo the capacity.
//!
//! * **The modulo is what makes it a ring, and it is the only arithmetic in the type.**
//!   `(head + len) % capacity` is the write slot; `head` is the read slot. There is no shifting,
//!   no `drain`, and no allocation after `new`.
//! * **A full buffer overwrites the oldest element.** A queue that refuses when full is a different
//!   data structure (`bounded_blocking_queue`, item 038); a ring buffer's contract is "the last
//!   `capacity` items", which is what a log tail, a metric window and an audio buffer all want.
//! * **`push` returns what it discarded.** A caller that can tell it just dropped an element can
//!   count the loss; one that cannot, cannot.
//! * **Iteration goes oldest to newest.** `Iterator` cannot fix a wrong order at the source, so the
//!   direction is a documented decision, and the wrap test pins it.
//! * **A capacity of zero panics at construction.** A zero-capacity ring would silently drop every
//!   write; a panic is the honest ending for a configuration error.
//! * **No `unsafe`, and no `MaybeUninit`.** `Vec<Option<T>>` costs one discriminant per slot and
//!   buys a `Drop` that runs exactly once per live element, including when a partly full buffer is
//!   dropped. That trade is stated here because the alternative is what the extended lock-free queue exists for.

/// A FIFO of the last `capacity` items pushed into it.
#[derive(Debug, Clone)]
pub struct RingBuffer<T> {
    slots: Vec<Option<T>>,
    head: usize,
    len: usize,
}

impl<T> RingBuffer<T> {
    /// Panics when `capacity` is zero: a ring that cannot hold anything is a caller's bug.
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
        self.len == self.slots.len()
    }

    /// Pushes at the tail, overwriting the oldest element when full. Returns the overwritten
    /// element, so the caller knows it discarded something.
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

    /// Removes and returns the oldest element.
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

    pub fn clear(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.head = 0;
        self.len = 0;
    }

    /// Oldest to newest: the only order in which a FIFO makes sense to read.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        (0..self.len).filter_map(move |index| self.get(index))
    }
}

impl<T> Extend<T> for RingBuffer<T> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        for value in iter {
            self.push(value);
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

#[cfg(test)]
mod tests {
    use super::*;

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
            ring.push(value);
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
            ring.push(value);
        }
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), [3, 4, 5]);
        assert_eq!(ring.get(0), Some(&3));
        assert_eq!(ring.get(2), Some(&5));
        assert_eq!(ring.get(3), None, "out of range, not a wrap-around read");

        ring.pop_front();
        ring.pop_front();
        ring.push(6);
        ring.push(7);
        assert_eq!(ring.iter().copied().collect::<Vec<_>>(), [5, 6, 7]);
    }

    #[test]
    fn clear_empties_without_leaking_slots() {
        let mut ring = RingBuffer::new(2);
        ring.push(String::from("a"));
        ring.push(String::from("b"));
        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.pop_front(), None);
        assert_eq!(ring.iter().count(), 0);
        ring.push(String::from("c"));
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
    fn dropping_a_partly_full_buffer_drops_each_live_value_once() {
        use std::cell::RefCell;
        use std::rc::Rc;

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
                ring.push(Dropper(Rc::clone(&drops)));
            }
        }
        assert_eq!(*drops.borrow(), 2, "two live values, two drops");
    }
}
