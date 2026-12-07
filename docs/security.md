# Security and deployment considerations

ratelimit-rs provides local admission-control primitives. It is not a complete abuse-prevention system and should be deployed with the following limits in mind.

## Process-local enforcement

Each limiter instance stores state in process memory. Multiple instances, containers, or replicas do not coordinate. A client can receive a separate allowance from each process unless requests are consistently routed or a shared enforcement layer is used.

For a global quota, use an appropriate shared atomic store or enforce the quota at a gateway. Do not treat a successful local acquisition as proof that a distributed quota remains available.

## Key selection

Keys are opaque values supplied by the application. Prefer a stable, authenticated tenant or client identifier. Do not use raw API keys, bearer tokens, cookies, passwords, or other secrets as keys when a non-secret identifier is available.

Do not log raw keys. If diagnostics need correlation, log an application-generated pseudonymous identifier.

## Bounded state

KeyedTokenBucket requires an explicit max_keys and idle_timeout. The table never grows beyond max_keys. When the table is full and no entry has expired, a new key returns KeyCapacityReached. Applications should handle this result deliberately rather than silently bypassing the limiter.

Only successful acquisitions refresh idle time. Denied traffic does not keep entries resident indefinitely. After an entry expires, a later request creates a fresh full bucket; choose the timeout with this reset behavior in mind.

## Retry estimates

Retry-after values are advisory. They do not reserve tokens, do not guarantee that a later request will be admitted, and are local to the limiter instance that produced them. Another caller may consume the available tokens first.

## Synchronization

The current keyed implementation uses one mutex for key lookup, cleanup, and per-key admission. This is simple and safe but serializes different keys. Do not assume lock-free behavior or a specific throughput.

## Operational guidance

Monitor key-capacity errors and rejected requests at the application layer. Size max_keys for expected concurrent identities, and choose idle_timeout to balance memory use against the documented fresh-bucket behavior after expiry.
