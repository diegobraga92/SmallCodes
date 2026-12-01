//! A miniature async executor: a ready-queue, a `Waker` that re-queues its task, and `block_on`.
//!
//! * **What an executor actually is.** A `Future` is a state machine with one method: `poll(self: Pin<&mut Self>, cx)`
//!   returns `Ready` or `Pending`, and on `Pending` it promises to call `cx.waker().wake()` when there is progress to
//!   make. Everything else — tasks, queues, threads — is the executor's job. Here that is 60 lines: a `VecDeque` of
//!   ready tasks, `poll` until `Ready`, and a waker that pushes the task back.
//! * **No `unsafe`, because `std::task::Wake` already encapsulates it.** The textbook version hand-writes a
//!   `RawWakerVTable` whose `clone`/`wake`/`drop` must keep the `Arc` refcount exactly right; one missing
//!   `Arc::increment_strong_count` is a use-after-free that no test reliably catches. Implementing `Wake` for a
//!   `TaskWaker { task: Arc<Task> }` gives the same behaviour with the refcounts decided by the compiler. The classic
//!   bug is still worth a test — that waking a *clone* of the waker schedules the task — so `a_waker_clone_still_wakes`
//!   pins it.
//! * **A task is polled at most once per queued entry, and never after completion.** `poll` takes the future out of
//!   its `Option` slot and, on `Ready`, leaves `None` there; a spurious re-queue (a future that wakes itself before
//!   returning `Ready`) then finds nothing to poll instead of polling a finished future, which is `panic!` territory
//!   in most futures. `a_self_wake_does_not_double_poll` asserts exactly that.
//! * **`block_on` is the primitive and costs one `park`.** A `ThreadWaker` that unparks the current thread, plus
//!   `Pin` and a loop: no executor, no queue, no allocation per poll. Every executor is eventually
//!   `block_on(join_all(..))`, so this shows the smallest honest version, including the
//!   `unpark`-before-`park` race that `thread::park` already handles for you.
//! * **The queue is `Arc<Mutex<VecDeque<..>>>`, so a waker may fire on another thread.** That is the whole reason a
//!   `Waker` must be `Send + Sync`: an I/O reactor thread wakes a task it does not own. `wake_from_another_thread`
//!   spawns a thread, wakes, and the executor picks the task up on the next drain.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// The ready queue, shared between the executor and every waker it hands out.
#[derive(Default)]
struct ReadyQueue {
    tasks: Mutex<VecDeque<Arc<Task>>>,
    /// Total pushes, so a test can tell "queued twice, polled once" apart from "queued once".
    scheduled: Mutex<usize>,
}

impl ReadyQueue {
    fn push(&self, task: Arc<Task>) {
        self.tasks
            .lock()
            .expect("ready queue poisoned")
            .push_back(task);
        *self.scheduled.lock().expect("ready queue poisoned") += 1;
    }

    fn drain(&self) -> Vec<Arc<Task>> {
        let mut tasks = self.tasks.lock().expect("ready queue poisoned");
        tasks.drain(..).collect()
    }

    fn len(&self) -> usize {
        self.tasks.lock().expect("ready queue poisoned").len()
    }
}

/// A spawned future plus the slot it lives in.
struct Task {
    /// `None` once the future finished, so a stale wake cannot poll it again.
    future: Mutex<Option<BoxFuture>>,
    queue: Arc<ReadyQueue>,
}

impl Task {
    /// Re-queues this task. Takes `&Arc<Self>` so a waker can call it without a second allocation.
    fn schedule(self: &Arc<Self>) {
        self.queue.push(Arc::clone(self));
    }

    /// One poll. Returns `true` if the future completed during this call.
    fn poll(self: &Arc<Self>) -> bool {
        let waker = Waker::from(Arc::new(TaskWaker {
            task: Arc::clone(self),
        }));
        let mut cx = Context::from_waker(&waker);
        let mut slot = self.future.lock().expect("task slot poisoned");
        let Some(future) = slot.as_mut() else {
            return false; // already completed: a spurious wake is a no-op, not a double poll
        };
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(()) => {
                // Dropping the completed future here releases whatever it owned, deterministically.
                *slot = None;
                true
            }
            Poll::Pending => false,
        }
    }
}

struct TaskWaker {
    task: Arc<Task>,
}

