# vivianne-metering

What a model call costs and whether a person's plan can pay for it. The plan is `docs/plans/subscriptions.md`. No UI, network, disk or clock: `now` is always passed in, and it is the server's.

- **May depend on** (R1.1): nothing in the workspace.
- **State it owns** (R1.6): none. The rules and the shapes of the records; the hub stores them (a migration comes with its first endpoint).
- **Money** is whole micro-paise (`Money`): a token count times a price per million tokens is exact, so nothing is rounded until a meter shows it.
- **Prices** are dated versions per model; a model with no price may not be called (the table is the allowlist).
- **The ledger** holds the most a call can cost before it runs, charges what the provider reports after, and refuses without changing anything. The same request id is one hold and one charge. A call that reached the provider and never reported is charged in full when its hold expires.
- **Not here:** plan prices and allowances (they come from the plan table, not from code), payment, the gateway, storage.
- **Check it:** `cargo test -p vivianne-metering` and `cargo clippy -p vivianne-metering --all-targets`.
