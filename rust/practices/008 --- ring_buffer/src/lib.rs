//! A fixed-capacity ring buffer that overwrites the oldest value once full and
//! iterates oldest-to-newest, accounting for wrap-around.

/// A fixed-capacity buffer that overwrites the oldest element when full.
pub struct RingBuffer<T> {
    slots: Vec<Option<T>>,
    next: usize,
    filled: usize,
}

impl<T> RingBuffer<T> {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        let mut slots = Vec::with_capacity(capacity);
        slots.resize_with(capacity, || None);
        RingBuffer {
            slots,
            next: 0,
            filled: 0,
        }
    }

    /// Write a value, evicting the oldest if the buffer is already full.
    pub fn push(&mut self, value: T) {
        let cap = self.slots.len();
        self.slots[self.next] = Some(value);
        self.next = (self.next + 1) % cap;
        if self.filled < cap {
            self.filled += 1;
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn len(&self) -> usize {
        self.filled
    }

    pub fn is_empty(&self) -> bool {
        self.filled == 0
    }

    /// Contents oldest-to-newest, accounting for wrap-around once full.
    pub fn snapshot(&self) -> Vec<&T> {
        let cap = self.slots.len();
        let mut out = Vec::with_capacity(self.filled);
        if self.filled < cap {
            for slot in &self.slots[..self.filled] {
                out.push(slot.as_ref().unwrap());
            }
        } else {
            for i in 0..cap {
                let idx = (self.next + i) % cap;
                out.push(self.slots[idx].as_ref().unwrap());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_then_overwrites() {
        let mut ring = RingBuffer::new(3);
        ring.push(1);
        ring.push(2);
        assert_eq!(ring.len(), 2);
        assert_eq!(ring.snapshot(), [&1, &2]);
        ring.push(3);
        ring.push(4); // overwrites 1
        assert_eq!(ring.len(), 3);
        assert_eq!(ring.snapshot(), [&2, &3, &4]);
        assert!(!ring.is_empty());
    }

    #[test]
    fn empty_buffer_reports_capacity() {
        let ring: RingBuffer<u8> = RingBuffer::new(5);
        assert!(ring.is_empty());
        assert_eq!(ring.capacity(), 5);
        assert_eq!(ring.snapshot(), Vec::<&u8>::new());
    }
}
