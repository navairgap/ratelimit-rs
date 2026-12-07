# Public API guide

## TokenBucket

Create a bucket with positive capacity, refill token count, and refill period:

```rust
use ratelimit_rs::TokenBucket;
use std::error::Error;
use std::time::Duration;

fn main() -> Result<(), Box<dyn Error>> {
    let limiter = TokenBucket::new(10, 2, Duration::from_secs(1))?;
    assert!(limiter.try_acquire());
    Ok(())
}
```

The bucket starts full. try_acquire consumes one token. try_acquire_n consumes a requested number of tokens atomically. A zero-token request succeeds without changing state; a request larger than capacity is denied. A denied request does not consume tokens.

The *_at methods accept an Instant for deterministic tests. An earlier instant is ignored. available_at returns an informational fractional count; the admission path uses integer accounting.

retry_after and retry_after_at estimate the time until the requested whole-token amount is available. They do not reserve capacity. They return None when the requested amount exceeds capacity or the resulting wait cannot be represented by Duration.

The capacity, refill_tokens, and refill_period methods return the configured values.

## KeyedTokenBucket

KeyedTokenBucket stores one TokenBucket per key. Its constructor requires max_keys and idle_timeout in addition to the bucket configuration.

A new key starts with a full bucket. Successful acquisitions refresh that key's idle timer; denied acquisitions do not. Expired entries are removed before a new key is inserted. If the table is full with no expired entry, the operation returns KeyCapacityReached. The existing active entries are not evicted.

Keys are compared and hashed using their Eq and Hash implementations. Normalize keys in the application before calling the limiter when necessary.

## Error types

- ConfigError reports zero capacity, refill token count, or refill period.
- KeyedConfigError reports invalid keyed-limiter configuration, including an underlying ConfigError.
- KeyedAcquireError::KeyCapacityReached means the keyed state table is at its configured limit and no expired key can be removed.

All these errors implement Display and std::error::Error.
