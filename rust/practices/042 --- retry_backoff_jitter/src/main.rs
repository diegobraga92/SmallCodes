//! Demo: the same failing call retried under each jitter strategy, with the sleeps printed.

use retry_backoff_jitter::{Jitter, RetryPolicy, retry};

fn main() {
    for jitter in [
        Jitter::None,
        Jitter::Full,
        Jitter::Equal,
        Jitter::Decorrelated,
    ] {
        let policy = RetryPolicy::new(4, 100, 500, jitter);
        let mut slept = Vec::new();
        let mut entropy = 0x9e37_79b9_7f4a_7c15u64;
        let outcome = retry(
            &policy,
            |attempt: u32| {
                if attempt < 4 {
                    Err(format!("503 on attempt {attempt}"))
                } else {
                    Ok("200 OK")
                }
            },
            |delay| slept.push(delay),
            || {
                // A toy splitmix64 so the demo is repeatable; a real caller uses `rand::random()`.
                entropy = entropy.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = entropy;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                z ^ (z >> 31)
            },
        );
        println!(
            "{jitter:?}: {:?} after {} attempt(s), delays {slept:?}, total {} ms",
            outcome.result, outcome.attempts, outcome.total_delay
        );
    }
}
