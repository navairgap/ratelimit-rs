#![forbid(unsafe_code)]

//! Small, thread-safe, in-memory rate-limiting primitives.
//!
//! The initial implementation is a token bucket. It uses monotonic time,
//! supports deterministic checks with an explicit Instant, and keeps
//! admission decisions atomic across threads. State is local to this process.

use std::sync::Mutex;
use std::time::{Duration, Instant};

mod keyed;
pub use keyed::{KeyedAcquireError, KeyedConfigError, KeyedTokenBucket};

/// Errors returned when a token bucket is configured with invalid values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    /// The bucket cannot hold zero tokens.
    ZeroCapacity,
    /// The refill rate must add at least one token over its period.
    ZeroRefillTokens,
    /// The refill period must be nonzero.
    ZeroRefillPeriod,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::ZeroCapacity => "capacity must be greater than zero",
            Self::ZeroRefillTokens => "refill_tokens must be greater than zero",
            Self::ZeroRefillPeriod => "refill_period must be greater than zero",
        };
        f.write_str(message)
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug)]
struct State {
    tokens: u32,
    /// Remainder of the refill numerator; always less than period nanoseconds.
    refill_remainder: u128,
    last_refill: Instant,
}

/// A thread-safe, in-memory token bucket.
///
/// A new bucket starts full. It refills continuously at the configured
/// average rate, up to capacity. A rejected acquisition does not consume
/// tokens. Cloning is intentionally not implemented: callers share one
/// limiter through a reference or Arc.
///
/// The internal balance uses whole tokens and an integer fractional
/// remainder. The mutex makes refill and consumption one atomic operation.
pub struct TokenBucket {
    capacity: u32,
    refill_tokens: u32,
    refill_period: Duration,
    state: Mutex<State>,
}

impl TokenBucket {
    pub(crate) fn validate_configuration(
        capacity: u32,
        refill_tokens: u32,
        refill_period: Duration,
    ) -> Result<(), ConfigError> {
        if capacity == 0 {
            return Err(ConfigError::ZeroCapacity);
        }
        if refill_tokens == 0 {
            return Err(ConfigError::ZeroRefillTokens);
        }
        if refill_period.is_zero() {
            return Err(ConfigError::ZeroRefillPeriod);
        }
        Ok(())
    }

    /// Create a full bucket with the given refill rate.
    ///
    /// Returns a typed error if capacity, refill tokens, or refill period
    /// is zero.
    pub fn new(
        capacity: u32,
        refill_tokens: u32,
        refill_period: Duration,
    ) -> Result<Self, ConfigError> {
        Self::validate_configuration(capacity, refill_tokens, refill_period)?;
        Ok(Self::with_start_at(
            capacity,
            refill_tokens,
            refill_period,
            Instant::now(),
        ))
    }

    pub(crate) fn with_start_at(
        capacity: u32,
        refill_tokens: u32,
        refill_period: Duration,
        now: Instant,
    ) -> Self {
        Self {
            capacity,
            refill_tokens,
            refill_period,
            state: Mutex::new(State {
                tokens: capacity,
                refill_remainder: 0,
                last_refill: now,
            }),
        }
    }

    fn refill_state(&self, state: &mut State, now: Instant) {
        let Some(elapsed) = now.checked_duration_since(state.last_refill) else {
            // A supplied timestamp must never move the stored clock backwards.
            return;
        };
        let elapsed_nanos = elapsed.as_nanos();
        if elapsed_nanos == 0 {
            return;
        }

        let period_nanos = self.refill_period.as_nanos();
        let refill_rate = u128::from(self.refill_tokens);

        // Decompose elapsed time before multiplying. Each intermediate stays
        // within u128 for the full range of Duration and u32 configuration.
        let complete_periods = elapsed_nanos / period_nanos;
        let partial_period_nanos = elapsed_nanos % period_nanos;
        let complete_tokens = complete_periods * refill_rate;
        let partial_numerator =
            partial_period_nanos * refill_rate + state.refill_remainder;
        let partial_tokens = partial_numerator / period_nanos;
        let earned_tokens = complete_tokens + partial_tokens;
        let missing_tokens = u128::from(self.capacity - state.tokens);

        if earned_tokens >= missing_tokens {
            state.tokens = self.capacity;
            // Time spent at capacity cannot be banked for a larger future burst.
            state.refill_remainder = 0;
        } else {
            state.tokens += earned_tokens as u32;
            state.refill_remainder = partial_numerator % period_nanos;
        }

        state.last_refill = now;
    }

