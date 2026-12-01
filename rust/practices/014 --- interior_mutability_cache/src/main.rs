//! Interior mutability in its most useful shape: a memoising cache behind `&self`.
//!
//! `FnCache` stores `RefCell<HashMap<..>>` so `get(&self, ..)` can turn a miss into an
//! insert without the caller handing out `&mut self`. The catch -- and the reason this
//! item exists -- is that `RefCell` checks borrows at *run time*: the guard has to be
//! alive while the value is read, so `get` returns `Ref<'_, V>`, a handle that holds
//! the borrow. Two consequences are demonstrated by tests:
//!
//! * holding a `Ref` blocks mutation, and asking for `&mut` anyway **panics**;
//! * no `&mut self` reaches the caller, so a `&FnCache` can be shared freely.
//!
//! [`OnceInit`] is the same idea for the one-shot case, built on `OnceLock`, which can
//! hand out `&T` because its guard is a lock rather than a borrow flag.
//!
//! Complexity: `O(1)` average per cache hit, plus `compute` on a miss.

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::hash::Hash;

/// Memoises a pure function, evaluating each key at most once.
///
/// `compute` must be *pure*: it is called while no borrow is held, so consulting the
/// cache from inside it recurses without ever hitting a borrow error.
pub struct FnCache<K, V, F> {
    entries: RefCell<HashMap<K, V>>,
    compute: F,
    /// `Cell` rather than a field behind `borrow_mut`: counting a call should not be
    /// able to fail just because someone is reading an entry.
    calls: Cell<usize>,
}

impl<K, V, F> FnCache<K, V, F>
where
    K: Eq + Hash + Clone,
    F: Fn(&K) -> V,
{
    /// Builds a cache whose misses are served by `compute`.
    pub fn new(compute: F) -> Self {
        Self {
            entries: RefCell::new(HashMap::new()),
            compute,
            calls: Cell::new(0),
        }
    }

    /// Returns the cached value, computing and storing it on a miss.
    ///
    /// The returned `Ref` is the price of `&self`: the borrow guard travels with the
    /// value, so the caller cannot mutate the cache while holding it.
    pub fn get(&self, key: &K) -> Ref<'_, V> {
        self.ensure(key);
        // why: `Ref::map` projects the guard onto one entry, which is how a `&self`
        // method can hand out a reference at all. Without it we would have to copy
        // the value or clone the whole map.
        Ref::map(self.entries.borrow(), |entries| {
            entries.get(key).expect("inserted by ensure()")
        })
    }

    /// Returns an owned copy instead, releasing the borrow immediately.
    pub fn get_cloned(&self, key: &K) -> V
    where
        V: Clone,
    {
        self.get(key).clone()
    }

    /// Inserts a value directly, bypassing `compute`; returns the displaced value.
    ///
    /// # Panics
    /// Panics if any `Ref` from [`FnCache::get`] is still alive.
    pub fn insert(&self, key: K, value: V) -> Option<V> {
        // why: short-lived `borrow_mut` -- the map borrow never outlives the statement,
        // so a `Ref` held elsewhere is the only thing that can make this panic.
        self.entries.borrow_mut().insert(key, value)
    }

    /// Drops every entry, so the next `get` recomputes.
    pub fn clear(&self) {
        self.entries.borrow_mut().clear();
    }

    /// Number of cached entries.
    pub fn len(&self) -> usize {
        self.entries.borrow().len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many times `compute` has run -- the evidence that memoisation works.
    pub fn calls(&self) -> usize {
        self.calls.get()
    }

    fn ensure(&self, key: &K) {
        // why: the `contains_key` borrow is dropped before `insert` takes a mutable
        // one. Holding both would panic, which is the classic `RefCell` mistake.
        if self.entries.borrow().contains_key(key) {
            return;
        }
        self.calls.set(self.calls.get() + 1);
        let value = (self.compute)(key);
        self.entries.borrow_mut().insert(key.clone(), value);
    }
}

/// Runs an initialiser exactly once, even across threads, and hands out `&T`.
pub struct OnceInit<T> {
    cell: std::sync::OnceLock<T>,
}

impl<T> Default for OnceInit<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> OnceInit<T> {
    /// Empty, uninitialised.
    pub fn new() -> Self {
        Self {
            cell: std::sync::OnceLock::new(),
        }
    }

