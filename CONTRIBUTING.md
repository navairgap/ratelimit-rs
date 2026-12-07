# Contributing

Thanks for helping improve ratelimit-rs. The crate is intentionally small and dependency-free; changes should preserve predictable admission behavior and a clear process-local scope.

## Toolchain

- Rust 1.70 or newer.
- Cargo and rustfmt.
- Clippy for lint checks.

## Before opening a pull request

Run the same checks used by CI:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
```

The all-targets test command also compiles the examples.

## Tests

Prefer deterministic tests that supply an Instant rather than sleeping. Add coverage for exact refill boundaries, fractional progress, rejected requests, invalid configuration, and relevant concurrent interleavings. For keyed behavior, also assert that the retained key count never exceeds max_keys and that active keys are not evicted to make room.

## API and compatibility

Document units and boundary behavior on public methods. Invalid user configuration should return a typed error instead of panicking. Do not add a runtime, HTTP framework, or third-party dependency without a concrete use case and a review of its maintenance and MSRV impact.

Avoid performance claims unless a reproducible benchmark is included with the hardware, compiler version, and workload.

## Pull request checklist

- [ ] The change is focused and has a descriptive commit history.
- [ ] Public behavior and limitations are documented.
- [ ] Regression tests cover the changed behavior.
- [ ] Formatting, Clippy, tests, and documentation checks pass.
