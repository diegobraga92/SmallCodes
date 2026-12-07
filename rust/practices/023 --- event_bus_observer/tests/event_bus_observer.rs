use std::cell::RefCell;
use std::rc::Rc;

use event_bus_observer::EventBus;

#[test]
fn publishes_to_all_subscribers() {
    let bus: EventBus<i32> = EventBus::new();
    let a = Rc::new(RefCell::new(Vec::new()));
    let b = Rc::new(RefCell::new(Vec::new()));

    let a_handle = Rc::clone(&a);
    bus.subscribe(move |event| a_handle.borrow_mut().push(*event));
    let b_handle = Rc::clone(&b);
    bus.subscribe(move |event| b_handle.borrow_mut().push(*event * 10));

    assert_eq!(bus.subscriber_count(), 2);
    bus.publish(&3);
    bus.publish(&5);

    assert_eq!(*a.borrow(), [3, 5]);
    assert_eq!(*b.borrow(), [30, 50]);
}

#[test]
fn subscriber_can_filter() {
    let bus: EventBus<i32> = EventBus::new();
    let evens = Rc::new(RefCell::new(Vec::new()));
    let handle = Rc::clone(&evens);
    bus.subscribe(move |&event| {
        if event % 2 == 0 {
            handle.borrow_mut().push(event);
        }
    });
    for n in 1..=6 {
        bus.publish(&n);
    }
    assert_eq!(*evens.borrow(), [2, 4, 6]);
}

#[test]
fn no_subscribers_is_a_no_op() {
    let bus: EventBus<&str> = EventBus::new();
    bus.publish(&"ignored");
    assert_eq!(bus.subscriber_count(), 0);
}
