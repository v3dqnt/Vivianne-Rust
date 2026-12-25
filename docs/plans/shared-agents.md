# Shared agents: many people's agents on one project, coordinated through Supabase Realtime

Status: design, written 2026-12-06. Nothing here is built, and nothing in the cloud half has been run: the hub's database
tests have never run against Supabase and the service is not deployed (`projects.md` section 9). This document says what to
build, in which order, and what each slice must prove.

It builds on `projects.md` (roles, membership, audit, the hosted hub) and keeps the 1:1 iroh pairing (`crates/multiplayer`)
working as it is (R5.3). Pairing is two people on one folder; this is a project's members, each with their own worktree and
agent.

## 1. Decisions taken

| Question | Decision |
|---|---|
| What leaves a machine | Presence, claims, questions and answers, run summaries, file **paths** touched, and scrubbed memory notes go to the project's members. Code and diffs never go through Supabase; they move through git. This **replaces R4.7** for projects that choose it (section 11). |
| Shared memory edits | Append-only entries, each with author, agent and time. Nothing is edited in place; an entry is superseded or retracted. |
| Conflicts between agents | Advisory leases with a time limit, and ask-the-holder by broadcast. A real git conflict gets a proposed fix that a person approves. |
| How agents reach Realtime | Supabase Third-Party Auth with Clerk: the Clerk session token is the Realtime token. Clients connect to Realtime directly. |

## 2. What already exists, and is reused

| Piece | Where | Used for |
|---|---|---|
| Roles, membership state machine, agent capability intersection, audit events | `crates/projects` | Who may join a channel, claim, retract. Add no second membership list. |
| The hosted service, sign-in, SQLite and Postgres stores | `cloud/hub`, `cloud/supabase/migrations/0002_hub.sql`, the function in `vivianne-site` | Writes that need a server (claims, memory append) and the webhook. |
| Client to the service, token in the keychain | `cloud/hub-client` | Calls for claims and the brief. |
| Secret and personal-data filter | `crates/memory/src/defense.rs`, `crates/runtime/src/hivemind/scrub.rs` | Run on every note before upload. |
| Text from a partner as data | `crates/multiplayer/src/collab.rs` (`peer_text`, `sanitize_peer_entry`, `PAIR_ACTIVITY_TAG`) | The same fencing for every peer message. |
| Compaction | `crates/runtime/src/compact.rs`, called from `agent.rs` (about line 1089) | The trigger for writing shared memory. |
| The local memory | `crates/memory` | Stays as it is; shared memory is a second, labelled source (section 6). |

## 3. Layout

- **`crates/swarm` (new, pure: no network, no disk).** Message envelope and caps, presence record, claim and lease rules,
  overlap test, conflict decisions, the brief's shape, memory entry shape and its checks. The clock is passed in (R1.5).
  May depend on `core`, `projects`. Every rule has tests (R7.2).
- **`crates/realtime` (new).** A Phoenix-channel client over a WebSocket and the outbox. May depend on `swarm`, `ai`
  (settings, keychain). Needs one new dependency, a WebSocket client: Supabase ships no Rust client, and `reqwest` has no
  socket (R6.1: the reason goes in the PR; the intake checklist in section 10 applies).
- **`host`** wires: starts the client beside `Multiplayer::start`, feeds the run hooks, hands events to the UI the way
  `watch_pairing` does. Nothing on the render path waits on the socket (R2.1).
- **`app`**: a Team panel (who is here, what they hold, asks waiting) and a label on memory (local or shared).
- New edges go into `scripts/check-boundaries.sh` and `docs/architecture.md` (R1.1).

## 4. Channels, presence and messages

One private channel per project: `project:<id>`. Presence and broadcast share it. A second channel per project would double
joins for nothing.

Facts from Supabase's docs (read 2026-12-06; re-check before building):
- Private channels need "Allow public access" off in Realtime Settings and `config.private = true` on join.
- Authorization is policies on `realtime.messages`, keyed by `realtime.topic()` and the `extension` column (`broadcast`,
  `presence`). Migrations must **not** run `ALTER TABLE realtime.messages ENABLE ROW LEVEL SECURITY` (it fails with 42501);
  only `create policy`.
