use std::sync::Arc;
use std::thread;

use blocking_queue::BoundedQueue;

#[test]
fn pushes_and_pops_in_order() {
    let queue = BoundedQueue::new(4);
    assert!(queue.push(1));
    assert!(queue.push(2));
    assert_eq!(queue.len(), 2);
    assert_eq!(queue.pop(), Some(1));
    assert_eq!(queue.pop(), Some(2));
    assert!(queue.is_empty());
}

#[test]
fn producer_consumer_across_threads() {
    let queue = Arc::new(BoundedQueue::new(2));
    let producer = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || {
            for i in 0..100 {
                queue.push(i);
            }
            queue.close();
        })
    };
    let consumer = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || {
            let mut sum = 0;
            while let Some(v) = queue.pop() {
                sum += v;
            }
            sum
        })
    };
    producer.join().unwrap();
    assert_eq!(consumer.join().unwrap(), (0..100).sum::<i32>());
}

#[test]
fn close_unblocks_pop() {
    let queue = Arc::new(BoundedQueue::<u8>::new(1));
    let waiter = {
        let queue = Arc::clone(&queue);
        thread::spawn(move || queue.pop())
    };
    queue.close();
    assert_eq!(waiter.join().unwrap(), None);
}
