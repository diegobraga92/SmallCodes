//! Demo: `block_on`, a spawn-and-drain, a self-waking yield, and a wake that arrives from another thread.

use mini_async_executor::{Executor, YieldOnce, block_on};
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;

fn main() {
    // --- block_on: the primitive ---------------------------------------------------
    let answer = block_on(async {
        println!("  inside block_on");
        6 * 7
    });
    println!("block_on -> {answer}\n");

    // --- an executor and its ready queue -------------------------------------------
    let exec = Executor::new();
    for id in 0..3 {
        exec.spawn(async move { println!("  task {id} ran") });
    }
    exec.spawn(YieldOnce::new());
    println!("queued: {}", exec.pending());
    let polls = exec.run_until_idle();
    println!(
        "polls: {polls}  scheduled: {}  pending now: {}\n",
        exec.scheduled(),
        exec.pending()
    );

    // --- the interesting case: a wake that arrives after the queue went empty -------
    let exec = Executor::new();
    let flag = Arc::new(AtomicBool::new(false));
    let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
    let waker_slot = Arc::clone(&slot);
    let done = Arc::clone(&flag);

    // A hand-built future: park until the flag is set, publishing its waker for whoever sets it.
    struct Park {
        slot: Arc<Mutex<Option<Waker>>>,
        flag: Arc<AtomicBool>,
    }
    impl Future for Park {
        type Output = ();
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.flag.load(Ordering::SeqCst) {
                Poll::Ready(())
            } else {
                *self.slot.lock().unwrap() = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    exec.spawn(Park {
        slot: Arc::clone(&slot),
        flag: Arc::clone(&flag),
    });
    println!(
        "first drain: {} poll(s), pending {}",
        exec.run_until_idle(),
        exec.pending()
    );

    // Stand in for the reactor thread that owns the socket / timer.
    let reactor = thread::spawn(move || {
        let waker = loop {
            if let Some(waker) = waker_slot.lock().unwrap().take() {
                break waker;
            }
            thread::yield_now();
        };
        println!("  reactor: the resource is ready, waking the task");
        done.store(true, Ordering::SeqCst);
        waker.wake();
    });
    reactor.join().expect("reactor");
    println!("after the wake: pending {}", exec.pending());
    println!("second drain: {} poll(s)", exec.run_until_idle());

    // The honest limitation, stated in the output rather than hidden: a future that is `Pending` and never woken
    // simply never runs again, and `run_until_idle` returns instead of blocking for it.
    let exec = Executor::new();
    exec.spawn(std::future::pending::<()>());
    println!(
        "\na never-woken future: {} poll(s), then the loop gives up",
        exec.run_until_idle()
    );
}
