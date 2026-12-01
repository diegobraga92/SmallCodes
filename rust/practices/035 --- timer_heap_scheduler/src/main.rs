//! Demo: a scheduler driven by a fake clock, with cancels and a "next wakeup" query.

use timer_heap_scheduler::Scheduler;

fn main() {
    let mut scheduler: Scheduler<&str> = Scheduler::new(0);

    scheduler.schedule_in(30, "retry the upload");
    let heartbeat = scheduler.schedule_in(10, "heartbeat");
    scheduler.schedule_in(10, "flush metrics");
    scheduler.schedule_in(50, "expire session");

    println!("queued {} timers", scheduler.pending());
    println!("next wakeup at {:?} ms", scheduler.next_deadline());

    println!("cancel the heartbeat: {}", scheduler.cancel(heartbeat));
    println!("next wakeup at {:?} ms", scheduler.next_deadline());

    // A real loop would sleep until `next_deadline`; here the clock is pushed by hand.
    for step in [10u64, 25, 60] {
        let fired = scheduler.advance_to(step);
        println!("t={step:>3} ms -> {fired:?}");
    }

    println!(
        "\npending {} / stats {:?}",
        scheduler.pending(),
        scheduler.stats()
    );
}
