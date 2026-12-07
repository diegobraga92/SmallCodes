use resilience_patterns::{run_retry, BreakerState, CircuitBreaker, RetryPolicy, TokenBucket};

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
    assert_eq!(outcome.delays, [100, 200]); // backoff between attempts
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
    assert_eq!(outcome.delays, [100, 200, 250]); // 400 capped to 250
}

#[test]
fn token_bucket_limits_then_refills() {
    let mut bucket = TokenBucket::new(2.0, 1.0, 0);
    assert!(bucket.try_acquire(0, 1.0));
    assert!(bucket.try_acquire(0, 1.0));
    assert!(!bucket.try_acquire(0, 1.0)); // empty at t=0
    assert!(bucket.try_acquire(1000, 1.0)); // one second later, one token back
    assert!(!bucket.try_acquire(1000, 5.0)); // never more than capacity at once
}

#[test]
fn circuit_breaker_trips_opens_and_recovers() {
    let mut breaker = CircuitBreaker::new(2, 1000);
    assert!(breaker.allow(0));
    breaker.on_failure(0);
    assert_eq!(breaker.state(), BreakerState::Closed);
    breaker.on_failure(0); // second failure trips it
    assert_eq!(breaker.state(), BreakerState::Open);
    assert!(!breaker.allow(500)); // still open
    assert!(breaker.allow(1000)); // reset window elapsed -> half-open
    assert_eq!(breaker.state(), BreakerState::HalfOpen);
    breaker.on_success();
    assert_eq!(breaker.state(), BreakerState::Closed);
    assert!(breaker.allow(1000));
}