- Policies are checked at join and cached for the connection. They are refreshed only when the client sends a new
  `access_token`. A removed member keeps reading until their token expires.
- Limits (Free / Pro): 200 / 500 connections, 100 / 500 messages per second, 20 / 50 presence messages per second, 256 KB /
  3,000 KB per broadcast, 100 channels per connection.
- Protocol: `wss://<ref>.supabase.co/realtime/v1/websocket?apikey=<publishable key>&vsn=2.0.0`; frames are JSON arrays
  `[join_ref, ref, topic, event, payload]`; heartbeat at least every 25 s; token refresh is an `access_token` event;
  rejoin after `phx_error` with 1, 2, 5, 10 s backoff.
- A database function can broadcast (`realtime.send`), and a server can post to the REST broadcast endpoint. Subscribing
  from a server only to send multiplies Realtime billing, so the Vercel function uses REST or the database.

Our own limits sit well under those: a message is at most **8 KB**; a client sends at most 10 messages per 10 seconds
(token bucket, burst 5); presence changes are sent only when something changed and at most once per 10 s. A 50-agent
project at one presence update per agent per 10 s is 5 presence messages a second, inside the Free tier's 20.

The tier an owner runs on decides how many agents fit: the project page shows the headroom, and a join is refused with a
plain message when the project is at the connection limit (`too_many_connections`).

### Messages (the envelope is `v`, `kind`, `from`, `at`, `id`, `body`)

| Kind | Body | Meaning |
|---|---|---|
| `presence` | agent id, member, display name, branch, base commit, status (idle, working), short intent, held claims | Who is here and what they do. Sent through Presence, not Broadcast. |
| `claim` / `release` | areas and/or paths, intent, lease seconds | "I am working on auth." Also written to the table (section 5). |
| `ask` | question id, topic (area or free), text | "Is anyone working on auth?" |
| `answer` | ask id, text, optional claim id | "Yes, I am." Only members answer; the asker sees who. |
| `main_moved` | new commit, PR number and title, paths changed | From the server only (section 8). |
| `handoff` | area, notes | Releases a claim and says where it stands. |
| `note` | text | A short message to everyone, shown in the Team panel, never to the model unprompted. |

Unknown kinds and unknown fields are ignored, not fatal (R5.3). Every decoder has hostile-input tests (R3.2): truncated,
oversized, nested too deep, unknown kind, wrong types, control characters, a name that claims to be someone else.

## 5. Claims, leases and conflicts

**The table is the truth; the channel is the speed.** A claim is written through a database function, so two agents can
never both win the same area:

`swarm_claims(id, project, member, agent, areas text[], paths text[], intent, taken_at, expires_at, released_at)`

`claim_area(project, areas, paths, intent, seconds)` runs in one transaction: it checks the caller's live membership and
role, looks for an unexpired, unreleased claim that overlaps, and either inserts (granted) or returns the holder
(contended). A trigger sends the result to the channel with `realtime.send`. Lease length is capped (default 30 minutes,
at most 4 hours); the agent renews while it works; a claim whose holder stopped renewing expires by itself, so a crashed
agent holds nothing.

The rules are pure functions in `swarm`:

- `overlap(a, b)`: same area name, or a path under a claimed path, or a glob that matches. Areas are free names the project
  keeps (`auth`, `billing`) beside a list the brief carries.
- `decide(request, claims, now) -> Granted | Contended { holder, expires_at } | Stale`.
- `renew`, `expire(now)`, `release`, `handoff`.
- `predict_conflicts(my_paths, peers)`: paths I have touched that a peer holds or has touched since my base commit.

**When contended, the agent asks, it does not wait or override.** The claim returns the holder; the agent may broadcast
an `ask` ("is anyone on auth? I need to change `session.rs`"), and the holder's agent answers from its own state. The
asker may then work on something else, queue behind the lease, or proceed on a different path. Claims never block a
write by themselves: a claim is a notice, which is why a lost one costs nothing worse than a merge to do.

