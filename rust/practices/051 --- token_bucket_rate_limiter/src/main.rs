//! A token-bucket rate limiter, with time as an argument.
//!
//! A bucket holds up to `capacity` tokens and refills at `rate` tokens per second;
//! a request costs one token and is refused when none are available. The classic
//! error is not the arithmetic -- it is testing it with `sleep`, which is slow and
//! flaky and cannot express "one millisecond before the refill". `allow_at(now)`
//! takes the clock as a parameter for exactly that reason.

use std::time::{Duration, Instant};

/// A token bucket.
#[derive(Debug, Clone)]
pub struct RateLimiter {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_refill: Instant,
}

impl RateLimiter {
    /// A full bucket at `now`: `capacity` tokens, refilling at `refill_per_sec`.
    ///
    /// # Panics
    ///
    /// Panics on `capacity == 0` (nothing could ever be allowed) or a rate that is
    /// negative, NaN or infinite (the bucket would never refill, or do so
    /// nonsensically).
    pub fn new_at(now: Instant, capacity: u32, refill_per_sec: f64) -> Self {
        assert!(capacity > 0, "capacity must be greater than zero");
        assert!(
            refill_per_sec.is_finite() && refill_per_sec >= 0.0,
            "refill rate must be finite and non-negative"
        );
        Self {
            capacity: f64::from(capacity),
            tokens: f64::from(capacity),
            refill_per_sec,
            last_refill: now,
        }
    }

    /// A full bucket starting now.
    pub fn new(capacity: u32, refill_per_sec: f64) -> Self {
        Self::new_at(Instant::now(), capacity, refill_per_sec)
    }

    /// Consumes one token if available.
    pub fn allow(&mut self) -> bool {
        self.allow_at(Instant::now())
    }

    /// Consumes one token if available, as of `now` -- the deterministic form.
    pub fn allow_at(&mut self, now: Instant) -> bool {
        self.refill(now);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// How long until one token is available, as of now.
    ///
    /// `Some(Duration::ZERO)` when a request would succeed right now, `None` when
    /// the bucket can never refill (`rate == 0` and empty) -- which is the honest
    /// answer for `Retry-After`, rather than a huge made-up duration.
    pub fn retry_after(&self) -> Option<Duration> {
        self.retry_after_at(Instant::now())
    }

    /// `retry_after` as of `now`, without mutating the bucket.
    pub fn retry_after_at(&self, now: Instant) -> Option<Duration> {
        let projected = self.projected_tokens(now);
        if projected >= 1.0 {
            return Some(Duration::ZERO);
        }
        if self.refill_per_sec <= 0.0 {
            return None;
        }
        // why: compute the wait from the *projected* deficit, not from a full
        // token. `(1.0 - projected) / rate` is the exact time to the next whole
        // token, which is the number a client should sleep for.
        Some(Duration::from_secs_f64((1.0 - projected) / self.refill_per_sec))
    }

    /// Tokens available as of now, without consuming any.
    pub fn tokens_at(&self, now: Instant) -> f64 {
        self.projected_tokens(now)
    }

    /// Tokens after refilling to `now`, capped at capacity.
    fn projected_tokens(&self, now: Instant) -> f64 {
        // why: `saturating_duration_since`. A caller that passes an earlier
        // `Instant` than the last refill (a replayed timestamp, a test that goes
        // backwards) must not panic or subtract tokens.
        let elapsed = now.saturating_duration_since(self.last_refill);
        (self.tokens + elapsed.as_secs_f64() * self.refill_per_sec).min(self.capacity)
    }

    /// Applies the refill up to `now`.
    fn refill(&mut self, now: Instant) {
        // why: no `if elapsed > 0` guard and no branching -- the refill is one
        // formula, and `saturating_duration_since` already handles a caller that
        // passes an earlier instant than the last refill.
        self.tokens = self.projected_tokens(now);
        // why: advance monotonically. Assigning `now` directly would let a stale
        // timestamp move `last_refill` backwards, which quietly mints tokens on the
        // next honest call.
        self.last_refill = self.last_refill.max(now);
    }
}

fn main() {
    let start = Instant::now();
    // why: `new_at(start, ...)` rather than `new(...)`. The bucket's clock has to
    // begin at the same instant the demo reasons from, or the first refill is
    // short by however long the constructor took.
    let mut limiter = RateLimiter::new_at(start, 2, 1.0);

    println!("burst: {:?}", [limiter.allow_at(start), limiter.allow_at(start)]);
    println!("third: {}", limiter.allow_at(start));
    println!("after 1 s: {}", limiter.allow_at(start + Duration::from_secs(1)));
    println!(
        "retry after: {:?}",
        limiter.retry_after_at(start + Duration::from_secs(1))
    );
}

#[cfg(test)]
mod tests {
    use super::RateLimiter;
    use std::time::{Duration, Instant};

