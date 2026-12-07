use scheduler_timers::{Debouncer, TimerHeap};

#[test]
fn timers_fire_in_deadline_order() {
    let mut heap = TimerHeap::new();
    heap.schedule(30, 3);
    heap.schedule(10, 1);
    heap.schedule(20, 2);
    assert_eq!(heap.pending(), 3);
    assert_eq!(heap.pop_due(5), Vec::<u64>::new());
    assert_eq!(heap.pop_due(15), [1]);
    assert_eq!(heap.pop_due(100), [2, 3]);
    assert_eq!(heap.pending(), 0);
}

#[test]
fn cancelled_timers_do_not_fire() {
    let mut heap = TimerHeap::new();
    heap.schedule(10, 1);
    heap.schedule(10, 2);
    heap.cancel(1);
    assert_eq!(heap.pop_due(10), [2]);
}

#[test]
fn debouncer_fires_after_the_window() {
    let mut debouncer = Debouncer::new(10);
    debouncer.record(0);
    assert!(!debouncer.take_due(5)); // still within the window
    assert!(debouncer.take_due(10)); // window elapsed
    assert!(!debouncer.take_due(20)); // already fired
}

#[test]
fn recordings_reset_the_clock() {
    let mut debouncer = Debouncer::new(10);
    debouncer.record(0);
    debouncer.record(8); // burst continues
    assert!(!debouncer.take_due(12)); // only 4 ticks since last event
    assert!(debouncer.take_due(18));
}
