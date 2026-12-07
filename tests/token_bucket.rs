use ratelimit_rs::{ConfigError, TokenBucket};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn rejects_zero_configuration() {
    assert_eq!(
        TokenBucket::new(0, 1, Duration::from_secs(1)).err(),
        Some(ConfigError::ZeroCapacity)
    );
    assert_eq!(
        TokenBucket::new(1, 0, Duration::from_secs(1)).err(),
        Some(ConfigError::ZeroRefillTokens)
    );
    assert_eq!(
        TokenBucket::new(1, 1, Duration::ZERO).err(),
        Some(ConfigError::ZeroRefillPeriod)
    );
}

#[test]
fn starts_full_and_rejection_does_not_consume_tokens() {
    let bucket = TokenBucket::new(2, 1, Duration::from_secs(1)).unwrap();
    let now = Instant::now();

    assert!(bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now));
    assert!(!bucket.try_acquire_at(now));
    assert!(!bucket.try_acquire_at(now));
    assert_eq!(bucket.available_at(now), 0.0);
}

#[test]
fn refills_at_exact_period_boundary() {
    let bucket = TokenBucket::new(2, 1, Duration::from_secs(1)).unwrap();
    let now = Instant::now();

    assert!(bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now));
    assert!(!bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now + Duration::from_secs(1)));
}

#[test]
fn concurrent_callers_cannot_overspend_initial_capacity() {
    let bucket = Arc::new(TokenBucket::new(50, 1, Duration::from_secs(3600)).unwrap());
    let threads: Vec<_> = (0..16)
        .map(|_| {
            let bucket = Arc::clone(&bucket);
            thread::spawn(move || {
                (0..100)
                    .filter(|_| bucket.try_acquire())
                    .count()
            })
        })
        .collect();

    let accepted: usize = threads.into_iter().map(|thread| thread.join().unwrap()).sum();
    assert_eq!(accepted, 50);
}

#[test]
fn preserves_fractional_refill_across_checks() {
    let bucket = TokenBucket::new(1, 1, Duration::from_secs(2)).unwrap();
    let now = Instant::now();

    assert!(bucket.try_acquire_at(now));
    assert!(!bucket.try_acquire_at(now));
    assert!((bucket.available_at(now + Duration::from_millis(500)) - 0.25).abs() < 0.000_001);
    assert!((bucket.available_at(now + Duration::from_secs(1)) - 0.5).abs() < 0.000_001);
    assert!(!bucket.try_acquire_at(now + Duration::from_millis(1999)));
    assert!(bucket.try_acquire_at(now + Duration::from_secs(2)));
}

#[test]
fn earlier_timestamps_do_not_rewind_refill_state() {
    let bucket = TokenBucket::new(2, 1, Duration::from_secs(1)).unwrap();
    let now = Instant::now();

    assert!(bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now));
    assert!(!bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now + Duration::from_secs(1)));
    assert!(!bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now + Duration::from_secs(2)));
}

#[test]
fn long_idle_periods_saturate_at_capacity() {
    let bucket = TokenBucket::new(3, 1, Duration::from_secs(1)).unwrap();
    let now = Instant::now();

    for _ in 0..3 {
        assert!(bucket.try_acquire_at(now));
    }
    assert!((bucket.available_at(now + Duration::from_secs(86_400)) - 3.0).abs() < 0.000_001);
}

#[test]
fn retry_after_reports_exact_and_fractional_waits() {
    let bucket = TokenBucket::new(2, 1, Duration::from_secs(2)).unwrap();
    let now = Instant::now();

    assert!(bucket.try_acquire_at(now));
    assert!(bucket.try_acquire_at(now));
    assert_eq!(bucket.retry_after_at(1, now), Some(Duration::from_secs(2)));
    assert_eq!(
        bucket.retry_after_at(1, now + Duration::from_millis(500)),
        Some(Duration::from_millis(1500))
    );
    assert_eq!(
        bucket.retry_after_at(1, now + Duration::from_secs(2)),
        Some(Duration::ZERO)
    );
    assert_eq!(bucket.retry_after_at(3, now), None);
}

#[test]
fn retry_after_for_zero_tokens_is_zero() {
    let bucket = TokenBucket::new(1, 1, Duration::from_secs(1)).unwrap();
    assert_eq!(bucket.retry_after_at(0, Instant::now()), Some(Duration::ZERO));
}

#[test]
fn weighted_acquisition_is_atomic_and_all_or_nothing() {
    let bucket = TokenBucket::new(5, 2, Duration::from_secs(2)).unwrap();
    let now = Instant::now();

    assert!(bucket.try_acquire_n_at(3, now));
    assert!(!bucket.try_acquire_n_at(3, now));
    assert_eq!(bucket.available_at(now), 2.0);
    assert!(bucket.try_acquire_n_at(2, now));
    assert_eq!(bucket.available_at(now), 0.0);
    assert!(!bucket.try_acquire_n_at(6, now));
}

#[test]
fn zero_weight_is_a_noop_and_configuration_is_readable() {
    let period = Duration::from_millis(250);
    let bucket = TokenBucket::new(7, 3, period).unwrap();

    assert!(bucket.try_acquire_n_at(0, Instant::now()));
    assert_eq!(bucket.capacity(), 7);
    assert_eq!(bucket.refill_tokens(), 3);
    assert_eq!(bucket.refill_period(), period);
}
