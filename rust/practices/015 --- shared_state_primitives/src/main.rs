//! The same shared append-only log, built twice, so the choice is visible.
//!
//! `LocalLog` is `Rc<RefCell<Vec<String>>>`: no atomics, cloning is a refcount bump, and
//! a borrow conflict **panics**. `ThreadLog` is `Arc<Mutex<Vec<String>>>`: atomic
//! refcount, locking, and a conflict **blocks** (or poisons on panic). Both implement
//! [`SharedLog`], so one behaviour suite runs against each -- the point is not that one
//! is better, but that "single-threaded, cheap, `!Send`" and "shared, atomic, `Send`"
//! are different products.
//!
//! Chosen deliberately:
//!
//! | | `Rc<RefCell<_>>` | `Arc<Mutex<_>>` |
//! |---|---|---|
//! | clone cost | non-atomic increment | atomic increment |
//! | conflict | panic, immediately | block until released |
//! | across threads | impossible (`!Send`) | allowed |
//! | shared borrows | many readers at once | one holder at a time |
//! | failure mode | `BorrowMutError` | deadlock / poison |
//!
//! Complexity: `record` O(1) amortised, `snapshot` O(n), `len` O(1).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

/// A shared, append-only log of strings.
///
/// Deliberately object-safe (`&str` rather than `impl Into<String>`): the two
/// implementations differ in their sharing machinery, not their API.
pub trait SharedLog {
    /// Appends one entry.
    fn record(&self, entry: &str);

    /// Number of entries recorded so far.
    fn len(&self) -> usize;

    /// Whether nothing has been recorded.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A copy of every entry, in order.
    fn snapshot(&self) -> Vec<String>;
}

/// Single-threaded log: `Rc` to share, `RefCell` to mutate through `&self`.
#[derive(Clone, Default)]
pub struct LocalLog {
    entries: Rc<RefCell<Vec<String>>>,
}

impl LocalLog {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether two handles point at the same buffer (they share, they do not copy).
    pub fn shares_buffer_with(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.entries, &other.entries)
    }

    /// Reads the first entry while trying to append -- always a borrow conflict.
    ///
    /// Exists to make the panic reachable from a test: with `RefCell` the compiler cannot
    /// see the overlap, so the check happens at run time.
    pub fn first_and_append(&self, entry: &str) -> Option<String> {
        let reading = self.entries.borrow();
        let first = reading.first().cloned();
        // why: the conflicting `borrow_mut` is the point -- this panics with "already
        // borrowed". With a `Mutex` the same code would deadlock instead.
        self.entries.borrow_mut().push(entry.to_owned());
        first
    }
}

impl SharedLog for LocalLog {
    fn record(&self, entry: &str) {
        // why: the `borrow_mut` guard ends with the statement, so a reader cannot be
        // starved and a second append in the same statement would panic rather than queue.
        self.entries.borrow_mut().push(entry.to_owned());
    }

    fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    fn snapshot(&self) -> Vec<String> {
        self.entries.borrow().clone()
    }
}

/// Cross-thread log: `Arc` to share, `Mutex` to mutate through `&self`.
#[derive(Clone, Default)]
pub struct ThreadLog {
    entries: Arc<Mutex<Vec<String>>>,
}

impl ThreadLog {
    /// An empty log.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether two handles point at the same buffer.
    pub fn shares_buffer_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.entries, &other.entries)
    }

    fn lock(&self) -> MutexGuard<'_, Vec<String>> {
        // why: a panic in another thread poisons the mutex, after which every `lock()`
        // returns `Err` forever. For an append-only log the data is still a valid `Vec`,
        // so recovering beats turning one panic into a permanently unusable log.
        self.entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl SharedLog for ThreadLog {
    fn record(&self, entry: &str) {
        self.lock().push(entry.to_owned());
    }

    fn len(&self) -> usize {
        self.lock().len()
    }

    fn snapshot(&self) -> Vec<String> {
        self.lock().clone()
    }
}

