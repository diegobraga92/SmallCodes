//! Retry with exponential backoff and jitter, where both the sleep and the randomness are injected.
//!
//! * **Exponential backoff without jitter is a synchronised stampede.** A thousand clients that fail at the same
//!   instant and wait `100 ms`, `200 ms`, `400 ms` retry in lockstep, and the recovering server is hit by the same
//!   thousand requests at every tick. Jitter spreads them; `full_jitter_decorrelates_clients` measures that with a
//!   thousand seeds.
//! * **The cap matters more than the growth.** Doubling from 100 ms reaches 26 minutes by attempt 15. A `cap` keeps
//!   the tail bounded, and `the_cap_bounds_every_delay` pins the sequence at the point where growth stops mattering.
//! * **Four strategies, one enum.** `None` (exactly the exponential), `Full` (uniform in `[0, raw]`: best spread,
//!   worst case a zero-length sleep), `Equal` (uniform in `[raw/2, raw]`: keeps at least half the backoff), and
//!   `Decorrelated` (uniform in `[base, raw × 3]`: AWS's recommendation, which also escapes the "everyone sits at
//!   the cap" plateau). Each answers "how much of the delay do I keep", and the README names the trade.
//! * **Time and randomness are parameters.** `retry` takes `on_delay` (a sleep function) and an entropy source, so
//!   the whole state machine runs with no sleeping and no `rand`: a test asserts the exact delay sequence, and a
//!   failure reproduces byte for byte. The caller passes `thread::sleep` and a real RNG in production.
//! * **`max_attempts` counts attempts, not retries, and zero is refused.** "Try up to 3 times" is unambiguous;
//!   "retry 3 times" means four executions to some readers, and the off-by-one shows up as one extra request against
//!   an already-failing dependency.
//! * **The outcome carries the numbers.** `Outcome { result, attempts, total_delay }` lets the caller log "gave up
//!   after 3 attempts and 700 ms" instead of a bare error — the difference between an incident you can read and one
//!   you have to reproduce.

/// Milliseconds.
pub type Millis = u64;

/// How much randomness to apply to the exponential delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jitter {
    /// `base × 2^(n-1)` exactly: deterministic, and a thundering herd.
    None,
    /// Uniform in `[0, raw]`. Best spread; a retry can be immediate.
    Full,
    /// Uniform in `[raw / 2, raw]`. Keeps at least half the backoff.
    Equal,
    /// Uniform in `[base, raw × 3]`, capped. Escapes the "everyone sits at the cap" plateau.
    Decorrelated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Total executions allowed, including the first one. Must be at least 1.
    pub max_attempts: u32,
    /// Delay before the *second* attempt; doubled per attempt.
    pub base: Millis,
    /// Upper bound on any single delay.
    pub cap: Millis,
    pub jitter: Jitter,
}

impl RetryPolicy {
    /// `why` the assertion: `max_attempts == 0` would mean "never call the operation", a configuration bug that must
    /// fail at construction rather than a policy that silently returns the last error.
    pub fn new(max_attempts: u32, base: Millis, cap: Millis, jitter: Jitter) -> Self {
        assert!(max_attempts >= 1, "max_attempts must be at least 1");
        Self {
            max_attempts,
            base,
            cap,
            jitter,
        }
    }

    /// The delay before attempt `attempt` (1-based: attempt 1 has no delay).
    ///
    /// `entropy` is consumed only by the jittering strategies, so a deterministic test passes `0` and a real caller
    /// passes `rand::random()`.
    pub fn delay(&self, attempt: u32, entropy: u64) -> Millis {
        if attempt <= 1 {
            return 0;
        }
        let raw = self.raw_delay(attempt);

        let bounded = |low: Millis, high: Millis| -> Millis {
            if high <= low {
                return low;
            }
            low + entropy % (high - low + 1)
        };

        let jittered = match self.jitter {
            Jitter::None => raw,
            Jitter::Full => bounded(0, raw),
            Jitter::Equal => bounded(raw / 2, raw),
            Jitter::Decorrelated => bounded(self.base.min(raw), raw.saturating_mul(3)),
        };
        jittered.min(self.cap)
    }

    /// `base × 2^(attempt-1)`, without jitter, saturating rather than wrapping.
    pub fn raw_delay(&self, attempt: u32) -> Millis {
        if attempt <= 1 {
            return 0;
        }
        let shift = (attempt - 2).min(63);
        self.base.saturating_mul(1u64 << shift).min(self.cap)
    }
}

/// What a retried operation ended up doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<T, E> {
    pub result: Result<T, E>,
    /// Executions performed (1 if the first call succeeded).
    pub attempts: u32,
    /// Sum of the delays that were slept.
    pub total_delay: Millis,
}

