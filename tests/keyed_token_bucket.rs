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
