//! Bounded ring buffer + sliding-window rate limiter.
//!
//! SIMPLE: Two pieces of pure logic, no HTTP, no async — easy to unit-test.
//!   1. `RingBuffer<T>` — fixed-size FIFO queue. Pushing when full evicts the
//!      oldest element. Capacity never grows; no reallocation after creation.
//!   2. `SlidingWindowLimiter` — uses `RingBuffer<Instant>` per user to enforce
//!      "no more than N events in any W-second window".
//!
//! PROD: This file would typically also expose a `trait Limiter` so different
//! strategies (sliding window, token bucket, per-IP, per-route) can be swapped
//! and mocked in tests. I skipped the trait to keep this 2-file review tight;
//! in an interview, mention that you *would* extract a trait so the middleware
//! is testable without a real clock.

use std::collections::HashMap;
use std::mem::MaybeUninit;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ─────────────────────────────────────────────────────────────────────
// RingBuffer<T>
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: Think of a ring buffer as a tray with N numbered slots laid out in a
// circle. You write new values at `start + len` (wrapping around if needed)
// and you read old values at `start`. When the tray is full and you push a new
// value, the *oldest* value (at `start`) is evicted to make room.
//
// Diagram, capacity = 5, start = 2, len = 3 (a, b, c are the live values):
//
//   slots:  [ ??, ??, a,  b,  c ]
//   index:    0   1  2   3   4
//                   ^start       (next push goes at index 0, wrapping around)
//
// PROD: In production, just use `VecDeque<T>`. This exercise exists to *show*
// you understand what `VecDeque` does internally — the unsafe, the `Drop`
// invariant, the wraparound arithmetic. Real uses of hand-rolled ring buffers
// appear in audio DSP, network drivers, SPSC queues, and lock-free loggers.

pub struct RingBuffer<T> {
    // SIMPLE: `Box<[MaybeUninit<T>]>` is a heap-allocated array of "possibly
    // not-yet-initialised" values. `MaybeUninit` tells the compiler: "some
    // slots might be empty; don't run `Drop` on them, and don't let me read
    // them as `T` without proving they're real." That's the whole reason
    // this code is safe to write — `MaybeUninit` gives us *safe* raw memory.
    slots: Box<[MaybeUninit<T>]>,

    // SIMPLE: The physical index (0..capacity) of the oldest live element.
    start: usize,

    // SIMPLE: How many live elements currently exist (0..=capacity).
    // `start` says "where the front is"; `len` says "how far to walk".
    // Invariant: `len <= slots.len()` at all times.
    len: usize,
}