impl Wake for TaskWaker {
    fn wake(self: Arc<Self>) {
        self.task.schedule();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.task.schedule();
    }
}

/// Runs futures on the current thread until nothing is ready.
#[derive(Default)]
pub struct Executor {
    queue: Arc<ReadyQueue>,
}

impl Executor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a future. It runs on the next `run_until_idle` (or immediately, if that is already running).
    pub fn spawn<F>(&self, future: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let task = Arc::new(Task {
            future: Mutex::new(Some(Box::pin(future))),
            queue: Arc::clone(&self.queue),
        });
        task.schedule();
    }

    /// Tasks waiting to be polled right now.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Polls every ready task until the queue is empty; returns how many polls were performed.
    ///
    /// A task that is `Pending` and *not* woken is simply not re-queued, so this terminates whenever the futures make
    /// progress on their own — which is the honest limitation of a queue with no external event source: a future
    /// waiting on a real reactor would sit in `Pending` forever, and a production executor blocks on a `Condvar` (as
    /// item `052`'s supervisor does) instead of spinning here.
    pub fn run_until_idle(&self) -> usize {
        let mut polls = 0;
        loop {
            let batch = self.queue.drain();
            if batch.is_empty() {
                return polls;
            }
            for task in batch {
                task.poll();
                polls += 1;
            }
        }
    }

    /// Total schedules observed — a `Pending` future that forgets to wake shows up here as a stall, not a hang.
    pub fn scheduled(&self) -> usize {
        *self.queue.scheduled.lock().expect("ready queue poisoned")
    }
}

/// Blocks the current thread on a single future — the primitive every executor is built on.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let waker = Waker::from(Arc::new(ThreadWaker(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            // `park` after the poll: an `unpark` that arrives in between is remembered, so the wake cannot be lost.
            Poll::Pending => thread::park(),
        }
    }
}

struct ThreadWaker(Thread);

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

/// A future that is `Pending` exactly once, waking itself, then `Ready` — the smallest honest `Pending`.
pub struct YieldOnce {
    yielded: bool,
}

impl YieldOnce {
    pub fn new() -> Self {
        Self { yielded: false }
    }
}

