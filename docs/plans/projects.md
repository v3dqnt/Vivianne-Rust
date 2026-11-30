# Projects: Phase 0 (groundwork)

The owner's proposal "Vivianne Public Projects & Collaborative Agent Development" (sections cited as §n) is the roadmap;
all its phases are intended. The proposal itself is `public-projects-proposal.md`. This file is its Phase 0: how it maps onto this repository, the vocabulary and state
machines, the threat model, and what must be decided before the later steps.

## 1. What exists and what does not

| The plan needs | Vivianne has | Gap |
|---|---|---|
| A person identity (§4, §10) | `multiplayer/src/identity.rs`: a key that authenticates a **machine** | No user accounts, sign-in or provider identity links. |
| A backend that authorizes every request (§4.2) | `crates/hub` (`viv-hub`), added with this work; `crates/remote` serves a person's own machines | Not deployed. One SQLite database, no outbox, no webhooks. |
| Projects (§3) | A folder. `multiplayer::state::Projects`/`Paired` calls a folder paired with one partner a "project" | The new `projects::Project` is a different thing; the pairing keeps its name and is untouched. |
| Tasks, threads (§9) | Saved threads (`runtime::store`) | Threads have no owner or visibility. |
| Isolated workspaces (§7) | `tools/src/git` finds and switches worktrees; `tools::workdir` keeps tools inside a folder | No workspace per run. No OS sandbox: `tools/src/code/sandbox.rs` strips credential variables and refuses a short list of destructive commands, and says itself it is not a jail. **§7.2 is not met.** |
| Repository integration (§6) | `tools/src/git/github.rs`: REST calls with the person's token (Settings, environment or `gh auth token`) | No GitHub App, installation tokens or webhooks. |
| Secrets (§7.2) | Model credentials in `ai` (file-backed store); credential variables are withheld from shells | No project secrets or secret references. |
| Permissions (§4) | `core::Mode` (Ask, Auto, Plan) and the tool lists | Governs one person's agent, not roles between people. |
| Audit (§10) | `projects::audit`, kept append-only by `hub` | Covers membership and project changes, not yet agent runs or repository actions. |

## 2. Resource hierarchy and permissions

`Project` contains repository connections, tasks and threads, agent runs, workspaces, change sets, artifacts and secret
references. Every permission is evaluated against a project and then the resource's own visibility. The vocabulary and
the role table live in one place, `crates/projects/src/permission.rs` (R1.6); anything not granted is denied.

An agent run is not its initiator: its permissions are the intersection of the human's, the project policy, the task
scope, the run grant and the platform limits (§4.4), and `core::Mode` still applies on top (R4.1, R4.3).

## 3. State machines

Defined as pure transitions with the clock passed in (R1.5, R7.2), each with tests:

- Project: `draft` to `active` to `archived`/`suspended`, then `deletion_pending` to `deleted` (§3.1).
- Join request: `pending` to `approved`/`rejected`/`withdrawn`/`expired`/`cancelled`, guarded by a state version (§5.1).
- Membership: `invited`, `active`, `suspended`, `removed` (§5.2).
- Repository access: the states of §5.3, separate from membership.
- Visibility is per resource; threads and agent traces are private by default (§3.2).

## 4. Threat model (summary of §13 against this repository)

| Threat | Control | Where |
|---|---|---|
| Acting on another project by changing an id | Every operation loads the actor's membership of that project and checks a named permission | `projects::service` |
| Self-escalation, removing the last owner, racing approvals | Rules in the role and membership machines; state versions | `projects::membership`, `join` |
| A removed member's queued run still acting | Re-authorize at start and before each side effect (§7.3) | `projects::agent` |
| Secrets in audit records | Redaction when the event is made | `projects::audit` |
| Prompt injection from repository text | Text is data, never authority (R4.4); policy comes only from the project record | everywhere |
| Malicious code run by a repository script | Needs a real sandbox. **Not available; block Phase 3 execution of untrusted setup until it is.** | open |

## 5. Audit event

Actor (person, agent run or system), action, project, resource, time, correlation id, policy version, and a small
metadata map with secret-looking keys and values removed. Appended, never edited by project members.

## 6. Repository provider

`RepositoryProvider` (§6.1) is the boundary; project, membership and task code never names GitHub. Adapters state
their capabilities explicitly. First adapter later: a GitHub App with least privilege. Expected permissions, to be
confirmed against GitHub's documentation when built: repository `metadata` read, `contents` and `pull requests` write,
`checks` read, and `administration` write only if collaborator invitations are synchronized.