    /// Attempt to consume one token using the current monotonic clock.
    pub fn try_acquire(&self) -> bool {
        self.try_acquire_at(Instant::now())
    }

    /// Attempt to consume one token at a supplied monotonic instant.
    ///
    /// Earlier timestamps are ignored. This method does not sleep or queue a
    /// denied request.
    pub fn try_acquire_at(&self, now: Instant) -> bool {
        self.try_acquire_n_at(1, now)
    }

    /// Attempt to consume token_count tokens using the current clock.
    ///
    /// A zero-token request is a no-op and succeeds. A request larger than
    /// capacity is rejected. The whole amount is consumed atomically or not
    /// at all.
    pub fn try_acquire_n(&self, token_count: u32) -> bool {
        self.try_acquire_n_at(token_count, Instant::now())
    }

    /// Attempt an all-or-nothing weighted acquisition at a supplied instant.
    ///
    /// A rejected request leaves the available balance unchanged.
    pub fn try_acquire_n_at(&self, token_count: u32, now: Instant) -> bool {
        if token_count == 0 {
            return true;
        }

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.refill_state(&mut state, now);

        if token_count > state.tokens {
            return false;
        }
        state.tokens -= token_count;
        true
    }

    /// Estimate the duration until token_count whole tokens are available.
    ///
    /// Returns zero when the requested amount is already available, and None
    /// when the amount exceeds capacity or the wait cannot be represented by
    /// Duration. This is an estimate only: it does not reserve tokens.
    pub fn retry_after(&self, token_count: u32) -> Option<Duration> {
        self.retry_after_at(token_count, Instant::now())
    }

    /// Estimate the wait for token_count tokens at a supplied instant.
    ///
    /// Positive waits are rounded up to the nearest nanosecond.
    pub fn retry_after_at(&self, token_count: u32, now: Instant) -> Option<Duration> {
        if token_count == 0 {
            return Some(Duration::ZERO);
        }
        if token_count > self.capacity {
            return None;
        }

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.refill_state(&mut state, now);

        let missing_tokens = token_count.saturating_sub(state.tokens);
        if missing_tokens == 0 {
            return Some(Duration::ZERO);
        }

        let required_numerator =
            u128::from(missing_tokens) * self.refill_period.as_nanos();
        let remaining_numerator = required_numerator - state.refill_remainder;
        let rate = u128::from(self.refill_tokens);
        let whole_nanos = remaining_numerator / rate;
        let wait_nanos = if remaining_numerator % rate == 0 {
            whole_nanos
        } else {
            whole_nanos + 1
        };

        let nanos_per_second = 1_000_000_000_u128;
        let seconds = wait_nanos / nanos_per_second;
        if seconds > u128::from(u64::MAX) {
            return None;
        }

        Some(Duration::new(
            seconds as u64,
            (wait_nanos % nanos_per_second) as u32,
        ))
    }

    /// Return the configured maximum token balance.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Return the number of tokens added per refill period.
    pub fn refill_tokens(&self) -> u32 {
        self.refill_tokens
    }

    /// Return the configured refill period.
    pub fn refill_period(&self) -> Duration {
        self.refill_period
    }

    /// Return the available token count after applying refill at the supplied
    /// instant. The result is informational; admission uses integer accounting.
    pub fn available_at(&self, now: Instant) -> f64 {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.refill_state(&mut state, now);

        let fractional = state.refill_remainder as f64 / self.refill_period.as_nanos() as f64;
        f64::from(state.tokens) + fractional
    }
}
