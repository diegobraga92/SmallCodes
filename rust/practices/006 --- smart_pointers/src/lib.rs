//! Shared ownership, two ways: `Rc<RefCell<..>>` for a single-threaded tree
//! that points back at its parent through a `Weak` (so the cycle is broken), and
//! `Arc<Mutex<..>>` for a counter shared across real OS threads.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::thread;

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

    /// Spawn `threads` workers, each adding `per_thread`, and sum the result.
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
