# ratelimit-rs

Small, dependency-free rate-limiting primitives for Rust services.

> **Status: early development (0.1.0).** The thread-safe in-memory token bucket is implemented. The public API may evolve before a stable 1.0 release.

## Why this crate?

The core limiter is framework-independent. It can be used from synchronous services, command-line tools, background workers, or as the foundation for an adapter.

- A token bucket starts full and allows a configured burst.
- Refill is based on monotonic elapsed time.
- Invalid configuration returns a typed error.
- Rejected requests do not consume tokens.
- A mutex makes each check-and-consume operation atomic across threads.
- The crate has no runtime or third-party dependencies.

## Quick start

Add the crate to your project:

```toml
[dependencies]
ratelimit-rs = "0.1"
```

Create a bucket with a capacity of 10 requests and a refill rate of 2 requests per second:

```rust
use ratelimit_rs::TokenBucket;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let limiter = TokenBucket::new(10, 2, Duration::from_secs(1))?;

    if limiter.try_acquire() {
        println!("request accepted");
    } else {
        println!("request rate limited");
    }

    Ok(())
}
```

## Configuration

`TokenBucket::new(capacity, refill_tokens, refill_period)` requires all three values to be positive. The bucket starts full. Refill is continuous at the configured average rate and is capped at `capacity`.

A rejected acquisition leaves the token balance unchanged. The clock is monotonic; tests and advanced callers can supply an `Instant` with `try_acquire_at` for deterministic behavior.

## Scope and limitations

This implementation is in-memory and process-local. Separate processes or replicas do not share state. It does not currently provide an HTTP or Tower middleware adapter, distributed storage, or persistence. Do not use a local bucket as a global quota across multiple service instances.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
cargo doc --no-deps
```

See [the token bucket contract](docs/token-bucket-contract.md) and [clock contract](docs/clock-contract.md) for precise behavior.

## License

MIT. See [LICENSE](LICENSE).
