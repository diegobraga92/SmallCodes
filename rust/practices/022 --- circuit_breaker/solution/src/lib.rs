//! A circuit breaker with explicit timestamps: closed -> open after repeated
//! failures, open -> half-open after a reset window, half-open -> closed on
//! success or open again on failure.

/// Circuit breaker states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerState {
    Closed,
    Open,
    HalfOpen,
}

/// Trips after `threshold` failures and probes again after `reset_ms`.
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

    /// Whether a call is permitted at `now`. Moves `Open -> HalfOpen` once the
    /// reset window has elapsed.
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
    fn trips_opens_and_recovers() {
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

    #[test]
    fn half_open_failure_reopens_for_another_window() {
        let mut breaker = CircuitBreaker::new(1, 100);
        breaker.on_failure(0);
        assert!(!breaker.allow(50));
        assert!(breaker.allow(100));
        assert_eq!(breaker.state(), BreakerState::HalfOpen);
        breaker.on_failure(100);
        assert_eq!(breaker.state(), BreakerState::Open);
        assert!(!breaker.allow(150));
        assert!(breaker.allow(200));
    }

    #[test]
    fn success_resets_failure_streak() {
        let mut breaker = CircuitBreaker::new(3, 500);
        breaker.on_failure(0);
        breaker.on_failure(0);
        breaker.on_success();
        breaker.on_failure(0);
        breaker.on_failure(0);
        assert_eq!(breaker.state(), BreakerState::Closed);
        breaker.on_failure(0);
        assert_eq!(breaker.state(), BreakerState::Open);
    }
}