    /// Returns the value, running `init` only if this is the first call.
    ///
    /// `&T` -- not a `Ref` -- because `OnceLock`'s guard is internal: once written, the
    /// value can never move or be cleared, so a plain borrow is sound and `Send`.
    pub fn get_or_init_with(&self, init: impl FnOnce() -> T) -> &T {
        self.cell.get_or_init(init)
    }

    /// Whether the value has already been computed.
    pub fn is_ready(&self) -> bool {
        self.cell.get().is_some()
    }
}

fn main() {
    let squares = FnCache::new(|n: &u64| n * n);
    println!("{} {} {}", squares.get(&9), squares.get(&12), squares.get(&9));
    println!("compute calls: {} entries: {}", squares.calls(), squares.len());

    let config = OnceInit::new();
    let log = config.get_or_init_with(|| String::from("info"));
    println!("log level: {log} (ready: {})", config.is_ready());
}

#[cfg(test)]
mod tests {
    use super::{FnCache, OnceInit};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    use std::thread;

    #[test]
    fn computes_once_per_key() {
        let cache = FnCache::new(|n: &u32| n * 10);
        assert_eq!(*cache.get(&1), 10);
        assert_eq!(*cache.get(&1), 10);
        assert_eq!(*cache.get(&2), 20);
        // Two distinct keys, three lookups: two computations, not three.
        assert_eq!(cache.calls(), 2);
        assert_eq!(cache.len(), 2);
        assert!(!cache.is_empty());
    }

    #[test]
    fn returned_ref_projects_into_the_entry() {
        let cache = FnCache::new(|word: &String| word.chars().count());
        let held = cache.get(&String::from("hello"));
        // The guard is alive, so the projection can be read repeatedly.
        assert_eq!(*held, 5);
        assert_eq!(*held + 1, 6);
    }

    #[test]
    fn get_cloned_does_not_keep_the_borrow() {
        let cache = FnCache::new(|n: &u32| n + 1);
        let value = cache.get_cloned(&1);
        // No `Ref` is alive here, so mutation is allowed.
        assert_eq!(cache.insert(1, 99), Some(2));
        assert_eq!(value, 2);
        assert_eq!(*cache.get(&1), 99);
    }

    #[test]
    fn insert_bypasses_compute_and_clear_forces_recomputation() {
        let cache = FnCache::new(|n: &u32| n * 2);
        cache.insert(5, 1000);
        assert_eq!(cache.calls(), 0, "insert must not run compute");
        assert_eq!(*cache.get(&5), 1000);

        cache.clear();
        assert!(cache.is_empty(), "&self clear must be observable");
        assert_eq!(*cache.get(&5), 10);
        assert_eq!(cache.calls(), 1);
    }

    #[test]
    #[should_panic(expected = "already borrowed")]
    fn mutating_while_a_ref_is_alive_panics() {
        let cache = FnCache::new(|n: &u32| *n);
        let _held = cache.get(&1);
        // why documented, not avoided: `RefCell` turns this borrow conflict into a run
        // time panic instead of a compile error, which is the cost of `&self` mutation.
        cache.insert(2, 22);
    }

    #[test]
    fn memoisation_survives_an_unrelated_insert() {
        let cache = FnCache::new(|n: &u32| n * n);
        assert_eq!(*cache.get(&3), 9);
        cache.insert(4, 0);
        assert_eq!(*cache.get(&3), 9);
        assert_eq!(cache.calls(), 1, "the hit must not recompute");
    }

    #[test]
    fn once_init_runs_the_closure_exactly_once_across_threads() {
        let cell = OnceInit::new();
        let inits = AtomicUsize::new(0);
        let barrier = Arc::new(Barrier::new(8));

        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    // Every thread races to initialise; only one closure may run.
                    barrier.wait();
                    let value = cell.get_or_init_with(|| {
                        inits.fetch_add(1, Ordering::SeqCst);
                        String::from("shared")
                    });
                    assert_eq!(value, "shared");
                });
            }
        });

        assert_eq!(inits.load(Ordering::SeqCst), 1);
        assert!(cell.is_ready());
        // A later call does not re-run the closure and returns the same address.
        let first: *const String = cell.get_or_init_with(|| unreachable!("already set"));
        let second: *const String = cell.get_or_init_with(|| unreachable!("already set"));
        assert_eq!(first, second);
    }
}