fn main() {
    let local = LocalLog::new();
    local.record("start");
    local.record("work");

    let shared = ThreadLog::new();
    shared.record("start");

    println!("local: {:?}", local.snapshot());
    println!("shared: {:?} (len {})", shared.snapshot(), shared.len());
}

#[cfg(test)]
mod tests {
    use super::{LocalLog, SharedLog, ThreadLog};
    use std::thread;

    /// One behaviour suite, run against both implementations.
    fn check_contract<L: SharedLog>(make: impl Fn() -> L) {
        let log = make();
        assert!(log.is_empty());
        assert_eq!(log.len(), 0);

        log.record("a");
        log.record("b");
        assert_eq!(log.len(), 2);
        assert!(!log.is_empty());

        let snapshot = log.snapshot();
        assert_eq!(snapshot, vec!["a".to_owned(), "b".to_owned()]);

        log.record("c");
        // The snapshot was a copy, so it is unaffected by later writes.
        assert_eq!(snapshot.len(), 2);
        assert_eq!(log.len(), 3);
        assert_eq!(log.snapshot().last().map(String::as_str), Some("c"));
    }

    #[test]
    fn local_log_satisfies_the_contract() {
        check_contract(LocalLog::new);
    }

    #[test]
    fn thread_log_satisfies_the_contract() {
        check_contract(ThreadLog::new);
    }

    #[test]
    fn clones_share_one_buffer_in_both_implementations() {
        let local = LocalLog::new();
        let local_clone = local.clone();
        assert!(local.shares_buffer_with(&local_clone));
        local.record("x");
        assert_eq!(local_clone.len(), 1, "a clone is a handle, not a copy");

        let shared = ThreadLog::new();
        let shared_clone = shared.clone();
        assert!(shared.shares_buffer_with(&shared_clone));
        shared_clone.record("y");
        assert_eq!(shared.snapshot(), vec!["y".to_owned()]);

        // Two separately constructed logs do not share.
        assert!(!ThreadLog::new().shares_buffer_with(&ThreadLog::new()));
    }

    #[test]
    fn thread_log_accepts_concurrent_writers_without_losing_entries() {
        let log = ThreadLog::new();
        thread::scope(|scope| {
            for writer in 0..4 {
                let log = log.clone();
                scope.spawn(move || {
                    for entry in 0..25 {
                        log.record(&format!("{writer}:{entry}"));
                    }
                });
            }
        });

        assert_eq!(log.len(), 100);
        let snapshot = log.snapshot();
        assert_eq!(snapshot.len(), 100);
        // Every writer's whole range is present: no lost updates.
        for writer in 0..4 {
            let written = snapshot.iter().filter(|e| e.starts_with(&format!("{writer}:")));
            assert_eq!(written.count(), 25);
        }
    }

    #[test]
    fn a_poisoned_thread_log_still_yields_its_data() {
        let log = ThreadLog::new();
        log.record("before");

        let doomed = log.clone();
        let handle = thread::spawn(move || {
            let _guard = doomed.lock();
            // Panicking while holding the guard poisons the mutex.
            panic!("writer died mid-write");
        });
        assert!(handle.join().is_err(), "the writer thread must panic");

        // why: without `PoisonError::into_inner` this would be `Err` forever and the log
        // would be unusable after a single unrelated panic.
        log.record("after");
        assert_eq!(log.snapshot(), vec!["before".to_owned(), "after".to_owned()]);
    }

    #[test]
    #[should_panic(expected = "already borrowed")]
    fn local_log_panics_instead_of_blocking() {
        let log = LocalLog::new();
        log.record("first");
        // why documented rather than avoided: `RefCell` cannot see the overlap at compile
        // time, so the mistake surfaces as a panic. The `Mutex` version would deadlock.
        log.first_and_append("second");
    }

    #[test]
    fn the_trait_is_object_safe() {
        let logs: Vec<Box<dyn SharedLog>> = vec![Box::new(LocalLog::new()), Box::new(ThreadLog::new())];
        for log in &logs {
            log.record("polymorphic");
        }
        let lengths: Vec<usize> = logs.iter().map(|log| log.len()).collect();
        assert_eq!(lengths, vec![1, 1]);
    }
}