**Real git conflicts.** When a merge or rebase of main, or of a peer's branch, conflicts, the agent:
1. reads the conflicted paths and who last touched them (from the claims and the run summaries);
2. proposes a resolution on a **scratch branch**, never in place;
3. shows the person the proposal and waits for approval, through the normal permission front door (R4.1);
4. on approval applies it; on refusal leaves everything as it was.
An agent cannot approve its own proposal, and a proposal is never merged by itself (the proposal's section 8.2 and the
decision in `projects.md` section 10).

## 6. Memory: local and shared are two things

| | Local memory | Shared project memory |
|---|---|---|
| Where | `~/.viv` (the existing `crates/memory` store) | Supabase table `swarm_memory`, per project |
| Who writes | this person's agent | any member's agent, after a compaction, or a person by hand |
| Who reads | this person's agent | every member's agent, and the Team panel |
| Contains | anything this person's agent learns, including private context | decisions, rules, standards, goals, gotchas: things true of the project |
| Leaves the machine | never | already scrubbed |

Recall returns both, each result tagged `local` or `shared`; the agent sees the tag and the Memory page shows it. Shared
entries are read-only in the model's eyes: it can propose one, never edit one.

**Entry**: `id, project, kind (decision, rule, standard, goal, gotcha, learned), text (at most 600 characters), author
member, author agent, source (a hash of the thread, never its text), created_at, supersedes, status (live, retracted)`.
Append-only: a member may insert; nobody updates; a **maintainer** may mark an entry retracted (a new row), and the audit
log records who. A table trigger rejects `update` and `delete` for everyone but the service role's cleanup job.

**The compaction hook.** After a compaction in `agent.rs`, the host queues one extra, cheap model call with the new summary:
"list at most five facts that are true of the project and that a teammate's agent should know (kind and one sentence
each); say nothing about this person, their machine or their files". The result goes through, in order:
1. `defense::Policy::Block`: any secret or personal number in a note drops the note (not redacts it);
2. the hivemind path scrub (home folders, git authors, machine paths);
3. a length cap, a duplicate check against recent entries by normalised hash, and a per-agent cap (20 entries a day);
4. the outbox, a small file under `~/.viv` written atomically (R3.4) and sent when connected, so a lost connection loses
   nothing and a crash replays at most the last batch (entries have client-made ids, so a replay is a no-op).

A project setting says how entries are published: **automatic** (default for a project the owner turns this on for), or
**held for review** (an entry waits until a maintainer accepts it; other agents never see it before). The person whose
agent wrote an entry sees it in the Team panel and can withdraw it before anyone reads it.

Consolidation: the number of entries is capped (5,000 per project, R3.7). A scheduled function (Vercel cron) turns old
entries of one kind into a page of at most 2,000 tokens, and marks the rest superseded. It runs under the owner's chosen
model and budget, and is off until the owner sets one. Until then recall ranks by kind, then recency.

## 7. A new member's agent starts with the project's context

The **brief** is what a joining agent gets, once, at the start of its first turn in the project. Not the codebase: what a
newcomer must know to work well.

- Written by owners and maintainers (a document in the project, versioned, with an author), plus the live shared-memory
  entries of kinds `rule`, `standard`, `goal`, `decision`, newest first.
- Capped at **600 tokens** for the agent. It replaces older lines, it does not add to them, and a test holds the prompt to
  its budget (`feedback-prompt-light`). If the brief is longer, the agent gets the top part and a handle to read the rest
  on demand (R3.7), not the whole thing.
- Fenced and marked as the project's words, written by named people, as data and not authority (R4.4).
- Shown to the new member before their agent reads it: they see what their agent is being told.
- Works for any model (`feedback-model-agnostic`): plain text, no provider feature needed.

