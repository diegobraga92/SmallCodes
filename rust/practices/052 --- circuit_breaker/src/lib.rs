//! A closed / open / half-open circuit breaker with a caller-supplied clock.
//!
//! * **What it buys: fail fast.** A retry policy (042) keeps trying; a breaker stops trying once the dependency is
//!   clearly down, so callers get an error in microseconds instead of a timeout in seconds, and the dying service
//!   gets a chance to recover instead of being held down by its own traffic.
//! * **Consecutive failures, not a failure rate.** A rate needs a window, a window needs samples, and samples need a
//!   decision about what "10% over 30 s" means at 3 requests per minute. Consecutive failures need one counter and
//!   are the right threshold for request-scoped dependencies. The trade is stated rather than discovered later: a
//!   dependency failing 50% of the time in a steady pattern never opens this breaker.
//! * **Half-open admits one probe, not a flood.** The transition out of `Open` is the dangerous moment: letting all
//!   traffic through "to see if it is back" is the thundering herd again. One probe answers the question, and its
//!   result decides: success closes, failure re-opens *and restarts the timer*.
//! * **`state(&self, now)` is pure.** The state is computed from `opened_at` and `now`, so inspecting the breaker
//!   cannot change it — a monitoring endpoint rendering breaker state must not close a circuit by looking at it.
//!   The transition happens in `call`, where the decision has consequences.
//! * **Rejection is a distinct error.** `CallError::Rejected` cannot be confused with the dependency's own error: a
//!   caller must not retry a rejection (042 would hammer the breaker), and a dashboard must count them separately.
//! * **Time is an argument.** Every method takes `now`, so `open_for` is testable without sleeping, exactly like
//!   items 022, 035, 036 and the `on_delay` of 042.

/// Milliseconds on the caller's clock.
pub type Millis = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Calls go through; consecutive failures are counted.
    Closed,
    /// Calls are rejected without touching the dependency.
    Open,
    /// Exactly one probe call is allowed; its result decides the next state.
    HalfOpen,
}

/// Why a call did not produce a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallError<E> {
    /// The breaker is open: the operation was **not** executed.
    Rejected,
    /// The operation ran and failed.
    Inner(E),
}

impl<E> CallError<E> {
    pub fn is_rejected(&self) -> bool {
        matches!(self, CallError::Rejected)
    }

