# Clock and refill precision contract

The limiter measures elapsed time with `std::time::Instant`. Calendar time and wall-clock adjustments are not part of token accounting.

## Clock rules

- Equal timestamps represent zero elapsed time.
- A timestamp earlier than the last stored instant is ignored.
- The last-refill instant never moves backwards.
- Tests provide explicit monotonic instants and do not sleep.

## Refill arithmetic

Durations are converted to integer nanoseconds with `Duration::as_nanos`. The bucket stores whole tokens plus a fractional refill numerator whose denominator is the configured refill period in nanoseconds.

Elapsed time is decomposed into complete refill periods and a remainder before multiplication. This avoids overflowing an intermediate product for large `Duration` values. The fractional numerator is carried forward between checks, and the balance saturates at capacity. Reaching capacity clears excess fractional progress so idle time cannot be banked for a burst larger than the configured capacity.

The public available-token estimate is returned as `f64` for convenient inspection; admission decisions use integer token accounting.

## Retry timing

A retry estimate is the duration needed to accumulate the requested number of whole tokens from the current balance. Nanoseconds are rounded upward, never downward. A request larger than bucket capacity has no finite retry estimate and returns `None`. The estimate is local to this bucket and does not reserve a token.

## Tests

Cover an exact refill boundary, just-before and just-after a boundary, fractional accumulation across calls, a large elapsed interval, capacity saturation, backwards timestamps, and retry-hint rounding. Do not use wall-clock time or sleep-based assertions.
