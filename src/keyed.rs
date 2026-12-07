use crate::{ConfigError, TokenBucket};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Errors returned when a keyed limiter is configured with invalid values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyedConfigError {
    /// The key table must be able to hold at least one key.
    ZeroMaxKeys,
    /// Idle expiration must be nonzero.
    ZeroIdleTimeout,
    /// The underlying token bucket configuration is invalid.
    Bucket(ConfigError),
}

impl std::fmt::Display for KeyedConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroMaxKeys => f.write_str("max_keys must be greater than zero"),
            Self::ZeroIdleTimeout => f.write_str("idle_timeout must be greater than zero"),
            Self::Bucket(error) => write!(f, "invalid token bucket configuration: {error}"),
        }
    }
}

impl std::error::Error for KeyedConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Bucket(error) => Some(error),
            Self::ZeroMaxKeys | Self::ZeroIdleTimeout => None,
        }
    }
}

/// Errors returned while acquiring a token from a keyed limiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyedAcquireError {
    /// The key table is full and has no expired entry that can be removed.
    KeyCapacityReached,
}

impl std::fmt::Display for KeyedAcquireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeyCapacityReached => {
                f.write_str("maximum tracked key count reached; no idle key could be evicted")
            }
        }
    }
}

impl std::error::Error for KeyedAcquireError {}

struct KeyedEntry {
    bucket: TokenBucket,
    last_success: Instant,
}

/// A bounded, thread-safe token bucket per key.
///
/// Each new key receives a full bucket. The table never exceeds max_keys.
/// Entries expire after idle_timeout without a successful acquisition. A
/// denied acquisition does not refresh the idle timer, so rejected traffic
/// cannot keep arbitrary keys resident indefinitely.
///
/// When the table is full, expired entries are pruned first. If every entry is
/// still active, a new key receives KeyCapacityReached; an active key is never
/// silently evicted to make room. The implementation uses one mutex for the
/// key table and its per-key operations, so calls for different keys are
/// serialized. State is in-memory and local to this process.
pub struct KeyedTokenBucket<K>
where
    K: Eq + Hash,
{
    capacity: u32,
    refill_tokens: u32,
    refill_period: Duration,
    max_keys: usize,
    idle_timeout: Duration,
    entries: Mutex<HashMap<K, KeyedEntry>>,
}

impl<K> KeyedTokenBucket<K>
where
    K: Eq + Hash,
{
    /// Create a keyed limiter with bounded state and an idle-expiration policy.
    ///
    /// The underlying bucket starts full for each newly observed key.
    pub fn new(
        capacity: u32,
        refill_tokens: u32,
        refill_period: Duration,
        max_keys: usize,
        idle_timeout: Duration,
    ) -> Result<Self, KeyedConfigError> {
        if max_keys == 0 {
            return Err(KeyedConfigError::ZeroMaxKeys);
        }
        if idle_timeout.is_zero() {
            return Err(KeyedConfigError::ZeroIdleTimeout);
        }
        TokenBucket::validate_configuration(capacity, refill_tokens, refill_period)
            .map_err(KeyedConfigError::Bucket)?;

        Ok(Self {
            capacity,
            refill_tokens,
            refill_period,
            max_keys,
            idle_timeout,
            entries: Mutex::new(HashMap::new()),
        })
    }

    /// Attempt to consume one token for key using the current monotonic clock.
    pub fn try_acquire(&self, key: K) -> Result<bool, KeyedAcquireError> {
        self.try_acquire_at(key, Instant::now())
    }

    /// Attempt to consume one token for key at a supplied monotonic instant.
    pub fn try_acquire_at(
        &self,
        key: K,
        now: Instant,
    ) -> Result<bool, KeyedAcquireError> {
        self.try_acquire_n_at(key, 1, now)
    }

    /// Attempt an all-or-nothing weighted acquisition for key.
    ///
    /// A zero-token request succeeds without creating key state. A request
    /// larger than the configured per-key capacity is denied without creating
    /// key state. A successful acquisition refreshes the key's idle timer;
    /// a denied acquisition does not.
    pub fn try_acquire_n(
        &self,
        key: K,
        token_count: u32,
    ) -> Result<bool, KeyedAcquireError> {
        self.try_acquire_n_at(key, token_count, Instant::now())
    }

    /// Deterministic weighted acquisition at a supplied monotonic instant.
    pub fn try_acquire_n_at(
        &self,
        key: K,
        token_count: u32,
        now: Instant,
    ) -> Result<bool, KeyedAcquireError> {
        if token_count == 0 {
            return Ok(true);
        }
        if token_count > self.capacity {
            return Ok(false);
        }

        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.prune_locked(&mut entries, now);

        if let Some(entry) = entries.get_mut(&key) {
            let allowed = entry.bucket.try_acquire_n_at(token_count, now);
            if allowed && now > entry.last_success {
                entry.last_success = now;
            }
            return Ok(allowed);
        }

        if entries.len() >= self.max_keys {
            return Err(KeyedAcquireError::KeyCapacityReached);
        }

        let bucket = TokenBucket::with_start_at(
            self.capacity,
            self.refill_tokens,
            self.refill_period,
            now,
        );
        let allowed = bucket.try_acquire_n_at(token_count, now);
        entries.insert(
            key,
            KeyedEntry {
                bucket,
                last_success: now,
            },
        );
        Ok(allowed)
    }

    /// Remove keys that have been idle for at least idle_timeout.
    ///
    /// A backwards supplied timestamp does not expire entries.
    pub fn prune_expired_at(&self, now: Instant) -> usize {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.prune_locked(&mut entries, now)
    }

    fn prune_locked(&self, entries: &mut HashMap<K, KeyedEntry>, now: Instant) -> usize {
        let before = entries.len();
        entries.retain(|_, entry| match now.checked_duration_since(entry.last_success) {
            Some(idle) => idle < self.idle_timeout,
            None => true,
        });
        before - entries.len()
    }

    /// Return the number of currently retained keys without pruning them.
    pub fn tracked_keys(&self) -> usize {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }

    /// Prune expired entries and return the number of keys that remain.
    pub fn tracked_keys_at(&self, now: Instant) -> usize {
        self.prune_expired_at(now);
        self.tracked_keys()
    }

    /// Return the configured maximum number of retained keys.
    pub fn max_keys(&self) -> usize {
        self.max_keys
    }

    /// Return the configured idle timeout.
    pub fn idle_timeout(&self) -> Duration {
        self.idle_timeout
    }

    /// Return the per-key token capacity.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }
}
