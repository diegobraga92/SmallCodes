//! `RefCell` lets a method take `&self` and still mutate, which is exactly what
//! a memoising cache needs: many `&self` readers, an occasional write. The cache
//! computes each key at most once, proven by a hit counter.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;

/// A memoising map: `get_or_insert_with` computes a value only on the first
/// request for a key.
pub struct Memo<K, V> {
    entries: RefCell<HashMap<K, V>>,
    computed: RefCell<u32>,
}

impl<K: Eq + Hash + Clone, V: Clone> Default for Memo<K, V> {
    fn default() -> Self {
        Memo {
            entries: RefCell::new(HashMap::new()),
            computed: RefCell::new(0),
        }
    }
}

impl<K: Eq + Hash + Clone, V: Clone> Memo<K, V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the value for `key`, running `init` only if it is absent.
    pub fn get_or_insert_with(&self, key: K, init: impl FnOnce() -> V) -> V {
        if let Some(value) = self.entries.borrow().get(&key) {
            return value.clone();
        }
        let value = init();
        *self.computed.borrow_mut() += 1;
        self.entries.borrow_mut().insert(key, value.clone());
        value
    }

    /// How many times the initialiser actually ran.
    pub fn computed(&self) -> u32 {
        *self.computed.borrow()
    }

    pub fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
