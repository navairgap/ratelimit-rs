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
