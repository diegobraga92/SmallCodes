//! Smart pointers and interior mutability: `Box` for recursive data, `Rc` /
//! `Weak` for shared tree ownership without a cycle, `RefCell` so a `&self`
//! method can memoise, and `Arc<Mutex<..>>` for a counter hammered by threads.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::thread;

/// `Box` makes a recursive enum finite-sized: a cons list.
#[derive(Debug, PartialEq, Eq)]
pub enum List<T> {
    Nil,
    Cons(T, Box<List<T>>),
}

impl<T> List<T> {
    /// Prepend a value, reusing the old list behind a `Box`.
    pub fn push(self, value: T) -> List<T> {
        List::Cons(value, Box::new(self))
    }

    pub fn len(&self) -> usize {
        match self {
            List::Nil => 0,
            List::Cons(_, tail) => 1 + tail.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, List::Nil)
    }
}

/// A tree node whose children are strongly held and whose parent is a `Weak`
/// reference, so dropping the root frees the whole subtree.
pub struct Node {
    pub value: i32,
    children: RefCell<Vec<Rc<Node>>>,
    parent: RefCell<Weak<Node>>,
}

impl Node {
    pub fn new(value: i32) -> Rc<Node> {
        Rc::new(Node {
            value,
            children: RefCell::new(Vec::new()),
            parent: RefCell::new(Weak::new()),
        })
    }

    /// Attach `child` under `parent`, recording the back-edge as a `Weak`.
    pub fn add_child(parent: &Rc<Node>, child: Rc<Node>) {
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(child);
    }

    pub fn child_count(&self) -> usize {
        self.children.borrow().len()
    }

    /// Read the parent's value via `upgrade`, which is `None` if it was dropped.
    pub fn parent_value(&self) -> Option<i32> {
        self.parent.borrow().upgrade().map(|p| p.value)
    }
}

/// A memoising map: `get_or_insert_with` computes a value only on the first
/// request for a key, through `&self` thanks to `RefCell`.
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

/// A counter shared by cloning the `Arc`; each thread locks only to add.
#[derive(Clone, Default)]
pub struct SharedCounter {
    inner: Arc<Mutex<u64>>,
}

impl SharedCounter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn increment(&self, by: u64) {
        let mut guard = self.inner.lock().unwrap();
        *guard += by;
    }

    pub fn value(&self) -> u64 {
        *self.inner.lock().unwrap()
    }

    /// Spawn `threads` workers, each adding `per_thread`, and join them all.
    pub fn hammer(&self, threads: usize, per_thread: u64) {
        let mut handles = Vec::new();
        for _ in 0..threads {
            let counter = self.clone();
            handles.push(thread::spawn(move || {
                for _ in 0..per_thread {
                    counter.increment(1);
                }
            }));
        }
        for handle in handles {
            handle.join().unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxed_cons_list_counts() {
        let list = List::<i32>::Nil.push(1).push(2).push(3);
        assert_eq!(list.len(), 3);
        assert!(!list.is_empty());
        match &list {
            List::Cons(head, _) => assert_eq!(*head, 3),
            List::Nil => panic!("should not be empty"),
        }
        assert!(List::<i32>::Nil.is_empty());
    }

    #[test]
    fn tree_links_via_weak_parent() {
        let root = Node::new(1);
        let child = Node::new(2);
        Node::add_child(&root, child.clone());
        assert_eq!(root.child_count(), 1);
        assert_eq!(child.parent_value(), Some(1));
    }

    #[test]
    fn dropping_root_frees_children() {
        let root = Node::new(10);
        let child = Node::new(20);
        Node::add_child(&root, child.clone());
        assert_eq!(Rc::strong_count(&child), 2);
        drop(root);
        assert_eq!(child.parent_value(), None);
        assert_eq!(Rc::strong_count(&child), 1);
    }

    #[test]
    fn memo_computes_each_key_once() {
        let memo: Memo<u32, u32> = Memo::new();
        assert_eq!(memo.get_or_insert_with(2, || 2 * 2), 4);
        assert_eq!(memo.get_or_insert_with(2, || unreachable!("cached")), 4);
        assert_eq!(memo.computed(), 1);
        assert_eq!(memo.len(), 1);
        assert!(!memo.is_empty());
    }

    #[test]
    fn memo_computes_distinct_keys_separately() {
        let memo: Memo<&str, usize> = Memo::new();
        assert_eq!(memo.get_or_insert_with("a", || 1), 1);
        assert_eq!(memo.get_or_insert_with("b", || 2), 2);
        assert_eq!(memo.get_or_insert_with("a", || 99), 1);
        assert_eq!(memo.computed(), 2);
    }

    #[test]
    fn arc_mutex_counter_is_race_free() {
        let counter = SharedCounter::new();
        counter.hammer(8, 1_000);
        assert_eq!(counter.value(), 8_000);
    }

    #[test]
    fn cloned_handles_share_one_counter() {
        let a = SharedCounter::new();
        let b = a.clone();
        a.increment(5);
        b.increment(7);
        assert_eq!(a.value(), 12);
        assert_eq!(b.value(), 12);
    }
}