## 7. Migration and rollback

The project record is at format 3 (2: a listing gained `about`; 3: the record gained `repository`) and the hub
database at its own version 3; an older database is upgraded as it opens, and an older `viv-hub` then refuses it. A
project record carries a `format` number, and the rules refuse to rewrite one above their own (R3.5). A `viv-hub` built
before that check would drop `repository` on a rewrite; none is deployed. Removing the feature is removing the crate and its files.

## 8. Where state lives

**Decided: a hosted Vivianne service** holds project state and enforces permissions. `crates/projects` has the rules;
`crates/hub` (`viv-hub`) stores them in SQLite and serves them over HTTP. It runs locally and is **not deployed**:
running it somewhere needs a host, TLS in front, backups, and a database that survives more than one node if it grows.

**Decided: people sign in with Clerk** (GitHub as the button there). `viv-hub` is given the Clerk issuer and an OAuth
client id; the app does the browser sign-in with PKCE, the hub exchanges the code and asks Clerk who it is, then issues
its own 30-day token. Nothing from Clerk is kept, so a person suspended in Clerk keeps their hub token until it expires
(`viv-hub token revoke` ends it now). Their user id is Clerk's (`user_...`), which is what member lists show until names
are stored. Supabase Auth is not used; its `profiles` table waits for a use.

## 9. Phases and status

| Phase | Status |
|---|---|
| 0 Groundwork | This document. |
| 1 Identity and membership | Rules, SQLite storage, token sessions and the HTTP API for create, editing a listing, visibility, lifecycle, directory with search, join request/withdraw/decide, invite/accept, roles, suspend/remove/leave/block, ownership transfer and audit. A client (`crates/hub-client`) and the app's Explore page (browse, ask to join, accept an invitation). Browser sign-in through Clerk works (tried against a development instance). Not built: `viv project`, creating and managing projects in the app, reports, rate limits, platform suspension, notifications, deployment. Exit criteria are therefore **not** met. |
| 2 GitHub connection and sync | Not started (sync state machine only). |
| 3 Agent contribution | Not started (permission intersection only); needs a sandbox. |
| 4 Collaboration depth | Not started. |
| 5 Native hosting | Not started. |
| 6 Continuous sync research | Not started. |

## 10. Build plan (written 2026-11-29)

What is built next, in order. Each step is its own commit with tests; the app screens are checked by a person.

| # | Step | Proposal | Needs from the owner |
|---|---|---|---|
| P1 (done) | A listing says what a project is: description, category, tags, contribution guidance; editing them; the directory searches and filters; a person reads their own projects, invitations, requests and role | 2.1, 2.2, 3.1 | nothing |
| P2 (done) | A client for `viv-hub` and where its address and the person's token are kept | 11 | nothing (a token issued by `viv-hub token issue`) |
| P3 (done, unseen) | The app's **Explore** page: the public directory with search and category, a project's page, ask to join, withdraw | 2.2, Phase 1 | nothing |
| P4 | The app's own projects: create and edit, join requests and invitations, members and roles, leave, transfer, archive and restore, the audit trail | 2.3, 2.5, 4, 5 | nothing |
| P5 | `viv project` | Phase 1 | nothing |
| P6 | Rate limits, reports, blocking a person, platform suspension | 13, Phase 1 | who handles reports |
| P7 (done; tried by the owner against a Clerk development instance on 2026-11-29) | Sign-in through Clerk: the browser flow, the hub's `/v1/sign-in` | 4.2 | the Clerk Frontend API URL and an OAuth client id |
| P8 | `viv-hub` deployed with TLS and backups | section 8 | a host |
| P9 | GitHub App: repository connection, access sync, webhooks, reconciliation | Phase 2 | an app registered under the owner's account |
| P10 | Tasks, agent runs, isolated workspaces, change review | Phase 3 | a real sandbox first (threat model, section 4) |
| P11 | Shared context, thread sharing, task dependencies, review comments | Phase 4 | after P10 |
| P12 | Native Git hosting; continuous sync research | Phases 5, 6 | after use shows the need |

Decisions the proposal (section 18) asks for, taken as written unless the owner says otherwise: one repository per
project; Vivianne membership is separate from GitHub access; agent changes are proposals, never merged by themselves;
threads private by default; one workspace per run.