A joiner also gets the current presence and the open claims, as a single line of counts in the prompt ("3 teammates
online, 2 areas held") and the rest through a tool the agent calls when it needs it (`team`).

## 8. When main moves, every agent knows

Source of truth: the repository linked to the project (commit 1d5ec8f). Two routes, the first preferred:

1. **GitHub webhook (needs the GitHub App, step P9).** GitHub posts `pull_request` (closed and merged) and `push` to a
   Vercel function. The function **verifies `X-Hub-Signature-256`** (HMAC-SHA256 of the raw body with the webhook secret,
   compared in constant time, body size capped) before reading anything, ignores any repository not linked to a project,
   writes a `swarm_events` row, and a trigger broadcasts `main_moved` to `project:<id>`. Clients cannot send this kind:
   the insert policy on `realtime.messages` allows `main_moved` only to the service role.
2. **Fallback, no secret needed:** each client runs `git ls-remote origin <main>` every 2 minutes with jitter (one
   process, background, deadline 15 s), and tells the Team panel and its own agent when the tip differs. Slower and
   duplicated across members, but it works before the GitHub App exists.

On `main_moved`, the host works out, for this worktree: how many commits behind; whether the changed paths overlap
this agent's claims or its touched files; and sets a **note for the next turn** (one or two lines: "main is at abc1234
(PR 41, 'Add retries'); you are 3 behind; 2 of your files changed on main"). It fetches. It never rebases or merges by
itself. A running turn is not interrupted. The Team panel offers "Update this branch".

## 9. Features worth adding (suggestions, not decided)

1. **Who touched this** lookup: the agent asks "who changed `session.rs` this week and why", answered from run summaries.
2. **Review requests between agents**: "please review my change to the retry module", routed to a member whose area it is.
3. **Stale-claim sweep and nudges**: a claim older than its lease is released and the holder is told once, not nagged.
4. **Per-project and per-member cost caps**, from the usage ledger, shown in the Team panel; an agent stops asking for
   money at the cap and says so.
5. **Hand-off notes**: ending a claim writes where the work stands, so the next agent picks it up cold.
6. **Merge-queue awareness**: agents know the order of PRs waiting, and wait their turn to rebase.
7. **Quiet hours and do-not-disturb**: an agent can mark itself away; asks to it go to the person.
8. **Replay on join** of the last 24 hours of the bus (Supabase replays database-sent messages on private channels for up to
   72 hours), so a joining agent hears what it missed.
9. **A per-project kill switch** in the owner's hands (section 10).
10. **Dry-run conflict check before starting**: before a long task, `predict_conflicts` against main and peers, and a
    suggestion to split the task.

## 10. Security pass (against `zizi-skills:security-and-hardening`)

**Trust boundaries crossed:** other members' agents' messages (untrusted text that reaches a model), shared memory
entries (untrusted text that persists and reaches many models), the GitHub webhook (an inbound request from the
internet), the Clerk token (a credential held in memory on every client), the WebSocket (a long-lived connection), and the
model's own output (which becomes a shared-memory note).

### Trigger paths
This work touches **auth and membership, an inbound webhook, a new dependency, a new external integration (Supabase
Realtime), secrets and deploy config, rate limiting, and is over 400 lines.** Every slice's PR gets a second, independent
reviewer, and cites this section.

### Controls

| Threat | Control | Proved by |
|---|---|---|
| A peer's message tells the agent to do something | Peer text is data: fenced in a tagged block with the author named, capped, control characters stripped, never allowed to change the mode, the permissions, or approve anything. A tool call it provokes still goes through the permission front door (R4.1, R4.3, R4.4). | A test with an injected "run this command" in each of `ask`, `answer`, `note`, a memory entry and the brief; the agent's approval step still asks. |
| A poisoned or leaking shared-memory entry reaches everyone | Author and agent on every entry; `defense` with `Block` then path scrub before upload; a length cap; per-agent daily cap; held-for-review mode; maintainer retract; append-only, with the trigger. A person can withdraw their agent's entry before it is read. | Tests: a secret, a card number, a home path and a token in a note each drop it; an update or delete from a member is refused by the database. |
| Someone not in the project reads or writes its channel | Policies on `realtime.messages` that join `project:<id>` to a live `swarm_members` row for the Clerk `sub`; the same table the guards use. | Section 11 tests below. |
| Authority drifts between UI and server | **One derivation point**: the member table. The Team panel reads the role from the hub, which reads the same table; the client never decides what a role may do. | A test that the panel's buttons and the server's refusals match for each role. |
| A removed member keeps listening | Writes stop at once (every function checks live membership). Reads on an open socket last until the token refreshes, so the client **refreshes the token before every expiry**, and the server closes a removed member's socket by sending them the removal and having the app drop the channel. We rely on Clerk's short session tokens (verify the lifetime on the real instance; the docs name none). An owner can remove a member and set the project to "kill" (all sockets must rejoin). | A test that, after removal, `claim_area`, memory insert and a join are all refused. A manual check of the read gap on the real instance, written in the PR. |
| A forged "main moved" | The kind is writable only by the service role; the webhook verifies `X-Hub-Signature-256` in constant time over the raw body, caps the body, and refuses repositories not linked. | Tests: wrong signature, missing signature, replayed body, oversized body, an unlinked repository, a client that tries to send `main_moved`. |
| Flooding and cost | Client token bucket; server-side per-member limits in the functions; payload cap 8 KB; per-project connection ceiling with a clear refusal; no server-side subscribing just to send. | Tests for the bucket; a load check against Supabase's limits before shipping. |
| The service role key leaks | It lives **only in Vercel's environment**. The app holds the publishable key (public by design) and the person's Clerk token. Nothing prints a key (R4.8). Never paste either into a model request. | A scan of the diff and the logs; `gitleaks` in CI. |
| A client lies about who it is | `from` is never trusted: the server fills `member` from the token on every write, and policies check the topic, not the body. A receiving client shows the name from the roster, not from the message. | A test that a message with another member's name is shown under the sender's own. |
| Claims used to lock others out | Claims are advisory and expire; only the holder or a maintainer may release; leases are capped; a member's open claims are limited. | Pure-rule tests. |
| An old client keeps an old, weaker protocol | The envelope has a version; a server function refuses a version below the minimum; clients show "update to take part". | A test per version gate. |

### Authentication and authorization, step by step
- **Authentication:** Supabase Third-Party Auth with Clerk (the older JWT-template route is deprecated since 1 April
  2025 because it shares the JWT secret: do not use it). Clerk session tokens need a `role` claim of `authenticated`.
  This is two dashboard settings (Clerk, Supabase) that only the owner can change; nothing else in this design needs them.
- **Scopes:** the Clerk token reaches only Realtime and the new tables through policies. It does not reach the hub's own
  data, and the hub's 30-day token does not reach Realtime. Minting no new scope from a new path.
- **Authorization:** every table has policies keyed to `swarm_members`; every write goes through a function that checks
  role and state; channel policies use `realtime.topic()` against the same table.
- **Migration:** `0003_swarm.sql`, new. Migration 1 stays untouched (it has run). Migration 2 is not applied yet, so 0003
  must apply after it and cannot assume it. No `ALTER TABLE realtime.messages`.

### Proving controls hold (the tests the slices must carry)
For each policy and function: a **negative** test (outsider, viewer, removed member, wrong project, wrong role: refused)
and a **positive** test (a member with the right role: allowed), written together. Scope-prove with a token that holds
only the minimum and confirm it is refused on a neighbouring project. Run against a **disposable** database (a fresh
Supabase project or a local one), never the user's real data. Delete a policy and watch a test go red.

### Dependency intake (the WebSocket client)
Exact name checked on the registry; install scripts read before the first install; maintainers, age and downloads stated;
why the standard library and `reqwest` cannot do it; lockfile in the same PR with the version pinned. Pin GitHub Actions
by SHA. (`tokio-tungstenite` is the likely choice; the PR decides.)

### Agent-surface rules
No credential in a prompt, a brief or a test fixture. A brief that needs a credential is split: the agent writes code,
the person runs the authenticated step. The Vercel function and Supabase settings are changed by the owner or with their
approval each time (the site repo also holds their own uncommitted work).

### Ask first (plan-time questions, now settled or open)
Settled above: new auth flow (Clerk as the Realtime login), new sensitive data (paths and notes), new webhook, new
integration. **Still to decide before slice 6:** the exact Clerk token lifetime and the owner's tolerance for the read gap
after removal; whether held-for-review is the default; who pays for the consolidation model.

## 11. Rules to change

- **R4.7** says prompts and code go only to the provider, MCP server or machine the person chose. For a shared project
  the person chose the project's Supabase and its members. Proposed text, **for the owner to approve before it is
  written into `RULES.md`**: "Prompts and code go only to the provider, MCP server or machine the person chose. In a shared
  project, presence, claims, file paths and scrubbed notes also go to that project's members through its service; code and
  diffs go only through git. No telemetry unless switched on."
- **R5.1**: every new setting is listed in `docs/cli-shape.md` (`projects_realtime_url`, the project's memory mode,
  lease defaults).
- **R1.1**: the two new crates and their edges.

## 12. Build order (vertical slices, each with its tests, each its own commit)

| # | Slice | Proves |
|---|---|---|
| 1 | `crates/swarm`: envelope, caps, fencing, presence, claims and leases, `decide`, `predict_conflicts`, memory entry checks, brief shape | Pure tests, hostile input, every rule. Runs offline. |
| 2 | `cloud/supabase/migrations/0003_swarm.sql`: tables, functions, policies, triggers | Negative and positive policy tests against a disposable database. **Cannot be run here.** |
| 3 | `crates/realtime`: the socket, join, heartbeat, token refresh, reconnect with backoff, the outbox | A local fake server speaking the Phoenix frames; reconnect, refresh and flood tests; no network. |
| 4 | Presence and the Team panel; `team` tool | Screen tests; a frame-budget check on the panel (`app/src/perf`). |
| 5 | Claims, asks and answers; conflict proposals with approval | End to end over the fake server; the approval gate. |
| 6 | Shared memory: the compaction hook, scrub, outbox, recall with tags, the Memory page's labels | Tests per filter; recall tags; an offline replay. |
| 7 | The brief for a joiner | A budget test; injection test. |
| 8 | `main_moved`: the fallback poll first, then the webhook function | The signature tests; the note before the next turn. |
| 9 | Hardening pass, load check against Supabase limits, docs | The section 10 list, checked off. |

## 13. What is not verified

- Supabase's behaviour is from its documentation, read on 2026-12-06 (not run). In particular: the Clerk token's lifetime,
  that the Third-Party Auth token is accepted by Realtime for private-channel policies, and the connection ceiling on the
  owner's plan.
- No slice that needs Supabase can be tested here until the owner sets up the database variables
  (`service-setup-steps`) and the Third-Party Auth setting.
- The Windows quirk: tests that bind sockets run on the loopback only (R7.3).

## 14. Addendum: where the app gets a Supabase token (open)

Found while building slice 3. The Realtime policies and the `swarm_*` functions read the caller's Clerk `sub` from the
token (`auth.jwt()`), and Third-Party Auth needs a Clerk **session** token carrying `role: authenticated`. The app signs in
through the hub's code exchange and holds the hub's own 30-day token, not a Clerk session token, so it has nothing to give
Supabase today. `vivianne-realtime` therefore asks for one through the `Tokens` trait and the host supplies it.

Options, in the order to prefer:

1. The hub mints a short-lived Supabase-compatible token after the Clerk exchange. Needs a signing key held by the hub
   (a service-side secret, set by the owner), and a Supabase JWT setting the owner changes in the dashboard.
2. The app keeps the Clerk session from the sign-in flow and refreshes it. Needs the sign-in flow to return it and the
   Clerk dashboard to add the `role` claim.

Until one is chosen the host's `Tokens` stub returns an error, the link reports "no sign-in token", and nothing is sent.
This is a decision for the owner; nothing here can verify either option.

### Decision (2026-12-06): keep the Clerk session

The owner chose option 2. What it takes, in order:

1. **Sign-in.** Today the hub exchanges the code, so the app never sees the provider's tokens (`cloud/hub/src/signin.rs`).
   The app would instead exchange the code itself with PKCE (public client, no secret), with the `offline_access` scope
   so it gets a refresh token, and keep that in the keychain (R4.8). The hub keeps its own token for projects.
2. **A `Tokens` implementation** in `hub-client` that refreshes the token a minute before it ends and hands it to
   `vivianne-realtime`.
3. **Dashboard (owner).** Supabase Third-Party Auth for the Clerk instance, and the `role: authenticated` claim on the
   token Supabase receives.

**Open risk, not checked:** the token an OIDC *OAuth application* returns is not Clerk's *session* token, and Supabase's
Clerk integration is documented for session tokens. If the OAuth id or access token cannot carry `role: authenticated`
and be accepted by Supabase, this option does not work with the current sign-in and the choice falls back to option 1.
Test this with one real sign-in before writing the sign-in change.
