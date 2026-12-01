//! Box, Rc, Arc, RefCell and Mutex in one small set of examples.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub enum List {
    Cons(i32, Box<List>),
    Nil,
}

impl List {
    pub fn sum(&self) -> i32 {
        match self {
            Self::Cons(value, tail) => value + tail.sum(),
            Self::Nil => 0,
        }
    }
}

pub struct Node {
    pub value: i32,
    pub next: Option<Rc<RefCell<Node>>>,
}

pub fn shared_node(value: i32) -> Rc<RefCell<Node>> {
    Rc::new(RefCell::new(Node { value, next: None }))
}

pub type Counter = Arc<Mutex<i32>>;

pub fn increment(counter: &Counter) {
    *counter.lock().unwrap() += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxed_list_is_recursive() {
        let list = List::Cons(1, Box::new(List::Cons(2, Box::new(List::Nil))));
        assert_eq!(list.sum(), 3);
    }

    #[test]
    fn rc_and_refcell_share_mutation() {
        let head = shared_node(1);
        let tail = shared_node(2);
        head.borrow_mut().next = Some(Rc::clone(&tail));
        tail.borrow_mut().value = 5;
        assert_eq!(head.borrow().next.as_ref().unwrap().borrow().value, 5);
        assert_eq!(Rc::strong_count(&tail), 2);
    }

    #[test]
    fn arc_and_mutex_share_across_threads() {
        let counter = Arc::new(Mutex::new(0));
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let counter = Arc::clone(&counter);
                std::thread::spawn(move || increment(&counter))
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        assert_eq!(*counter.lock().unwrap(), 4);
    }
}
