//! A token-bucket rate limiter with an explicit timestamp, so it is deterministic
//! to test and easy to compose with any clock.

/// A classic token bucket keyed off millisecond timestamps.
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_ms: u64,
}

impl TokenBucket {
    /// Start full at `now_ms`.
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
        self.last_ms = now_ms.max(self.last_ms);
    }

    /// Try to take `n` tokens at `now_ms`, refilling first. Never goes negative.
    pub fn try_acquire(&mut self, now_ms: u64, n: f64) -> bool {
        self.refill(now_ms);
        if self.tokens + f64::EPSILON >= n {
            self.tokens = (self.tokens - n).max(0.0);
            true
        } else {
            false
        }
    }

    /// Current tokens after refilling at `now_ms`, capped at capacity.
    pub fn available(&mut self, now_ms: u64) -> f64 {
        self.refill(now_ms);
        self.tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_full_and_limits_bursts() {
        let mut bucket = TokenBucket::new(2.0, 1.0, 0);
        assert!(bucket.try_acquire(0, 1.0));
        assert!(bucket.try_acquire(0, 1.0));
        assert!(!bucket.try_acquire(0, 1.0));
        assert!(bucket.available(0).abs() < 1e-9);
    }

    #[test]
    fn refills_by_elapsed_time() {
        let mut bucket = TokenBucket::new(2.0, 1.0, 0);
        assert!(bucket.try_acquire(0, 2.0));
        assert!(bucket.try_acquire(1000, 1.0));
        assert!(!bucket.try_acquire(1000, 1.0));
        assert!(bucket.available(1500) > 0.49 && bucket.available(1500) < 0.51);
    }

    #[test]
    fn refill_is_capped_and_ignores_backwards_time() {
        let mut bucket = TokenBucket::new(3.0, 2.0, 1_000);
        assert!((bucket.available(1_000_000) - 3.0).abs() < 1e-9);
        assert!(bucket.try_acquire(500, 1.0));  // time went backwards: no refill, cap remains
    }

    #[test]
    fn supports_fractional_costs() {
        let mut bucket = TokenBucket::new(1.0, 2.0, 0);
        assert!(bucket.try_acquire(0, 0.5));
        assert!(bucket.try_acquire(0, 0.5));
        assert!(!bucket.try_acquire(0, 0.5));
        assert!(bucket.try_acquire(250, 0.5)); // 2/s * 0.25s = 0.5
    }
}