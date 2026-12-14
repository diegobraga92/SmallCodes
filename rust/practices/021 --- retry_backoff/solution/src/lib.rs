//! Retry with exponential backoff: the policy computes delays, the runner
//! invokes the operation and records what happened. No sleeping here, so tests
//! are deterministic and callers can plug in their own clock/sleep.

/// Retry parameters: how many times, and the growth of the backoff delay.
#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub max_attempts: u32,
    pub base_ms: u64,
    pub cap_ms: u64,
}

impl RetryPolicy {
    /// Exponential backoff for the given (1-based) attempt, clamped to `cap_ms`.
    pub fn delay(&self, attempt: u32) -> u64 {
        let shift = attempt.saturating_sub(1).min(32);
        (self.base_ms << shift).min(self.cap_ms)
    }
}

/// Result of running an operation through [`run_retry`].
#[derive(Debug, PartialEq, Eq)]
pub struct RetryOutcome<T, E> {
    pub result: Result<T, E>,
    pub attempts: u32,
    pub delays: Vec<u64>,
}

/// Retry `op` until it succeeds or the policy is exhausted. `op` receives the
/// 1-based attempt number; delays are reported rather than slept.
pub fn run_retry<T, E>(
    policy: &RetryPolicy,
    mut op: impl FnMut(u32) -> Result<T, E>,
) -> RetryOutcome<T, E> {
    let mut delays = Vec::new();
    let mut attempt = 0;
    loop {
        attempt += 1;
        match op(attempt) {
            Ok(value) => {
                return RetryOutcome {
                    result: Ok(value),
                    attempts: attempt,
                    delays,
                };
            }
            Err(err) => {
                if attempt >= policy.max_attempts {
                    return RetryOutcome {
                        result: Err(err),
                        attempts: attempt,
                        delays,
                    };
                }
                delays.push(policy.delay(attempt));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_policy(max_attempts: u32, base_ms: u64, cap_ms: u64) -> RetryPolicy {
        RetryPolicy {
            max_attempts,
            base_ms,
            cap_ms,
        }
    }

    #[test]
    fn retry_succeeds_after_transient_failures() {
        let policy = make_policy(5, 100, 1000);
        let mut calls = 0;
        let outcome = run_retry(&policy, |attempt| {
            calls += 1;
            if attempt < 3 {
                Err::<&str, &str>("transient")
            } else {
                Ok("done")
            }
        });
        assert_eq!(outcome.result, Ok("done"));
        assert_eq!(outcome.attempts, 3);
        assert_eq!(calls, 3);
        assert_eq!(outcome.delays, [100, 200]);
    }

    #[test]
    fn retry_gives_up_and_backoff_is_capped() {
        let policy = make_policy(4, 100, 250);
        let outcome = run_retry(&policy, |_| Err::<(), _>("down"));
        assert_eq!(outcome.result, Err("down"));
        assert_eq!(outcome.attempts, 4);
        assert_eq!(outcome.delays, [100, 200, 250]);
    }

    #[test]
    fn zero_base_delay_is_valid_and_single_attempt_never_waits() {
        let policy = make_policy(1, 100, 100);
        let outcome = run_retry(&policy, |_| Err::<(), _>("nope"));
        assert_eq!(outcome.attempts, 1);
        assert!(outcome.delays.is_empty());

        let zero = make_policy(3, 0, 0);
        let outcome = run_retry(&zero, |_| Err::<(), _>("nope"));
        assert_eq!(outcome.delays, [0, 0]);
    }

    #[test]
    fn delay_shift_does_not_overflow_for_large_attempts() {
        let policy = make_policy(10, 1, u64::MAX);
        assert_eq!(policy.delay(1), 1);
        assert_eq!(policy.delay(3), 4);
        assert_eq!(policy.delay(100), 1u64 << 32);
    }
}