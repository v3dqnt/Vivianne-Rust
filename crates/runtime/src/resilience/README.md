# runtime/src/resilience

Keeping a run alive through failures, as pure decisions: how a failure is classified, the retry policy and backoff, and the chain of fallback models. No I/O and no clock (R1.5).

- `scenario.rs`: the kinds of failure a person can set a rule for (overloaded, connection lost, timeout, no connection, quota, key), and each rule: tries, first wait, then stop, the fallbacks, or models of its own. `Failure::scenario` says which kind a failure is.
