use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

pub struct BoundedQueue<T> {
    cap: usize,
    inner: Mutex<VecDeque<T>>,
    not_full: Condvar,
    not_empty: Condvar,
}

impl<T> BoundedQueue<T> {
    pub fn new(cap: usize) -> Self {
        assert!(cap > 0, "capacity must be > 0");
        Self {
            cap,
            inner: Mutex::new(VecDeque::with_capacity(cap)),
            not_full: Condvar::new(),
            not_empty: Condvar::new(),
        }
    }

    pub fn push(&self, item: T) {
        let mut q = self.inner.lock().unwrap();
        while q.len() == self.cap {
            q = self.not_full.wait(q).unwrap();
        }
        q.push_back(item);
        self.not_empty.notify_one();
    }

    pub fn pop(&self) -> T {
        let mut q = self.inner.lock().unwrap();
        while q.is_empty() {
            q = self.not_empty.wait(q).unwrap();
        }
        let item = q.pop_front().unwrap();
        self.not_full.notify_one();
        item
    }

    pub fn try_push(&self, item: T) -> Result<(), T> {
        let mut q = self.inner.lock().unwrap();
        if q.len() == self.cap {
            return Err(item);
        }
        q.push_back(item);
        self.not_empty.notify_one();
        Ok(())
    }

    pub fn try_pop(&self) -> Option<T> {
        let mut q = self.inner.lock().unwrap();
        let item = q.pop_front()?;
        self.not_full.notify_one();
        Some(item)
    }

    pub fn len(&self) -> usize {
        self.inner.lock().unwrap().len()
    }
}

fn main() {
    // ---------- 1. Single-threaded sanity checks ----------
    println!("== try_push / try_pop ==");
    let q = BoundedQueue::new(2);
    assert!(q.try_push("a").is_ok());
    assert!(q.try_push("b").is_ok());
    assert_eq!(q.try_push("c"), Err("c"), "queue should reject when full");
    assert_eq!(q.try_pop(), Some("a"));
    assert_eq!(q.try_pop(), Some("b"));
    assert_eq!(q.try_pop(), None, "queue should be empty");
    println!("single-threaded OK\n");

    // ---------- 2. Producer / consumer, cap = 3 ----------
    // 2 producers push 10 items each; 1 consumer pops 20 and sums them.
    // Capacity of 3 forces push() to actually block.
    println!("== producer / consumer, cap = 3 ==");
    const CAP: usize = 3;
    const PER_PRODUCER: usize = 10;
    const N_PRODUCERS: usize = 2;

    let q = Arc::new(BoundedQueue::new(CAP));

    let producers: Vec<_> = (0..N_PRODUCERS)
        .map(|p| {
            let q = q.clone();
            thread::spawn(move || {
                for i in 0..PER_PRODUCER {
                    let v = p * 100 + i;
                    q.push(v);
                    println!("  produced {v}");
                    thread::sleep(Duration::from_millis(10)); // slow down to observe blocking
                }
            })
        })
        .collect();

    let total = N_PRODUCERS * PER_PRODUCER;
    let consumer = {
        let q = q.clone();
        thread::spawn(move || {
            let mut sum = 0usize;
            for _ in 0..total {
                let v = q.pop(); // blocks when empty
                sum += v;
                println!("  consumed {v}");
                thread::sleep(Duration::from_millis(15)); // slower than producers
            }
            sum
        })
    };

    for p in producers {
        p.join().unwrap();
    }
    let sum = consumer.join().unwrap();

    // 0..10, 100..110 → 45 + 1045 = 1090
    let expected: usize = (0..PER_PRODUCER).chain(100..100 + PER_PRODUCER).sum();
    assert_eq!(sum, expected);
    assert_eq!(q.len(), 0, "queue should be drained at the end");
    println!("consumer sum = {sum} (expected {expected}) ✓\n");

    // ---------- 3. Blocking proof: pop on empty blocks until push ----------
    println!("== pop blocks until push ==");
    let q = Arc::new(BoundedQueue::new(1));
    let start = std::time::Instant::now();

    let waiter = {
        let q = q.clone();
        thread::spawn(move || q.pop())
    };

    // If pop is truly blocking, it should not return within 200 ms.
    thread::sleep(Duration::from_millis(200));
    assert!(waiter.is_finished() == false, "pop returned too early!");

    q.push(42);
    let got = waiter.join().unwrap();
    assert_eq!(got, 42);
    let elapsed = start.elapsed();
    assert!(elapsed >= Duration::from_millis(200));
    println!("pop returned {got} after ~{elapsed:?} ✓\n");

    println!("All checks passed.");
}
