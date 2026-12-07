use ratelimit_rs::{KeyedTokenBucket, TokenBucket};
use std::time::{Duration, Instant};

#[test]
fn public_types_and_methods_are_available_from_the_crate_root() {
    let period = Duration::from_secs(1);
    let bucket = TokenBucket::new(8, 2, period).unwrap();
    let now = Instant::now();

    assert_eq!(bucket.capacity(), 8);
    assert_eq!(bucket.refill_tokens(), 2);
    assert_eq!(bucket.refill_period(), period);
    assert!(bucket.try_acquire_n_at(2, now));
    assert_eq!(bucket.retry_after_at(1, now), Some(Duration::ZERO));

    let keyed = KeyedTokenBucket::<String>::new(4, 1, period, 4, Duration::from_secs(30)).unwrap();
    assert!(keyed.try_acquire_at("tenant".to_owned(), now).unwrap());
    assert_eq!(keyed.max_keys(), 4);
    assert_eq!(keyed.idle_timeout(), Duration::from_secs(30));
    assert_eq!(keyed.tracked_keys_at(now), 1);
}
