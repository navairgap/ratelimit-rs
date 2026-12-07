# ratelimit-rs

Small, dependency-free rate-limiting primitives for Rust services.

> **Status: early development (0.1.0).** The core token bucket and bounded keyed limiter are implemented. The public API may evolve before a stable 1.0 release.

## Features

- Thread-safe in-memory token bucket using monotonic time.
- Integer nanosecond refill accounting with carried fractional progress.
- Weighted, all-or-nothing acquisition for requests with different costs.
- Conservative retry-after estimates rounded up to the next nanosecond.
- Optional per-key buckets with a hard state cap and idle expiration.
- Typed configuration and key-capacity errors.
- No async runtime or third-party dependencies.

## Add the dependency

Use the Git repository until a crates.io release is published:

```toml
[dependencies]
ratelimit-rs = { git = "https://github.com/navairgap/ratelimit-rs" }
```

## Basic token bucket

This example allows a burst of 10 units and refills 2 units per second:

```rust
use ratelimit_rs::TokenBucket;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let limiter = TokenBucket::new(10, 2, Duration::from_secs(1))?;

    if limiter.try_acquire() {
        println!("request accepted");
    } else if let Some(wait) = limiter.retry_after(1) {
        println!("rate limited; retry in {wait:?}");
    }

    Ok(())
}
```

## Weighted requests

Use weighted acquisitions when operations have different costs. Each operation either consumes its full cost or consumes nothing:

```rust
let expensive_operation_cost = 5;
if limiter.try_acquire_n(expensive_operation_cost) {
    // Run the operation.
}
```

The complete runnable example is in [examples/weighted.rs](examples/weighted.rs).

## Per-client limits

Use KeyedTokenBucket when each tenant or client needs an independent budget:

```rust
use ratelimit_rs::KeyedTokenBucket;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let per_client = KeyedTokenBucket::<String>::new(
        10,
        2,
        Duration::from_secs(1),
        10_000,
        Duration::from_secs(60),
    )?;

    let client_id = String::from("tenant-42");
    let allowed = per_client.try_acquire(client_id)?;
    println!("allowed: {allowed}");
    Ok(())
}
```

The keyed limiter never retains more than max_keys. Expired entries are removed before insertion. If the table is full and all keys are still active, a typed KeyCapacityReached error is returned; active keys are not silently evicted. Only successful acquisitions refresh a key's idle timer.

See [examples/keyed.rs](examples/keyed.rs) for a complete program.

## Correctness and concurrency

The check, refill, and consumption of a token bucket are atomic. Keyed operations are also synchronized; the current keyed implementation uses a single map mutex, so calls for different keys are serialized.

Tests use explicit monotonic instants rather than sleeps. Refill arithmetic uses whole tokens plus an integer remainder, avoiding floating-point admission decisions. The available-token accessor is an informational f64 representation only.

## Scope and limitations

All state is in memory and local to one process. Independent processes and replicas do not share quotas. This crate does not currently include an HTTP or Tower middleware adapter, distributed backend, persistence layer, or global quota coordination.

Retry estimates are advisory and do not reserve capacity. Another caller may consume the available tokens before a retry arrives.

## Development

The minimum supported Rust version is 1.70.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
```

GitHub Actions runs the same formatting, lint, test, example-compilation, and documentation checks on pushes to main and pull requests.

Further details:

- [Token bucket contract](docs/token-bucket-contract.md)
- [Clock and refill precision](docs/clock-contract.md)
- [Keyed limiter and eviction contract](docs/keyed-limiter-contract.md)
- [Public API guide](docs/api.md)
- [Security and deployment notes](docs/security.md)
- [Contributing](CONTRIBUTING.md)

## License

MIT. See [LICENSE](LICENSE).
