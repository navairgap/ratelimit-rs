# Token bucket contract

This document describes the behavior of the in-memory `TokenBucket` implementation.

## Configuration

- `capacity` must be greater than zero.
- `refill_tokens` must be greater than zero.
- `refill_period` must be nonzero.
- Invalid configuration returns a typed `ConfigError`; construction does not silently clamp values.
- A new bucket starts with its full capacity.

## Request semantics

1. Refill according to elapsed monotonic time.
2. Cap the available balance at the configured capacity.
3. If enough tokens are available, consume the requested amount and allow the acquisition.
4. Otherwise reject without consuming tokens.

The initial API acquires one token per call. A denied call does not reserve future capacity. There is no queue and no waiting inside the limiter.

## Time behavior

The implementation accepts an explicit `Instant` for deterministic checks. Equal timestamps add no refill. A timestamp earlier than the last accepted timestamp is treated as zero elapsed time and never moves the stored clock backwards.

The refill calculation preserves sub-token progress between calls. It must not round each partial interval independently. Long idle periods fill the bucket but never grant more than capacity.

## Concurrency and scope

The check, refill, and consumption for a bucket are protected by one mutex. Calls sharing the same `TokenBucket` cannot spend the same token twice. This guarantee is local to the process and the particular bucket instance; independent instances do not coordinate.

## Required regression coverage

Tests cover invalid configuration, a full initial burst, repeated rejection, exact refill boundaries, fractional refill, backwards timestamps, capacity saturation, and concurrent callers. Tests use supplied monotonic instants rather than sleeping.