    /// Compares a `Duration` to a millisecond count, because the bucket does its
    /// arithmetic in `f64` and exact equality would be a trap.
    #[track_caller]
    fn assert_ms(actual: Option<Duration>, expected: f64) {
        let millis = actual.expect("a duration").as_secs_f64() * 1_000.0;
        assert!(
            (millis - expected).abs() < 0.001,
            "{millis} ms != {expected} ms"
        );
    }

    #[test]
    fn an_initial_burst_is_allowed_then_refused() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 3, 1.0);

        assert!(limiter.allow_at(t0));
        assert!(limiter.allow_at(t0));
        assert!(limiter.allow_at(t0));
        assert!(!limiter.allow_at(t0), "the bucket starts full, not infinite");
    }

    #[test]
    fn refills_after_exactly_one_interval() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 1, 1.0);

        assert!(limiter.allow_at(t0));
        assert!(!limiter.allow_at(t0 + Duration::from_millis(999)));
        assert!(limiter.allow_at(t0 + Duration::from_secs(1)));
    }

    #[test]
    fn capacity_caps_the_bucket() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 2, 10.0);

        assert!(limiter.allow_at(t0));
        assert!(limiter.allow_at(t0));
        assert!(!limiter.allow_at(t0));

        // Ten seconds at 10 tokens/s is 100 tokens of refill, but the bucket holds
        // two: capacity is a bound, not a running total.
        let much_later = t0 + Duration::from_secs(10);
        assert!(limiter.allow_at(much_later));
        assert!(limiter.allow_at(much_later));
        assert!(!limiter.allow_at(much_later));
    }

    #[test]
    fn fractional_refill_is_allowed_at_the_boundary() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 1, 2.0); // one token every 500 ms

        assert!(limiter.allow_at(t0));
        assert!(!limiter.allow_at(t0 + Duration::from_millis(499)));
        assert!(limiter.allow_at(t0 + Duration::from_millis(500)));
    }

    #[test]
    fn many_small_steps_equal_one_big_step() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 1, 1.0); // one token per second

        assert!(limiter.allow_at(t0));
        // Four 250 ms steps must add up to the one token a single 1 s step would
        // produce: only the fourth attempt succeeds.
        for step in 1..=4u32 {
            let now = t0 + Duration::from_millis(u64::from(step) * 250);
            assert_eq!(limiter.allow_at(now), step == 4, "step {step}");
        }
    }

    #[test]
    fn retry_after_reports_the_exact_deficit() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 1, 1.0);

        assert!(limiter.allow_at(t0));
        assert_ms(limiter.retry_after_at(t0), 1_000.0);
        assert_ms(limiter.retry_after_at(t0 + Duration::from_millis(400)), 600.0);

        let after_a_token = t0 + Duration::from_secs(1);
        assert_eq!(limiter.retry_after_at(after_a_token), Some(Duration::ZERO));
    }

    #[test]
    fn a_zero_rate_never_refills_and_never_promises_a_retry() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 1, 0.0);

        assert!(limiter.allow_at(t0));
        assert!(!limiter.allow_at(t0 + Duration::from_secs(3_600)));
        assert_eq!(limiter.retry_after_at(t0), None, "no refill, no estimate");
    }

    #[test]
    fn an_earlier_timestamp_neither_panics_nor_mints_tokens() {
        let t0 = Instant::now();
        let mut limiter = RateLimiter::new_at(t0, 1, 1.0);

        assert!(limiter.allow_at(t0 + Duration::from_secs(5)));
        // A replayed or clock-skewed timestamp must not create tokens.
        assert!(!limiter.allow_at(t0));
        assert!(!limiter.allow_at(t0 + Duration::from_millis(500)));
    }

    #[test]
    fn tokens_at_does_not_consume() {
        let t0 = Instant::now();
        let limiter = RateLimiter::new_at(t0, 2, 1.0);
        assert_eq!(limiter.tokens_at(t0), 2.0);
        assert_eq!(limiter.tokens_at(t0 + Duration::from_secs(1)), 2.0, "capped");
    }
}