/// Runs `operation` until it succeeds or `policy.max_attempts` is exhausted.
///
/// `operation` receives the 1-based attempt number so it can vary behaviour (and assertions can see it).
/// `on_delay` is called before each retry — a sleep in production, a recorder in tests.
pub fn retry<T, E, F, S, R>(
    policy: &RetryPolicy,
    mut operation: F,
    mut on_delay: S,
    mut entropy: R,
) -> Outcome<T, E>
where
    F: FnMut(u32) -> Result<T, E>,
    S: FnMut(Millis),
    R: FnMut() -> u64,
{
    let mut total_delay = 0;
    for attempt in 1..=policy.max_attempts {
        match operation(attempt) {
            Ok(value) => {
                return Outcome {
                    result: Ok(value),
                    attempts: attempt,
                    total_delay,
                };
            }
            Err(error) => {
                if attempt == policy.max_attempts {
                    return Outcome {
                        result: Err(error),
                        attempts: attempt,
                        total_delay,
                    };
                }
                let delay = policy.delay(attempt + 1, entropy());
                total_delay += delay;
                on_delay(delay);
            }
        }
    }
    unreachable!("the loop returns on its last attempt")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn policy(jitter: Jitter) -> RetryPolicy {
        RetryPolicy::new(5, 100, 10_000, jitter)
    }

    fn delays(policy: &RetryPolicy, attempts: u32) -> Vec<Millis> {
        (1..=attempts)
            .map(|attempt| policy.delay(attempt, 0))
            .collect()
    }

    #[test]
    fn backoff_doubles_from_the_base() {
        let policy = policy(Jitter::None);
        assert_eq!(
            delays(&policy, 5),
            [0, 100, 200, 400, 800],
            "attempt 1 never waits"
        );
    }

    #[test]
    fn the_cap_bounds_every_delay() {
        let policy = RetryPolicy::new(10, 100, 250, Jitter::None);
        assert_eq!(
            delays(&policy, 6),
            [0, 100, 200, 250, 250, 250],
            "growth stops mattering at the cap"
        );
    }

    #[test]
    fn full_jitter_stays_within_the_raw_delay() {
        let policy = policy(Jitter::Full);
        for attempt in 2..=5 {
            let raw = policy.raw_delay(attempt);
            let sampled: Vec<Millis> = (0..1_000).map(|seed| policy.delay(attempt, seed)).collect();
            assert!(
                sampled.iter().all(|delay| *delay <= raw),
                "attempt {attempt}"
            );
            assert_eq!(sampled.iter().min(), Some(&0), "the floor is zero");
            assert_eq!(
                sampled.iter().max(),
                Some(&raw),
                "and the ceiling is the full exponential"
            );
        }
    }

    #[test]
    fn equal_jitter_keeps_at_least_half() {
        let policy = policy(Jitter::Equal);
        for attempt in 2..=5 {
            let raw = policy.raw_delay(attempt);
            let sampled: Vec<Millis> = (0..1_000).map(|seed| policy.delay(attempt, seed)).collect();
            assert!(
                sampled
                    .iter()
                    .all(|delay| *delay >= raw / 2 && *delay <= raw),
                "attempt {attempt} left the half-to-full band"
            );
            assert_eq!(sampled.iter().min(), Some(&(raw / 2)));
            assert_eq!(sampled.iter().max(), Some(&raw));
        }
    }

    #[test]
    fn decorrelated_jitter_can_exceed_the_raw_delay() {
        let policy = policy(Jitter::Decorrelated);
        let raw = policy.raw_delay(2);
        let sampled: Vec<Millis> = (0..2_000).map(|seed| policy.delay(2, seed)).collect();
        assert_eq!(
            sampled.iter().min(),
            Some(&100),
            "the floor is the base, not zero"
        );
        assert_eq!(
            sampled.iter().max(),
            Some(&(raw * 3)),
            "and the ceiling sits above the raw exponential"
        );
        assert!(
            sampled.iter().any(|delay| *delay > raw),
            "which is the whole point of the strategy"
        );
    }

    #[test]
    fn full_jitter_decorrelates_clients() {
        // A thousand clients that failed in the same millisecond: without jitter they all wake at 800 ms.
        let policy = policy(Jitter::Full);
        let locked: BTreeSet<Millis> = (0..1_000).map(|_| policy.delay(5, 0)).collect();
        assert_eq!(
            locked.len(),
            1,
            "no jitter means one wake-up time for everybody"
        );

        let spread: BTreeSet<Millis> = (0..1_000).map(|seed| policy.delay(5, seed)).collect();
        assert!(
            spread.len() > 700,
            "full jitter should spread 1000 clients over many instants, got {}",
            spread.len()
        );
    }

    #[test]
    fn retry_stops_at_max_attempts_and_keeps_the_last_error() {
        let policy = RetryPolicy::new(3, 100, 1_000, Jitter::None);
        let mut slept = Vec::new();
        let outcome = retry(
            &policy,
            |attempt: u32| Err::<(), _>(format!("failure {attempt}")),
            |delay| slept.push(delay),
            || 0,
        );
        assert_eq!(outcome.result, Err(String::from("failure 3")));
        assert_eq!(outcome.attempts, 3);
        assert_eq!(slept, [100, 200], "two sleeps between three attempts");
        assert_eq!(outcome.total_delay, 300);
    }

    #[test]
    fn a_later_success_stops_the_loop() {
        let policy = RetryPolicy::new(5, 100, 1_000, Jitter::None);
        let mut sleeps = 0;
        let outcome = retry(
            &policy,
            |attempt: u32| {
                if attempt < 3 {
                    Err("transient")
                } else {
                    Ok(attempt * 10)
                }
            },
            |_| sleeps += 1,
            || 0,
        );
        assert_eq!(outcome.result, Ok(30));
        assert_eq!(outcome.attempts, 3);
        assert_eq!(sleeps, 2);
        assert_eq!(outcome.total_delay, 300);
    }

    #[test]
    fn the_first_attempt_never_sleeps() {
        let policy = policy(Jitter::None);
        let outcome = retry(
            &policy,
            |_| Ok::<u8, ()>(1),
            |_| unreachable!("no delay"),
            || 0,
        );
        assert_eq!(
            outcome,
            Outcome {
                result: Ok(1),
                attempts: 1,
                total_delay: 0
            }
        );
    }

    #[test]
    #[should_panic(expected = "max_attempts must be at least 1")]
    fn zero_attempts_is_refused_at_construction() {
        RetryPolicy::new(0, 100, 1_000, Jitter::None);
    }
}