impl Default for YieldOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            Poll::Ready(())
        } else {
            self.yielded = true;
            // "I have no progress to report yet, but poll me again immediately."
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// A future that parks until `flag` is set, publishing its waker so the "reactor" (the test) can wake it.
    /// `std::future::poll_fn` is the idiomatic way to build one without declaring a struct.
    fn park_until(
        slot: Arc<Mutex<Option<Waker>>>,
        flag: Arc<AtomicBool>,
    ) -> impl Future<Output = ()> + Send + 'static {
        std::future::poll_fn(move |cx: &mut Context<'_>| {
            if flag.load(Ordering::SeqCst) {
                Poll::Ready(())
            } else {
                *slot.lock().expect("waker slot poisoned") = Some(cx.waker().clone());
                Poll::Pending
            }
        })
    }

    #[test]
    fn block_on_returns_the_futures_output() {
        assert_eq!(block_on(async { 7 * 6 }), 42);
        assert_eq!(
            block_on(YieldOnce::new()),
            (),
            "a Pending that wakes itself still finishes"
        );
    }

    #[test]
    fn block_on_waits_for_another_thread_without_sleeping() {
        let flag = Arc::new(AtomicBool::new(false));
        let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        let (waker_slot, done) = (Arc::clone(&slot), Arc::clone(&flag));

        // The "reactor": once the future has published its waker, set the flag and wake the blocked thread.
        let reactor = thread::spawn(move || {
            loop {
                if let Some(waker) = waker_slot.lock().unwrap().take() {
                    done.store(true, Ordering::SeqCst);
                    waker.wake();
                    return;
                }
                thread::yield_now();
            }
        });

        block_on(park_until(Arc::clone(&slot), Arc::clone(&flag)));
        reactor.join().expect("reactor");
        assert!(flag.load(Ordering::SeqCst));
    }

    #[test]
    fn the_executor_runs_every_spawned_task_to_completion() {
        let exec = Executor::new();
        let done = Arc::new(AtomicUsize::new(0));
        for _ in 0..5 {
            let done = Arc::clone(&done);
            exec.spawn(async move {
                done.fetch_add(1, Ordering::SeqCst);
            });
        }
        assert_eq!(exec.pending(), 5, "spawn queues the task");
        exec.run_until_idle();
        assert_eq!(done.load(Ordering::SeqCst), 5);
        assert_eq!(exec.pending(), 0, "a completed task is not re-queued");
    }

    #[test]
    fn a_yield_costs_exactly_one_extra_poll() {
        let exec = Executor::new();
        exec.spawn(async {});
        exec.spawn(YieldOnce::new());
        let polls = exec.run_until_idle();
        // The plain future: 1 poll. `YieldOnce`: Pending (self-wake) then Ready, so 2.
        assert_eq!(polls, 3);
        assert_eq!(exec.scheduled(), 3, "2 spawns + 1 self-wake");
    }

    #[test]
    fn a_self_wake_does_not_double_poll() {
        // Waking twice before returning `Pending` queues the task twice; the duplicate finds an empty slot instead of
        // polling a finished future (which most real futures treat as a contract violation).
        struct WakeTwice {
            polls: Arc<AtomicUsize>,
        }
        impl Future for WakeTwice {
            type Output = ();
            fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
                if self.polls.fetch_add(1, Ordering::SeqCst) == 0 {
                    cx.waker().wake_by_ref();
                    cx.waker().wake_by_ref();
                    Poll::Pending
                } else {
                    Poll::Ready(())
                }
            }
        }
        let exec = Executor::new();
        let polls = Arc::new(AtomicUsize::new(0));
        let (p, e) = (Arc::clone(&polls), exec);
        e.spawn(WakeTwice { polls: p });
        e.run_until_idle();
        assert_eq!(
            polls.load(Ordering::SeqCst),
            2,
            "one Pending, one Ready — never three"
        );
        assert_eq!(e.pending(), 0);
    }

    #[test]
    fn a_waker_clone_still_wakes() {
        // The `RawWaker` refcount bug in miniature: dropping the original waker must not invalidate the clone.
        let exec = Executor::new();
        let flag = Arc::new(AtomicBool::new(false));
        let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        exec.spawn(park_until(Arc::clone(&slot), Arc::clone(&flag)));
        assert_eq!(exec.run_until_idle(), 1, "the first poll parks the task");
        assert_eq!(exec.pending(), 0);

        let waker = slot
            .lock()
            .unwrap()
            .take()
            .expect("the task published a waker");
        let clone = waker.clone();
        drop(waker); // the original's refcount goes to zero here; the clone's must keep the task alive
        flag.store(true, Ordering::SeqCst);
        clone.wake();
        assert_eq!(exec.pending(), 1, "the clone scheduled the same task");
        exec.run_until_idle();
        assert_eq!(exec.pending(), 0, "and the task completed");
    }

    #[test]
    fn a_wake_from_another_thread_is_picked_up() {
        // Why `Waker` is `Send + Sync`: the wake comes from a reactor thread the executor does not own.
        let exec = Executor::new();
        let flag = Arc::new(AtomicBool::new(false));
        let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        exec.spawn(park_until(Arc::clone(&slot), Arc::clone(&flag)));
        assert_eq!(exec.run_until_idle(), 1);
        assert_eq!(exec.pending(), 0, "the task is asleep");

        let waker = slot
            .lock()
            .unwrap()
            .take()
            .expect("the task published a waker");
        let reactor = {
            let flag = Arc::clone(&flag);
            thread::spawn(move || {
                flag.store(true, Ordering::SeqCst);
                waker.wake(); // crosses the thread boundary
            })
        };
        reactor.join().expect("reactor");
        assert_eq!(
            exec.pending(),
            1,
            "the queue saw a wake from another thread"
        );
        exec.run_until_idle();
        assert!(flag.load(Ordering::SeqCst));
    }

    #[test]
    fn a_completed_future_is_dropped_exactly_once() {
        struct Dropper(Arc<AtomicUsize>);
        impl Drop for Dropper {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
        let drops = Arc::new(AtomicUsize::new(0));
        let exec = Executor::new();
        let d = Arc::clone(&drops);
        exec.spawn(async move {
            let _guard = Dropper(d);
        });
        exec.run_until_idle();
        assert_eq!(
            drops.load(Ordering::SeqCst),
            1,
            "the future and its captures are released"
        );
        exec.run_until_idle();
        assert_eq!(drops.load(Ordering::SeqCst), 1, "and never a second time");
    }
}
