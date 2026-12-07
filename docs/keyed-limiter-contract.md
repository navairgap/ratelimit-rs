# Keyed token bucket contract

The keyed limiter stores one token bucket for each observed key. It is intended for bounded, in-process client or tenant quotas.

## Configuration

- The per-key token bucket configuration follows the token bucket contract.
- max_keys must be positive and is a hard upper bound on retained entries.
- idle_timeout must be positive and is measured with the same monotonic time source.
- The limiter returns a typed error when a new key arrives at the state cap and no expired key can be removed.

## Admission and identity

Keys are opaque values that implement Eq and Hash. Equality and hashing determine whether requests share a bucket. Applications must normalize identities before calling the limiter if case folding or canonicalization is required.

A new key receives a full bucket. A successful acquisition updates that key's last-success time. A denied request does not update it, so rejected traffic cannot keep arbitrary identifiers resident forever. A key expires once the idle interval since its last successful acquisition reaches idle_timeout.

## Eviction and memory bound

Before each new-key insertion, expired entries are removed. Active entries are never evicted just to admit a new key. If the table remains full, the new-key request returns KeyCapacityReached. This is an explicit availability trade-off: choose max_keys and idle_timeout based on expected traffic and memory limits.

The map and per-key operation share one mutex. This provides simple atomic behavior but serializes calls for different keys. No throughput or lock-free guarantee is made.

## Scope

Entries exist only in process memory. Restarts clear them, and separate replicas maintain independent limits. This type is not a distributed quota store. A key eviction also discards that key's prior balance; after a later request the key starts with a full bucket, as documented by the idle-expiration policy.

## Testing

Use explicit Instants to test before, at, and after the idle boundary. Test independent keys, the exact state cap, attempted insertion with all keys active, denied requests not refreshing idle time, and concurrent insertion races. Assert that the retained entry count never exceeds max_keys.