    pub fn into_inner(self) -> Option<E> {
        match self {
            CallError::Rejected => None,
            CallError::Inner(error) => Some(error),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    /// Calls that reached the dependency.
    pub attempts: u64,
    pub failures: u64,
    /// Calls refused without running the operation.
    pub rejected: u64,
    /// Closed → Open transitions.
    pub openings: u64,
    /// Successful probes that closed the breaker again.
    pub recoveries: u64,
}

pub struct CircuitBreaker {
    failure_threshold: u32,
    open_for: Millis,
    consecutive_failures: u32,
    state: State,
    opened_at: Millis,
    stats: Stats,
}

impl CircuitBreaker {
    /// `failure_threshold` consecutive failures open the breaker; it stays open for `open_for` milliseconds.
    ///
    /// # Panics
    ///
    /// If `failure_threshold == 0`: a breaker that opens on zero failures never lets a call through at all.
    pub fn new(failure_threshold: u32, open_for: Millis) -> Self {
        assert!(
            failure_threshold >= 1,
            "failure_threshold must be at least 1"
        );
        Self {
            failure_threshold,
            open_for,
            consecutive_failures: 0,
            state: State::Closed,
            opened_at: 0,
            stats: Stats::default(),
        }
    }

    /// The state at `now`, without mutating anything: an open breaker whose window has elapsed *reports*
    /// `HalfOpen`, and only `call` actually moves it there.
    pub fn state(&self, now: Millis) -> State {
        match self.state {
            State::Open if now.saturating_sub(self.opened_at) >= self.open_for => State::HalfOpen,
            state => state,
        }
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Runs `operation` if the breaker allows it at `now`.
    pub fn call<T, E>(
        &mut self,
        now: Millis,
        operation: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, CallError<E>> {
        // The *effective* state, not the stored one: an open breaker whose window elapsed must be treated as
        // half-open here, or the probe would never be allowed through and the breaker would never close again.
        let effective = self.state(now);
        if effective == State::Open {
            self.stats.rejected += 1;
            return Err(CallError::Rejected);
        }
        self.state = effective;

        self.stats.attempts += 1;
        match operation() {
            Ok(value) => {
                if effective == State::HalfOpen {
                    self.state = State::Closed;
                    self.stats.recoveries += 1;
                }
                self.consecutive_failures = 0;
                Ok(value)
            }
            Err(error) => {
                self.stats.failures += 1;
                if effective == State::HalfOpen {
                    // A failed probe re-opens immediately and restarts the window: the dependency is still sick.
                    self.open(now);
                } else {
                    self.consecutive_failures += 1;
                    if self.consecutive_failures >= self.failure_threshold {
                        self.open(now);
                    }
                }
                Err(CallError::Inner(error))
            }
        }
    }

    fn open(&mut self, now: Millis) {
        self.state = State::Open;
        self.opened_at = now;
        self.consecutive_failures = 0;
        self.stats.openings += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn failing(calls: &Cell<u32>) -> impl FnOnce() -> Result<(), &'static str> + '_ {
        move || {
            calls.set(calls.get() + 1);
            Err("dependency down")
        }
    }

    fn succeeding(calls: &Cell<u32>) -> impl FnOnce() -> Result<u32, &'static str> + '_ {
        move || {
            calls.set(calls.get() + 1);
            Ok(200)
        }
    }

    fn open_breaker() -> CircuitBreaker {
        let mut breaker = CircuitBreaker::new(3, 1_000);
        let calls = Cell::new(0);
        for _ in 0..3 {
            assert!(breaker.call(0, failing(&calls)).is_err());
        }
        assert_eq!(breaker.state(0), State::Open);
        breaker
    }

    #[test]
    fn a_healthy_dependency_keeps_the_breaker_closed() {
        let mut breaker = CircuitBreaker::new(3, 1_000);
        let calls = Cell::new(0);
        assert_eq!(breaker.call(0, succeeding(&calls)), Ok(200));
        assert_eq!(breaker.state(0), State::Closed);
        assert_eq!(breaker.stats().attempts, 1);
        assert_eq!(breaker.stats().failures, 0);
    }

    #[test]
    fn the_breaker_opens_at_the_threshold_and_not_before() {
        let mut breaker = CircuitBreaker::new(3, 1_000);
        let calls = Cell::new(0);
        assert!(breaker.call(0, failing(&calls)).is_err());
        assert!(breaker.call(1, failing(&calls)).is_err());
        assert_eq!(
            breaker.state(2),
            State::Closed,
            "two failures is under the threshold"
        );
        assert!(breaker.call(2, failing(&calls)).is_err());
        assert_eq!(
            breaker.state(2),
            State::Open,
            "the third consecutive failure opens it"
        );
        assert_eq!(breaker.stats().openings, 1);
    }

    #[test]
    fn a_success_resets_the_consecutive_count() {
        let mut breaker = CircuitBreaker::new(3, 1_000);
        let calls = Cell::new(0);
        assert!(breaker.call(0, failing(&calls)).is_err());
        assert!(breaker.call(1, failing(&calls)).is_err());
        assert_eq!(breaker.call(2, succeeding(&calls)), Ok(200));
        assert!(breaker.call(3, failing(&calls)).is_err());
        assert!(breaker.call(4, failing(&calls)).is_err());
        assert_eq!(
            breaker.state(4),
            State::Closed,
            "the count restarted after the success"
        );
    }

    #[test]
    fn an_open_breaker_does_not_touch_the_dependency() {
        let mut breaker = open_breaker();
        let calls = Cell::new(0);
        for now in 0..10 {
            assert_eq!(
                breaker.call(now, succeeding(&calls)),
                Err(CallError::Rejected)
            );
        }
        assert_eq!(calls.get(), 0, "the dependency was not called at all");
        assert_eq!(breaker.stats().rejected, 10);
        assert_eq!(breaker.stats().attempts, 3, "only the failures reached it");
    }

    #[test]
    fn a_rejection_is_distinguishable_from_an_inner_error() {
        let mut breaker = open_breaker();
        let rejection = breaker.call(0, succeeding(&Cell::new(0))).unwrap_err();
        assert!(rejection.is_rejected());
        assert_eq!(rejection.into_inner(), None);

        let mut fresh = CircuitBreaker::new(1, 1_000);
        let calls = Cell::new(0);
        let inner = fresh.call(0, failing(&calls)).unwrap_err();
        assert!(!inner.is_rejected());
        assert_eq!(inner.into_inner(), Some("dependency down"));
    }

    #[test]
    fn the_window_elapsing_reports_half_open() {
        let breaker = open_breaker();
        assert_eq!(breaker.state(999), State::Open);
        assert_eq!(
            breaker.state(1_000),
            State::HalfOpen,
            "the boundary is inclusive"
        );
    }

    #[test]
    fn a_backwards_clock_does_not_open_the_window() {
        let mut breaker = CircuitBreaker::new(1, 1_000);
        let calls = Cell::new(0);
        assert!(
            breaker.call(5_000, failing(&calls)).is_err(),
            "opens at 5000"
        );
        assert_eq!(
            breaker.state(500),
            State::Open,
            "saturating_sub means a rewound clock is zero elapsed, not a wrapped eternity"
        );
        assert_eq!(breaker.state(6_000), State::HalfOpen);
    }

    #[test]
    fn a_successful_probe_closes_the_breaker() {
        let mut breaker = open_breaker();
        let calls = Cell::new(0);
        assert_eq!(breaker.call(1_000, succeeding(&calls)), Ok(200));
        assert_eq!(breaker.state(1_000), State::Closed);
        assert_eq!(breaker.stats().recoveries, 1);
        assert_eq!(calls.get(), 1, "exactly one probe");
    }

    #[test]
    fn a_failed_probe_reopens_and_restarts_the_window() {
        let mut breaker = open_breaker();
        let calls = Cell::new(0);
        assert!(breaker.call(1_000, failing(&calls)).is_err());
        assert_eq!(
            breaker.state(1_000),
            State::Open,
            "re-opened by the failed probe"
        );
        assert_eq!(
            breaker.state(1_999),
            State::Open,
            "the window restarted at 1000"
        );
        assert_eq!(breaker.stats().openings, 2);
        assert_eq!(breaker.stats().rejected, 0);
    }

    #[test]
    #[should_panic(expected = "failure_threshold must be at least 1")]
    fn a_zero_threshold_is_refused() {
        CircuitBreaker::new(0, 1_000);
    }
}
