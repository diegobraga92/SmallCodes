//! Demo: a flaky dependency, the breaker opening, and one probe bringing it back.

use circuit_breaker::{CallError, CircuitBreaker, State};

fn main() {
    let mut breaker = CircuitBreaker::new(2, 500);
    // The dependency is down until t = 800 ms, then it recovers.
    let healthy_after = 800u64;

    for now in [0u64, 100, 200, 300, 600, 900, 1_000] {
        let result: Result<u32, CallError<&str>> = breaker.call(now, || {
            if now < healthy_after {
                Err("503 service unavailable")
            } else {
                Ok(200)
            }
        });
        println!(
            "t={now:>4} ms state={:?} result={result:?}",
            breaker.state(now)
        );
    }

    println!("\nstats: {:?}", breaker.stats());
    println!(
        "healthy calls still pass: {:?}",
        breaker.call(1_100, || Ok::<_, &str>(200))
    );
    assert_eq!(breaker.state(1_100), State::Closed);
}
