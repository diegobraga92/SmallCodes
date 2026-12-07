//! Three patterns that keep a service alive when its dependencies are flaky:
//! exponential-backoff retry, a token-bucket rate limiter, and a circuit breaker.
//! All take an explicit `now`, so they are fully deterministic and testable.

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
pub struct RetryOutcome<T, E> {
    pub result: Result<T, E>,
    pub attempts: u32,
    pub delays: Vec<u64>,
}

/// Retry `op` until it succeeds or the policy is exhausted. `op` receives the
/// 1-based attempt number; no sleeping happens here (delays are reported).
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

/// A classic token bucket keyed off millisecond timestamps.
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_ms: u64,
}

impl TokenBucket {
    pub fn new(capacity: f64, refill_per_sec: f64, now_ms: u64) -> Self {
        TokenBucket {
            capacity,
            tokens: capacity,
            refill_per_sec,
            last_ms: now_ms,
        }
    }

    fn refill(&mut self, now_ms: u64) {
        let elapsed_s = now_ms.saturating_sub(self.last_ms) as f64 / 1000.0;
        self.tokens = (self.tokens + elapsed_s * self.refill_per_sec).min(self.capacity);
        self.last_ms = now_ms;
    }

    /// Try to take `n` tokens at `now_ms`, refilling first.
    pub fn try_acquire(&mut self, now_ms: u64, n: f64) -> bool {
        self.refill(now_ms);
        if self.tokens >= n {
            self.tokens -= n;
            true
        } else {
            false
        }
    }

    pub fn available(&mut self, now_ms: u64) -> f64 {
        self.refill(now_ms);
        self.tokens
    }
}

/// Circuit breaker states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

/// A circuit breaker that trips after `threshold` failures and probes again after
/// `reset_ms`.
pub struct CircuitBreaker {
    threshold: u32,
    reset_ms: u64,
    failures: u32,
    state: BreakerState,
    opened_at: u64,
}

impl CircuitBreaker {
    pub fn new(threshold: u32, reset_ms: u64) -> Self {
        CircuitBreaker {
            threshold,
            reset_ms,
            failures: 0,
            state: BreakerState::Closed,
            opened_at: 0,
        }
    }

    pub fn state(&self) -> BreakerState {
        self.state
    }

    /// Whether a call is permitted at `now`. Transitions `Open -> HalfOpen` when
    /// the reset window has elapsed.
    pub fn allow(&mut self, now: u64) -> bool {
        match self.state {
            BreakerState::Closed => true,
            BreakerState::Open if now.saturating_sub(self.opened_at) >= self.reset_ms => {
                self.state = BreakerState::HalfOpen;
                true
            }
            BreakerState::Open => false,
            BreakerState::HalfOpen => true,
        }
    }

    pub fn on_success(&mut self) {
        self.failures = 0;
        self.state = BreakerState::Closed;
    }

    pub fn on_failure(&mut self, now: u64) {
        self.failures += 1;
        if self.state == BreakerState::HalfOpen || self.failures >= self.threshold {
            self.state = BreakerState::Open;
            self.opened_at = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_succeeds_after_transient_failures() {
        let policy = RetryPolicy {
            max_attempts: 5,
            base_ms: 100,
            cap_ms: 1000,
        };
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
        let policy = RetryPolicy {
            max_attempts: 4,
            base_ms: 100,
            cap_ms: 250,
        };
        let outcome = run_retry(&policy, |_| Err::<(), _>("down"));
        assert_eq!(outcome.result, Err("down"));
        assert_eq!(outcome.attempts, 4);
        assert_eq!(outcome.delays, [100, 200, 250]);
    }

    #[test]
    fn token_bucket_limits_then_refills() {
        let mut bucket = TokenBucket::new(2.0, 1.0, 0);
        assert!(bucket.try_acquire(0, 1.0));
        assert!(bucket.try_acquire(0, 1.0));
        assert!(!bucket.try_acquire(0, 1.0));
        assert!(bucket.try_acquire(1000, 1.0));
        assert!(!bucket.try_acquire(1000, 5.0));
    }

    #[test]
    fn circuit_breaker_trips_opens_and_recovers() {
        let mut breaker = CircuitBreaker::new(2, 1000);
        assert!(breaker.allow(0));
        breaker.on_failure(0);
        assert_eq!(breaker.state(), BreakerState::Closed);
        breaker.on_failure(0);
        assert_eq!(breaker.state(), BreakerState::Open);
        assert!(!breaker.allow(500));
        assert!(breaker.allow(1000));
        assert_eq!(breaker.state(), BreakerState::HalfOpen);
        breaker.on_success();
        assert_eq!(breaker.state(), BreakerState::Closed);
        assert!(breaker.allow(1000));
    }
}
