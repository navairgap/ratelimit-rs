# Operational guidance

## Choosing token settings

Choose capacity for the maximum burst you intend to admit and refill_tokens/refill_period for the sustained average rate. The bucket begins full. Weighted acquisition is useful when different operations should consume different amounts from the same budget.

## Choosing keyed state bounds

max_keys is a hard upper bound on the number of in-memory client entries. Estimate the number of concurrently active identities and leave headroom for normal churn. KeyedTokenBucket returns KeyCapacityReached when no expired entry can be removed; decide at the application boundary whether that should become a temporary failure or a stricter denial.

idle_timeout is measured from the last successful acquisition. Rejected calls do not refresh it. Once a key expires, a later request receives a fresh full bucket. A shorter timeout saves memory but can reset allowances sooner.

## Multiple instances

Each process has independent state. Load balancing across multiple replicas can multiply the effective allowance. Use sticky routing only when that is an acceptable trade-off; it is not a substitute for a shared global limiter. For globally enforced quotas, use a shared atomic backend or an upstream gateway.

## Observability

Record accepted and denied requests, keyed state-cap errors, and current retained-key counts at the application layer. Avoid putting raw credentials or secret client keys into logs or metric labels.