impl<T> RingBuffer<T> {
    pub fn with_capacity(cap: usize) -> Self {
        // SIMPLE: `assert!` here is a "bug in the caller" guard. A zero-cap
        // ring buffer makes no sense — you could never push anything.
        assert!(cap > 0, "capacity must be non-zero");

        // SIMPLE: Allocate `cap` uninitialised slots. Note: this does **not**
        // call `T::default()` — the slots are truly empty until `push_back`.
        let slots = (0..cap)
            .map(|_| MaybeUninit::uninit())
            .collect::<Box<[_]>>();

        Self {
            slots,
            start: 0,
            len: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_full(&self) -> bool {
        self.len == self.slots.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Push at the back; if full, evict the oldest and return it.
    pub fn push_back(&mut self, v: T) -> Option<T> {
        let cap = self.slots.len();

        if self.len == cap {
            // ── Branch 1: buffer is FULL → evict the oldest ────────────
            //
            // SIMPLE: Read out the value at `start` (moving it out so the
            // caller gets it back), then write the new value in the same
            // slot, then advance `start`. `len` stays the same (still full).
            //
            // PROD: Returning the evicted value is intentional — it forces
            // the caller to consciously decide (log it, drop it, count it
            // in metrics) rather than silently losing it.
            //
            // SAFETY: `len == cap` means every slot is initialised, so
            // reading at `start` is safe. `assume_init_read` *moves* the
            // value out; we immediately overwrite the slot, so the source
            // value is never dropped twice.
            let evicted = unsafe { self.slots[self.start].assume_init_read() };
            self.slots[self.start] = MaybeUninit::new(v);
            self.start = (self.start + 1) % cap; // wraparound
            Some(evicted)
        } else {
            // ── Branch 2: buffer has room → write at the tail ────────
            //
            // SIMPLE: Tail index is `(start + len) % cap`. Write there, then
            // bump `len`. `start` is unchanged.
            //
            // SAFETY: overwriting a `MaybeUninit` slot is unconditionally
            // safe — no old value needs dropping because `MaybeUninit`
            // doesn't track one.
            let idx = (self.start + self.len) % cap;
            self.slots[idx] = MaybeUninit::new(v);
            self.len += 1;
            None
        }
    }

    pub fn pop_front(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let cap = self.slots.len();

        // SIMPLE: Move out the value at `start`, mark the slot as empty again
        // (so `Drop` won't try to drop it), and advance `start`.
        //
        // SAFETY: `len > 0` guarantees the slot at `start` is live.
        // Replacing it with `MaybeUninit::uninit()` is the *crucial* step —
        // if we forgot it, `Drop` would later try to drop the moved-out
        // value again (double-free / UB).
        let v = unsafe { self.slots[self.start].assume_init_read() };
        self.slots[self.start] = MaybeUninit::uninit();
        self.start = (self.start + 1) % cap;
        self.len -= 1;
        Some(v)
    }

    pub fn front(&self) -> Option<&T> {
        if self.len == 0 {
            return None;
        }
        // SAFETY: `len > 0` ⇒ the slot at `start` is initialised. `assume_init_ref`
        // gives a `&T` without taking ownership.
        Some(unsafe { self.slots[self.start].assume_init_ref() })
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter { rb: self, i: 0 }
    }

    // PROD: A real ring buffer also gets:
    //   - `push_back_with(f)` for "grow or evict" policies
    //   - `drain()` to consume all live elements
    //   - `retain(|&x| ...)` for filtering
    //   - `Extend<T>` / `FromIterator<T>` impls
    //   - `Debug` that iterates the live window, not `slots.len()`
    // Each of these is 5-10 lines of unsafe; we skip them here to stay focused.
}

// SIMPLE: The iterator walks `len` elements from `start`, wrapping via `% cap`.
// Q: Why not return `&[T]` (two slices)? Because the buffer wraps — you'd
//    need two disjoint slices `&slots[start..]` and `&slots[..end]`. `VecDeque`
//    exposes this as `.as_slices()`. An iterator abstracts over that.
pub struct Iter<'a, T> {
    rb: &'a RingBuffer<T>,
    i: usize,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        if self.i >= self.rb.len {
            return None;
        }
        let cap = self.rb.slots.len();
        let idx = (self.rb.start + self.i) % cap;
        self.i += 1;
        // SAFETY: `i < len` ⇒ the logical index maps to an initialised slot.
        Some(unsafe { self.rb.slots[idx].assume_init_ref() })
    }

    // PROD: implement `size_hint` too — it lets `.collect()` preallocate and
    // makes `ExactSizeIterator` possible. 2 lines, real perf win.
}

// SIMPLE: `Drop` is what frees the *live* elements. If we didn't write this
// manually, the default `Drop` for `Box<[MaybeUninit<T>]>` would do nothing
// (because `MaybeUninit<T>` deliberately never drops its contents) — so
// every `T` inside would leak.
impl<T> Drop for RingBuffer<T> {
    fn drop(&mut self) {
        let cap = self.slots.len();
        // SIMPLE: Walk the *live* window (0..len from `start`), dropping each
        // initialised value exactly once. Iterating `0..cap` would be wrong:
        // it would try to drop uninitialised slots (UB) or double-drop already
        // dropped slots (also UB).
        //
        // Q: What if one `T::drop` panics? Then the rest leak. That's the
        //    same behaviour as std's `VecDeque` — you'd need `catch_unwind`
        //    per slot to be panic-safe. Mention it, don't fix it.
        for i in 0..self.len {
            let idx = (self.start + i) % cap;
            // SAFETY: exactly the live elements, in logical order.
            unsafe {
                self.slots[idx].assume_init_drop();
            }
        }
    }
}

// SIMPLE: We do **not** write `unsafe impl Send`/`unsafe impl Sync` — they
// are auto-derived from `MaybeUninit<T>`, which mirrors `T`'s own auto-trait
// bounds. If you ever add a `Cell<T>` field, `Sync` would vanish — and that
// would be *correct*.
// Q: Is `RingBuffer<T>` `Sync` when `T: Send`? Yes — because all mutators take
//    `&mut self`, `Sync` is trivially satisfied. `&RingBuffer` can be shared.

// ─────────────────────────────────────────────────────────────────────
// SlidingWindowLimiter
// ─────────────────────────────────────────────────────────────────────
//
// SIMPLE: "Allow at most `limit` calls in any rolling `window`."
// The "sliding" part: instead of resetting a counter every minute, we keep the
// timestamps of the last `limit` calls and evict any that are older than
// `window` whenever we check. This is *exact* — no burst allowed over the limit.
//
// PROD gaps (each is a real interview follow-up):
//   - Single `Mutex<HashMap>` → hot-lock under load. Fix: shard by `hash(key) % N`,
//     or use `DashMap`, or use a per-key `Mutex` (finer granularity).
//   - Check is sync — under extreme QPS this blocks tokio's worker thread.
//     Fix: sharded locks are microseconds; if you truly need it, `spawn_blocking`.
//   - If the action *after* the check fails (e.g. DB error), the rate-limit slot
//     is still consumed. That's usually fine (limits are "attempts", not "successes")
//     but be prepared to discuss it.
//   - Only per-user. Real limiters also limit per-IP, per-route, globally.
//   - Single-process only. Two replicas → each has its own map → real limit
//     is `2 * limit`. Fix: Redis with `INCR`+`EXPIRE` or a Lua sliding window.
//   - Memory per key is `limit * 16` bytes. At 1M users × 10 limit that's
//     160 MB. Fix: count-min sketch for approximate-but-bounded limits.

pub struct SlidingWindowLimiter {
    // SIMPLE: A plain `std::sync::Mutex` — not `tokio::sync::Mutex` — because
    // the critical section is a handful of arithmetic ops, no `.await` inside.
    // Rule of thumb: use `std::sync::Mutex` unless you must hold the guard
    // across an await point.
    //
    // PROD: `parking_lot::Mutex` is faster and doesn't poison on panic.
    inner: Mutex<HashMap<String, RingBuffer<Instant>>>,
    limit: usize,
    window: Duration,
}

impl SlidingWindowLimiter {
    pub fn new(limit: usize, window: Duration) -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
            limit,
            window,
        }
    }

    /// Ok(()) → allowed. Err(retry_after) → rejected, retry in this long.
    pub fn check(&self, key: &str) -> Result<(), Duration> {
        // SIMPLE: `Instant::now()` is monotonic — it only moves forward,
        // even if NTP corrects the wall clock. `SystemTime` can jump
        // backwards, which would let an attacker bypass the window by
        // triggering a clock update. Always use `Instant` for durations.
        let now = Instant::now();

        // SIMPLE: If a previous holder panicked, the Mutex is "poisoned".
        // We recover with `into_inner()` rather than crashing — a corrupted
        // timestamp buffer is less bad than taking down the whole service.
        //
        // PROD: In a rate limiter, poisoning recovery is actually correct —
        // we don't need the invariant to be perfect across a crash.
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        // SIMPLE: Get (or create) this key's buffer.
        // PROD: `key.to_owned()` allocates a String on every call — even
        // when the entry already exists. In a hot path, use a `HashMap<u64, _>`
        // keyed by `xxh3(key)`, or interning. For a demo it's fine.
        let buf = map
            .entry(key.to_owned())
            .or_insert_with(|| RingBuffer::with_capacity(self.limit));

        // SIMPLE: Evict any timestamps that have fallen out of the window.
        // The buffer is sorted by insertion time (we always push `now`, and
        // time is monotonic), so the oldest is at the front — we pop until
        // the front is within the window.
        while let Some(oldest) = buf.front() {
            if now.duration_since(*oldest) > self.window {
                buf.pop_front();
            } else {
                break;
            }
        }

        // SIMPLE: If we're still at the limit, the request must wait until
        // the *oldest* surviving timestamp ages out. That's the retry-after.
        if buf.len() >= self.limit {
            let oldest = *buf.front().unwrap();
            return Err(self.window - now.duration_since(oldest));
        }

        // SIMPLE: Room available — record this attempt and allow it.
        buf.push_back(now);
        Ok(())
    }

    /// Remove idle keys so the map doesn't grow forever.
    pub fn prune(&self) {
        // SIMPLE: Unbounded `HashMap` growth is a classic leak — one key per
        // distinct user forever. This drops any key whose buffer is either
        // empty or whose oldest entry is more than 2 windows old.
        //
        // PROD: `2 * window` is a heuristic. In a sharded or Redis-backed
        // limiter you'd use TTLs instead of a sweep. The 2x factor is a
        // buffer to avoid racing with concurrent `check` calls (which may
        // be about to push a new timestamp).
        let now = Instant::now();
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, buf| match buf.front() {
            Some(t) => now.duration_since(*t) <= self.window * 2,
            None => false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn overflow_evicts_oldest() {
        // SIMPLE: Push four into a capacity-3 buffer; the first is returned.
        let mut rb = RingBuffer::with_capacity(3);
        assert_eq!(rb.push_back(1), None);
        assert_eq!(rb.push_back(2), None);
        assert_eq!(rb.push_back(3), None);
        assert_eq!(rb.push_back(4), Some(1)); // 1 evicted
        assert_eq!(rb.iter().copied().collect::<Vec<_>>(), vec![2, 3, 4]);
    }

    #[test]
    fn wrap_and_pop() {
        // SIMPLE: Exercise wraparound: fill, pop one, push one — the indices
        // should wrap and the logical order should be preserved.
        let mut rb = RingBuffer::with_capacity(2);
        rb.push_back("a");
        rb.push_back("b");
        assert_eq!(rb.pop_front(), Some("a"));
        rb.push_back("c");
        assert_eq!(rb.iter().copied().collect::<Vec<_>>(), vec!["b", "c"]);
    }

    #[test]
    fn drops_exactly_once_per_element() {
        // SIMPLE: **The most important test in this file.** Push 3 values
        // into a cap-2 buffer → 1 evicted + 2 still live = 3 drops total.
        // If the count is anything other than 3, we have a double-drop or
        // a leak. This is the test that catches the classic `Drop` bug.
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        struct D;
        impl Drop for D {
            fn drop(&mut self) {
                COUNT.fetch_add(1, Ordering::SeqCst);
            }
        }
        {
            let mut rb = RingBuffer::with_capacity(2);
            rb.push_back(D);
            rb.push_back(D);
            rb.push_back(D); // eviction drops the first D
        } // rb drop drops the remaining two
        assert_eq!(COUNT.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn limiter_rejects_after_limit() {
        let lim = SlidingWindowLimiter::new(2, Duration::from_secs(1));
        assert!(lim.check("alice").is_ok());
        assert!(lim.check("alice").is_ok());
        assert!(lim.check("alice").is_err()); // 3rd call in window rejected
        assert!(lim.check("bob").is_ok()); // distinct key unaffected
    }

    // PROD: real tests would also cover:
    //   - time-based expiry (uses `tokio::time::pause` / a mocked `Clock` trait)
    //   - concurrent `check` from many threads
    //   - `prune` behaviour over time
    //   - `cargo +nightly miri test` to catch UB in the unsafe code

    #[test]
    fn length_accessors_track_the_window() {
        let mut rb = RingBuffer::with_capacity(3);
        assert_eq!(rb.capacity(), 3);
        assert!(rb.is_empty());
        assert!(!rb.is_full());

        rb.push_back(1);
        rb.push_back(2);
        assert_eq!(rb.len(), 2);
        assert!(!rb.is_full());

        rb.push_back(3);
        assert_eq!(rb.len(), 3);
        assert!(rb.is_full());

        assert_eq!(rb.pop_front(), Some(1));
        assert!(!rb.is_full());
        assert!(!rb.is_empty());
    }
}
