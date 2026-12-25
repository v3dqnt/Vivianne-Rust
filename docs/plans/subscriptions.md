# Plan: cloud model access and subscriptions

Source: `Vivianne_Infrastructure_and_Subscription_Plan.md` (15 December 2026), reviewed against this repository. Its central rule stays: **sell a bounded amount of useful work, not an unlimited amount of tokens.** This file records where the plan disagrees with what already exists, the edge cases it leaves open, and the order to build in.

## Where the plan disagrees with this repository

| # | The plan says | This repository | Change |
| --- | --- | --- | --- |
| 1 | Use Supabase Auth "if it fits" | Sign-in is **Clerk**; the hub signs its own short Supabase token (`cloud/hub`, `docs/plans/projects.md` section 8). Migration 1's accounts are unused. | Key every row by the Clerk user id the hub already trusts. Do not add Supabase Auth. |
| 2 | One small Rust API on Railway or Render | The hub is already a Rust function on the website's host (Vercel), with Postgres on Supabase. | No new host for the ledger, entitlements or the dashboard: they are hub endpoints. A **streaming model gateway** is the one piece that may not fit a short-lived function (long answers, open connections). Decide it with a measured test, not now. Whether Vercel runs the hub's Rust function is itself unverified. |
| 3 | Rate-limit abuse; per-user concurrency | The hub's request limits are counted **in memory per running instance** (`cloud/hub/README.md`). On serverless they do not add up. | Spend limits (monthly, daily, global, concurrency) live in Postgres and are checked in the same statement that reserves. In-memory limits stay as a cheap first filter only. |
| 4 | Meter every cloud model request | The agent loop runs on the person's computer. Most calls never touch a server: their own keys, local models, and coding agents they pay for themselves (Claude, Codex over ACP). | Only calls routed through Vivianne's gateway are metered. **Never resell a person's own ACP subscription**, and never route their own keys through the gateway. Cloud models appear as one more provider ("Vivianne") that takes an OpenAI-style request, so the app needs no new loop. |
| 5 | Cloudflare R2 for snapshots and attachments | Pictures already use Supabase Storage buckets (`profiles`, `project-media`). | Defer R2. A second storage system is a second bill and a second set of access rules, for no feature yet. The plan itself warns against this. |
| 6 | Budget "per request" and "per task" | The ledger needs a task to hang calls on, and the app (not the server) knows where a task ends. | Add `task_id` to a reservation when the gateway exists: a cap on calls and cost per task is then one more refusal. Not built yet (open item below). |

## Edge cases the plan leaves open, and what is now decided

Built and tested in `crates/metering` (`ledger_tests.rs`):

- **Two calls at once, one balance.** A call reserves the most it can cost before it runs; a second call sees the first one's hold. The server's SQL must do the same in one statement. Tested: the third of three parallel holds is refused.
- **A refusal changes nothing.** No half-written hold, no counter moved. The same request id may be retried.
- **Retries.** The same request id is one hold and one charge, settled or not. A retry after the call finished is refused as already done.
- **Crash or disconnect after the provider was called.** The plan says "reconcile usage"; the rule is: once `start` is recorded, an expired hold is charged **in full**. Before `start`, it is free. This closes the trick of opening a stream and dropping it to get free output. The gateway must still read the provider's reported usage on a dropped stream so the common case settles exactly.
- **Provider runs past its output cap.** Charged what it cost, recorded as an `overrun`, so the next reserve sees the real balance.
- **Price changes mid-call.** A call is priced when it was held. Prices are dated versions; a model with no price may not be called (the table is the allowlist; the client never names a provider model).
- **Money.** Whole micro-paise, so a token count times paise per million tokens is exact and a sum never drifts. Dollars are converted once, when a price version is created, with the exchange-rate buffer in that conversion. Overflow is a refusal, never a wrap.
- **Billing period.** The server's clock only. A paid plan's period comes from the payment provider; a person with none (the free tier) gets the UTC calendar month. A hold in a period that has ended is refused.
- **Kill switch.** Stops new holds; calls already started settle normally.
- **Global daily ceiling.** Checked in the same step as the person's own limits, so many free accounts together still cannot exceed it.

Decided here, not yet built:

- **Plan change mid-period.** An upgrade takes effect at once, and the new allowance replaces the old one for the rest of the period (spent money stays spent). A downgrade takes effect at the next period. A refund does not claw back usage already consumed.
- **Allowance already overspent after a downgrade or an overrun.** The meter shows zero, never negative; new holds are refused.
- **Free-tier farming.** Free allowance is small, sign-in is Clerk with GitHub, and the global ceiling bounds the worst case. Nothing more until beta data shows abuse.
- **Over-reserving.** A hold uses a deliberately high input estimate, which locks allowance while a call runs. `max_open` bounds how much one person can lock at once. Tune the estimate from beta usage.
- **Kill-switch lag.** The flag is read from the database on each reserve, cached for seconds at most.
- **Payments.** The webhook-once pattern already exists (`cloud/supabase/migrations/0004_webhook_once.sql`); reuse it. Subscription and payment setup is for an adult and qualified professionals, as the plan says. **Nothing here takes or moves money.**

## Open items (need your decision or a disposable database)

1. **The SQL.** Tables for usage events, price versions, entitlements, holds, and one atomic reserve function: migration `0012`. A migration cannot be edited after it has run, and none of this repository's database tests can run here, so it waits for a throwaway Supabase branch to test against.
2. **Hub endpoints**: reserve, settle, remaining, and an admin read for the dashboard. They use `crates/metering`; the hub gains one dependency edge (`hub` to `metering`), added with the first endpoint.
3. **The gateway**: streaming proxy, the model allowlist and its price table, provider keys in the server's environment only. Where it runs depends on measured limits (row 2 above).
4. **`task_id` and per-task caps** (row 6).
5. **The meter in the app**: remaining allowance, warning before the limit, a clear stop at the limit with no silent downgrade to another model.
6. **Provider terms**: whether each provider's terms allow reselling access in a paid product (the plan flags it; the answer is outside code).
7. **Privacy**: the gateway sees every prompt. Default is metadata only, no prompt or answer text kept; a privacy notice and India's data-protection law are for an adult and a professional to review before any paid launch.

## Order

0. Done: the cloud side moved to `cloud/`; `crates/metering` built and tested.
1. A throwaway database, then migration `0012` and the atomic reserve, tested against it.
2. Hub endpoints, with metering recorded but **no charging** (the plan's "metering before monetisation").
3. A gateway behind the kill switch and a low global ceiling; one economy model; a closed beta.
4. Read the cost distribution, then set plan prices. No price is written in code before that.
