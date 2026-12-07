use ratelimit_rs::{
    ConfigError, KeyedAcquireError, KeyedConfigError, KeyedTokenBucket,
};
use std::time::{Duration, Instant};

#[test]
fn rejects_invalid_keyed_configuration() {
    assert_eq!(
        KeyedTokenBucket::<String>::new(1, 1, Duration::from_secs(1), 0, Duration::from_secs(5))
            .err(),
        Some(KeyedConfigError::ZeroMaxKeys)
    );
    assert_eq!(
        KeyedTokenBucket::<String>::new(1, 1, Duration::from_secs(1), 1, Duration::ZERO).err(),
        Some(KeyedConfigError::ZeroIdleTimeout)
    );
    assert_eq!(
        KeyedTokenBucket::<String>::new(0, 1, Duration::from_secs(1), 1, Duration::from_secs(5))
            .err(),
        Some(KeyedConfigError::Bucket(ConfigError::ZeroCapacity))
    );
}

#[test]
fn each_key_receives_an_independent_token_budget() {
    let limiter = KeyedTokenBucket::<String>::new(
        1,
        1,
        Duration::from_secs(1),
        2,
        Duration::from_secs(30),
    )
    .unwrap();
    let now = Instant::now();

    assert!(limiter.try_acquire_at("alice".to_owned(), now).unwrap());
    assert!(limiter.try_acquire_at("bob".to_owned(), now).unwrap());
    assert!(!limiter.try_acquire_at("alice".to_owned(), now).unwrap());
    assert!(!limiter.try_acquire_at("bob".to_owned(), now).unwrap());
    assert_eq!(limiter.tracked_keys(), 2);
}

#[test]
fn full_key_table_rejects_new_keys_without_evicting_active_keys() {
    let limiter = KeyedTokenBucket::<String>::new(
        3,
        1,
        Duration::from_secs(1),
        1,
        Duration::from_secs(30),
    )
    .unwrap();
    let now = Instant::now();

    assert!(limiter.try_acquire_at("active".to_owned(), now).unwrap());
    assert_eq!(
        limiter.try_acquire_at("new".to_owned(), now),
        Err(KeyedAcquireError::KeyCapacityReached)
    );
    assert!(limiter.try_acquire_at("active".to_owned(), now).unwrap());
    assert_eq!(limiter.tracked_keys(), 1);
}

#[test]
fn keys_expire_at_the_exact_idle_timeout_boundary() {
    let limiter = KeyedTokenBucket::<String>::new(
        1,
        1,
        Duration::from_secs(1),
        1,
        Duration::from_secs(10),
    )
    .unwrap();
    let start = Instant::now();

    assert!(limiter.try_acquire_at("client".to_owned(), start).unwrap());
    assert_eq!(limiter.tracked_keys_at(start + Duration::from_secs(9)), 1);
    assert_eq!(limiter.prune_expired_at(start + Duration::from_secs(10)), 1);
    assert_eq!(limiter.tracked_keys(), 0);
    assert!(limiter
        .try_acquire_at("replacement".to_owned(), start + Duration::from_secs(10))
        .unwrap());
}

#[test]
fn denied_requests_do_not_extend_the_idle_timer() {
    let limiter = KeyedTokenBucket::<String>::new(
        1,
        1,
        Duration::from_secs(100),
        1,
        Duration::from_secs(5),
    )
    .unwrap();
    let start = Instant::now();

    assert!(limiter.try_acquire_at("client".to_owned(), start).unwrap());
    assert!(!limiter
        .try_acquire_at("client".to_owned(), start + Duration::from_secs(4))
        .unwrap());
    assert_eq!(limiter.prune_expired_at(start + Duration::from_secs(5)), 1);
    assert_eq!(limiter.tracked_keys(), 0);
}

#[test]
fn zero_weight_and_over_capacity_requests_do_not_allocate_keys() {
    let limiter = KeyedTokenBucket::<String>::new(
        2,
        1,
        Duration::from_secs(1),
        1,
        Duration::from_secs(5),
    )
    .unwrap();
    let now = Instant::now();

    assert!(limiter.try_acquire_n_at("free".to_owned(), 0, now).unwrap());
    assert!(!limiter.try_acquire_n_at("too-heavy".to_owned(), 3, now).unwrap());
    assert_eq!(limiter.tracked_keys(), 0);
}

#[test]
fn concurrent_requests_for_one_key_cannot_overspend() {
    use std::sync::{Arc, Barrier};
    use std::thread;

    let limiter = Arc::new(
        KeyedTokenBucket::<String>::new(
            30,
            1,
            Duration::from_secs(3600),
            4,
            Duration::from_secs(60),
        )
        .unwrap(),
    );
    let start = Instant::now();
    let barrier = Arc::new(Barrier::new(16));
    let workers: Vec<_> = (0..16)
        .map(|_| {
            let limiter = Arc::clone(&limiter);
            let barrier = Arc::clone(&barrier);
            let start = start;
            thread::spawn(move || {
                barrier.wait();
                (0..10)
                    .filter(|_| limiter.try_acquire_at("shared".to_owned(), start).unwrap())
                    .count()
            })
        })
        .collect();

    let accepted: usize = workers.into_iter().map(|worker| worker.join().unwrap()).sum();
    assert_eq!(accepted, 30);
    assert_eq!(limiter.tracked_keys(), 1);
}

#[test]
fn concurrent_new_keys_never_exceed_the_configured_state_cap() {
    use std::sync::{Arc, Barrier};
    use std::thread;

    let limiter = Arc::new(
        KeyedTokenBucket::<String>::new(
            1,
            1,
            Duration::from_secs(1),
            4,
            Duration::from_secs(60),
        )
        .unwrap(),
    );
    let start = Instant::now();
    let barrier = Arc::new(Barrier::new(16));
    let workers: Vec<_> = (0..16)
        .map(|index| {
            let limiter = Arc::clone(&limiter);
            let barrier = Arc::clone(&barrier);
            let start = start;
            thread::spawn(move || {
                barrier.wait();
                limiter.try_acquire_at(format!("key-{index}"), start)
            })
        })
        .collect();

    let results: Vec<_> = workers.into_iter().map(|worker| worker.join().unwrap()).collect();
    let admitted = results.iter().filter(|result| **result == Ok(true)).count();
    let capacity_errors = results
        .iter()
        .filter(|result| **result == Err(KeyedAcquireError::KeyCapacityReached))
        .count();

    assert_eq!(admitted, 4);
    assert_eq!(capacity_errors, 12);
    assert_eq!(limiter.tracked_keys(), 4);
}
