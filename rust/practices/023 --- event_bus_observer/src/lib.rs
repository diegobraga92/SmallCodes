//! The observer pattern as an event bus: subscribers register closures, and
//! `publish` fans an event out to all of them. Single-threaded on purpose —
//! `RefCell` keeps the registration API ergonomic without `&mut self`.

use std::cell::RefCell;

/// A typed publish/subscribe bus.
pub struct EventBus<E> {
    handlers: RefCell<Vec<Box<dyn Fn(&E)>>>,
}

impl<E> Default for EventBus<E> {
    fn default() -> Self {
        EventBus {
            handlers: RefCell::new(Vec::new()),
        }
    }
}

impl<E> EventBus<E> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a handler called for every published event.
    pub fn subscribe(&self, handler: impl Fn(&E) + 'static) {
        self.handlers.borrow_mut().push(Box::new(handler));
    }

    /// Deliver `event` to every current subscriber.
    pub fn publish(&self, event: &E) {
        let handlers = self.handlers.borrow();
        for handler in handlers.iter() {
            handler(event);
        }
    }

    pub fn subscriber_count(&self) -> usize {
        self.handlers.borrow().len()
    }
}
