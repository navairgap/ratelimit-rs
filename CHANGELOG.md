# Changelog

Notable changes to ratelimit-rs are recorded here.

## Unreleased

### Added

- Thread-safe in-memory token bucket with monotonic integer refill accounting.
- Weighted, all-or-nothing token acquisition.
- Conservative retry-after duration estimates.
- Bounded per-key buckets with idle expiration and explicit key-capacity errors.
- Deterministic tests for refill boundaries, concurrency, and keyed state limits.
- Runnable basic, weighted, and per-client examples.
- GitHub Actions checks for formatting, Clippy, tests, examples, and documentation.

### Notes

- The crate is early development and its API may evolve before 1.0.
- State is process-local; no HTTP adapter, distributed backend, or persistence layer is included.
