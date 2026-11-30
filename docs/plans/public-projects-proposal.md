# Vivianne Public Projects & Collaborative Agent Development

> **Status:** Product and architecture proposal  
> **Scope:** Public/private projects, membership, GitHub-backed collaboration, multi-agent contribution, and a future self-hosted repository/synchronization layer.  
> **Implementation principle:** Build the first useful version around GitHub, but keep Vivianne's project, permission, agent, and repository-provider domains independent from GitHub.

---

## 0. Executive summary

Vivianne Projects should let people discover projects, request access, be approved by an owner or administrator, and contribute through their own Vivianne workspaces and agents. A project is more than a repository: it is a permission boundary, a shared context, a set of contributors, a collection of tasks and agent runs, and a collaboration history.

The initial release should use GitHub as the source of truth for Git objects, branches, commits, and remote collaboration. Vivianne should remain the source of truth for project identity, project membership, project roles, agent authorization, project policies, tasks, and audit history. On approval, Vivianne can synchronize the member's access to GitHub where the connected repository and GitHub organization permit it. The GitHub invitation may still require the recipient to accept it, so access must be represented as a multi-step state rather than assumed to be immediate.

The future direction is a native, self-hosted repository and collaboration service. It should preserve Git interoperability and could add a continuous change/event layer inspired by systems such as DeltaDB. Do not make the first release depend on Delta or attempt to reproduce its synchronization engine. Treat it as a technical reference and evaluate integration or licensing separately.

### Product promise

**A Vivianne Project is a persistent collaborative environment where people and their agents can build, review, and maintain software together.**

### Core architectural rule

Vivianne owns **who can do what, where, and why**. A repository provider owns **how code is stored, synchronized, and versioned**. Agent execution is a separate, explicitly authorized capability.

---

## 1. Goals, non-goals, and product boundaries

### 1.1 Goals

1. Let a user create a public or private project with a name, description, category, documentation, and optional connected repository.
2. Let people discover public projects and submit join requests.
3. Let project owners/admins approve, reject, revoke, suspend, and manage membership.
4. Synchronize approved membership to GitHub when configured and permitted, without making GitHub the authority for Vivianne membership.
5. Let contributors create tasks and run agents in isolated workspaces against the project's code.
6. Coordinate concurrent changes safely through branches/worktrees, review gates, and integration checks.
7. Preserve a complete, attributable audit trail of human actions, agent runs, repository changes, permission changes, and provider synchronization.
8. Keep the architecture ready for an optional GitHub provider and a future native repository provider.
9. Ensure public project discovery never accidentally makes private source code, secrets, threads, logs, or agent context public.

### 1.2 Non-goals for the first release

- Replacing Git or GitHub.
- Building a custom CRDT or real-time shared filesystem.
- Requiring every project to connect GitHub.
- Automatically merging agent changes into a protected branch.
- Sharing a contributor's personal agents, credentials, model subscriptions, or private threads with the project.
- Making all project conversations visible to every member by default.
- Giving an agent the same permissions as the human who started it without a separate policy check.
- Guaranteeing GitHub access merely because a Vivianne membership request was approved.
- Building public package hosting, CI runners, issue hosting, or a full developer social network in the MVP.

### 1.3 Product concepts that must remain distinct

| Concept | Meaning | Must not be confused with |
|---|---|---|
| Project visibility | Whether the project listing/details can be discovered | Repository visibility |
| Project membership | A user's relationship and role in Vivianne | GitHub repository membership |
| Repository access | Access granted by the connected storage provider | Permission to use all Vivianne project features |
| Agent authorization | What a particular agent/run may read or change | The owner's full permissions |
| Thread visibility | Who can read a conversation/task thread | Project membership |
| Change integration | Moving reviewed work into a target branch | A successful local edit or commit |

**Critical rule:** A public Vivianne project does not imply that its repository, linked discussions, agent traces, secrets, or attached files are public. These are separate visibility decisions.

---

## 2. User journeys

### 2.1 Create a project

1. User creates a project and chooses visibility: `public` or `private`.
2. User sets a name, stable slug, summary, longer description, category/tags, and contribution guidance.
3. User chooses whether join requests are open, approval-only, invite-only, or closed.
4. User optionally connects a GitHub repository through an authorized GitHub App installation.
5. Vivianne verifies that the owner can administer the selected repository or that the installation has the required repository permissions.
6. The project is created with its creator as the sole owner.
7. Repository state is imported and checked for unsupported repository features, size limits, and existing policy conflicts.

A project can exist before a repository is connected. Do not block community setup on GitHub configuration.

### 2.2 Discover and request to join

1. A user visits the public project directory or a project link.
2. Public project details show what is intentionally public: description, maintainers, tags, contribution guidance, and high-level activity.
3. The user requests to join, optionally adding a short contribution note.
4. Vivianne checks eligibility, project status, existing membership, prior pending requests, rate limits, blocks, and project capacity.
5. The request is stored with a stable ID and an explicit state.
6. Owner/admins are notified; duplicate notifications are deduplicated.

A user must be able to withdraw a pending request. A request must not silently grant repository, thread, agent, or secret access.

### 2.3 Approve a member

1. An authorized owner/admin reviews the request.
2. The approver selects a Vivianne role and, separately, whether GitHub access should be synchronized.
3. Vivianne commits the membership decision transactionally and writes an audit event.
4. A background synchronization job checks GitHub capabilities and attempts the repository invitation or team membership action.
5. The UI shows the actual state: approved in Vivianne, GitHub invitation pending, active on GitHub, blocked by organization policy, or failed and awaiting retry/action.
6. The member can use only the Vivianne capabilities granted by their project role and the repository operations currently available to them.

Do not roll back valid Vivianne membership just because GitHub is temporarily unavailable. Mark repository access as pending/degraded and provide a clear explanation.

### 2.4 Contribute with an agent

1. Contributor opens the project and selects or creates a task/thread.
2. Vivianne checks the human's current membership, role, project policy, repository connection, and task-level sharing settings.
3. The user chooses an agent profile and execution environment.
4. Vivianne creates an isolated workspace based on a known repository commit/branch.
5. The agent receives a limited, run-scoped permission set and only the required project context.
6. The agent works on its own branch/worktree by default.
7. The agent reports changed files, commands run, tests, commit(s), and unresolved issues.
8. Contributor opens a diff and requests review or submits the change for integration.
9. Vivianne checks whether the base branch changed, validates policy, runs configured checks, and detects conflicts.
10. A permitted human approves integration. Vivianne merges or creates/updates a GitHub pull request according to project policy.
11. The task, agent run, diff, review, and resulting commit remain linked in the project activity history.

### 2.5 Remove or suspend a contributor

1. Owner/admin chooses revoke or suspend and sees the effects before confirming.
2. Vivianne immediately blocks new project access and new agent runs for that member.
3. Active runs are cancelled or paused according to project policy; no new credentials are issued.
4. Existing workspace changes are preserved in a quarantined/reviewable state or deleted according to a disclosed retention policy. Never silently push or merge them.
5. GitHub access is reconciled, but only if it was granted by Vivianne and no other Vivianne project still depends on that access.
6. Audit history remains attributable and immutable to ordinary project members.
7. The user receives a clear notification and appeal/contact route where appropriate.

---

## 3. Project lifecycle and visibility

### 3.1 Project states

Use explicit lifecycle states rather than relying on `is_deleted` or `is_public` flags alone:

- `draft`: visible only to creator/owner; setup incomplete.
- `active`: usable under the configured visibility and membership rules.
- `archived`: read-only by default; existing members can view according to policy; no new join requests or agent runs unless explicitly reactivated.
- `suspended`: platform or trust/safety restriction; access and execution restricted, with reason and review process.
- `deletion_pending`: unavailable for normal operations while retention/export/cancellation steps run.
- `deleted`: tombstoned; only minimal retained audit/legal/operational metadata remains as policy requires.

A project status transition must be audited and idempotent.

### 3.2 Visibility modes

MVP:

- `public`: discoverable in search/directory; public metadata is visible to anyone.
- `private`: not listed; visible only to members and explicitly authorized invitees.

Potential later mode:

- `unlisted`: accessible by a high-entropy link but not indexed/discoverable. This must not be treated as a security boundary for sensitive repositories.

Visibility applies separately to:

- Project listing and profile.
- Repository source code.
- Tasks and threads.
- Agent traces and tool output.
- Build/test logs.
- Uploaded files and artifacts.
- Project activity feed.
- Contributor roster and profile details.

Default to private for threads and agent traces, even inside a public project. Allow individual threads to be explicitly shared with project members or a narrower audience.

### 3.3 Important visibility edge cases

- Public project + private GitHub repository: public metadata can be shown, but source links and code previews must not leak private content.
- Public repository + private Vivianne project: GitHub may expose code independently; Vivianne must not imply it can make a public repository private.
- Project becomes private: remove it from discovery immediately, revoke unauthorized Vivianne access, and reconcile external provider access.
- Project becomes public: do not publish existing private threads, artifacts, agent logs, or secrets as a side effect.
- Repository changes visibility externally: receive webhook/reconcile and update repository access state; do not silently change project visibility.
- Member shares a private thread or link: sharing must be explicit, scoped, revocable, and audited.
- Public profile pages must not reveal email addresses, internal IDs, provider tokens, private member notes, or exact agent environment details.

---

## 4. Roles, authorization, and policy

### 4.1 Suggested human roles

| Capability | Owner | Admin | Maintainer | Contributor | Viewer |
|---|---:|---:|---:|---:|---:|
| View project content allowed by visibility | Yes | Yes | Yes | Yes | Yes |
| Edit project description/settings | Yes | Yes | Limited | No | No |
| Review join requests | Yes | Yes | Optional policy | No | No |
| Invite members | Yes | Yes | Optional policy | No | No |
| Change member roles | Yes | Limited | No | No | No |
| Remove/suspend members | Yes | Yes, except owner | No | No | No |
| Create tasks/threads | Yes | Yes | Yes | Yes | No |
| Run agents | Yes | Yes | Yes | Yes, policy-limited | No |
| Submit changes for review | Yes | Yes | Yes | Yes | No |
| Approve/merge changes | Yes | Yes | Yes, policy-limited | No by default | No |
| Connect/change repository | Yes | Optional | No | No | No |
| Manage secrets/policies | Yes | Yes, scoped | No | No | No |
| Transfer ownership/delete project | Yes | No | No | No | No |

Do not hardcode this table into scattered conditionals. Define named permissions and evaluate them centrally. Project policy may narrow a role's capability but should not silently broaden it beyond platform safety limits.

### 4.2 Authorization rules

- Deny by default.
- Check authorization server-side on every sensitive operation, not only in the UI.
- Use resource-scoped permissions: project, repository, thread, task, agent run, workspace, artifact, and secret reference.
- Apply both user membership and resource-specific visibility.
- Use short-lived provider credentials and execution tokens.
- Re-check authorization when a queued job actually starts, not only when it was enqueued.
- Re-check authorization before push, PR creation, merge, deployment, or any other external side effect.
- Record the policy version used to authorize an important action.
- Do not accept a client-supplied `role`, `project_id`, or `owner_id` as proof of permission.

### 4.3 Ownership and administration edge cases

- Exactly one active owner at a time, unless a deliberate co-ownership design is introduced later.
- Owner cannot remove themselves without transferring ownership first.
- Admin cannot transfer ownership or delete the project unless explicitly granted a separate capability.
- Prevent demoting/removing the final owner.
- Ownership transfer requires re-authentication or another strong confirmation step.
- New owner must accept the transfer before it completes.
- If owner account is deleted, suspended, inaccessible, or compromised, provide a documented recovery/claim process.
- Admins cannot approve their own privileged role escalation unless policy explicitly allows it.
- Prevent two admins from racing to approve/reject the same request; use optimistic concurrency or a transaction.
- Prevent a member from changing their own role by calling a backend endpoint directly.
- A user's removal must not remove their historical authorship from commits, reviews, or audit logs.

### 4.4 Agent permissions are not human permissions

Each agent run must have its own execution identity and effective permission set. Model it as:

`effective_agent_permissions = intersection(human_permissions, project_policy, task_scope, run_grant, platform_limits)`

The run must not inherit broader owner access merely because an owner initiated it.

Minimum agent identity fields:

- `agent_run_id`
- `initiated_by_user_id`
- `project_id`
- `task_id` / `thread_id`
- `agent_profile_id` and version
- `workspace_id`
- `effective_permissions`
- `policy_version`
- `started_at`, `ended_at`, `status`
- `model/provider metadata` subject to privacy policy
- `tool/action trace references`
- `base_commit` and resulting commit/change set

Treat an agent as a delegated actor, not as a human account or a shared project member.

---

## 5. Join requests and membership synchronization

### 5.1 Join request state machine

Suggested states:

`pending -> approved | rejected | withdrawn | expired | cancelled`

A rejected user may apply again only after a configurable cooldown or owner/admin action. A banned/blocked user cannot bypass the block by creating another request.

Store:

- Request ID and idempotency key.
- Project ID and requester ID.
- Optional contribution note.
- Created/updated/decided timestamps.
- Decision maker and decision note (private to authorized admins).
- State and state version.
- Optional expiry/cooldown metadata.

### 5.2 Membership state machine

Keep membership separate from the join request:

`invited -> active -> suspended -> removed`

An approved request creates or activates membership. A user can be a member without having accepted a GitHub invitation yet.

### 5.3 GitHub access synchronization state

Track it separately, for example:

- `not_configured`
- `not_required`
- `queued`
- `invitation_created`
- `invitation_pending_acceptance`
- `active`
- `blocked_by_org_policy`
- `insufficient_app_permissions`
- `repository_not_administerable`
- `provider_rate_limited`
- `provider_unavailable`
- `revocation_queued`
- `revocation_blocked`
- `failed_manual_action_required`

Store last attempt, next retry, provider response category, and a safe user-facing explanation. Do not expose raw provider error payloads or secrets.

### 5.4 GitHub edge cases

- Repository belongs to a personal account versus an organization.
- GitHub App is not installed, has been suspended, or lacks access to the selected repository.
- Repository administrator has not granted Vivianne permission to manage collaborators.
- Organization policy blocks outside collaborators or requires SSO/2FA approval.
- GitHub invitation requires recipient acceptance.
- Recipient uses a different GitHub identity/email from their Vivianne identity.
- GitHub account is renamed, suspended, deleted, or inaccessible.
- User already has access through an organization team, another project, or direct invitation.
- Same repository is connected to multiple Vivianne projects. Removing a user from one project must not revoke access required by another project.
- Repository is transferred, renamed, archived, deleted, made private/public, or moved to another organization.
- Project owner loses repository admin access.
- GitHub App is uninstalled or permissions are reduced.
- Provider API is rate-limited, unavailable, or returns an ambiguous timeout after performing the operation.
- A retry occurs after an invitation was already created. The action must be idempotent.
- Project membership is revoked while an invitation is still pending.
- A user is approved in Vivianne but rejects or ignores the GitHub invitation.
- The organization requires team-based membership rather than direct outside-collaborator invitations.

### 5.5 Provider integration recommendation

Prefer a GitHub App installation model for repository-level access over collecting broad personal access tokens. Use least-privilege installation permissions, short-lived installation tokens, signed webhook verification, and per-installation/repository scoping. Confirm the exact permission set required for each API operation during implementation.

Do not store a raw Git remote URL containing embedded credentials. Normalize repository identity and store the provider installation/repository IDs separately from display URLs.

### 5.6 Reconciliation

Webhooks are hints, not the only source of truth. Implement:

- Signature verification.
- Delivery-ID deduplication.
- Idempotent event handlers.
- Retry-safe background jobs.
- Periodic reconciliation for membership and repository state.
- A dead-letter queue / operator-visible failure list.
- Manual retry and repair actions with audit logs.

Do not assume webhooks arrive in order, arrive once, or arrive at all.

---

## 6. Repository provider abstraction

### 6.1 Boundary

Application services should depend on a repository-provider interface, not GitHub-specific code. GitHub is the first adapter. A native provider can be added later without rewriting the membership, task, or agent services.

Conceptual interface (illustrative, not a required final API):

```ts
interface RepositoryProvider {
  connect(input: ConnectRepositoryInput): Promise<RepositoryConnection>;
  inspect(connectionId: string): Promise<RepositoryState>;
  fetch(connectionId: string, ref: string): Promise<SnapshotRef>;
  createWorkspace(input: CreateWorkspaceInput): Promise<WorkspaceRef>;
  getDiff(workspaceId: string): Promise<DiffSummary>;
  validate(workspaceId: string, policy: IntegrationPolicy): Promise<ValidationResult>;
  publishChange(workspaceId: string, target: PublishTarget): Promise<PublishedChange>;
  integrateChange(changeId: string, target: IntegrationTarget): Promise<IntegrationResult>;
  revokeAccess(connectionId: string, externalIdentity: string): Promise<ProviderOperationResult>;
  reconcile(connectionId: string): Promise<ReconciliationResult>;
}
```

Important interface qualities:

- Provider-neutral IDs at the application layer, with provider-specific IDs stored as mappings.
- Idempotency keys for operations that can cause external side effects.
- Explicit result states, not generic booleans.
- Clear distinction between local workspace changes, published branches, open PRs, and merged changes.
- Provider capabilities exposed explicitly (e.g. can manage collaborators, can create PRs, can merge, supports LFS), not guessed.
- Versioned adapter contract and compatibility tests.

### 6.2 First adapter: GitHub

MVP behavior:

- Connect one GitHub repository to a project.
- Fetch branch/ref metadata.
- Create isolated task branches/worktrees.
- Publish contributor changes as branches and/or pull requests.
- Read PR/check status where API permissions allow.
- Merge only when role, branch protection, project policy, and checks permit.
- Reconcile repository metadata and member access.

Support one repository per project initially unless product requirements clearly need monorepo/multi-repo support. Model the data so multiple repository connections can be added later.

### 6.3 Repository edge cases

Plan and test for:

- Empty repository, no default branch, or repository with no commits.
- Default branch renamed while a task is running.
- Branch deleted or force-pushed after workspace creation.
- Remote changed between fetch and publish.
- Protected branch or required review/checks.
- Merge conflict or stale base commit.
- Large monorepo and sparse checkout.
- Git LFS pointers and unavailable LFS objects.
- Submodules with private credentials or missing submodule commits.
- Binary files, generated files, lockfiles, symlinks, executable bits, case-sensitive paths, path normalization, CRLF/LF conversions.
- Ignored files and tracked files that match ignore rules.
- Secrets accidentally committed before project connection.
- Very large files, too many files, unusual encodings, and malformed Git objects.
- Shallow clones, partial clones, alternate object stores, and unsupported repository formats.
- Git hooks and repository config that can execute commands.
- Malicious filenames or symlink/path traversal attempts in archives and patches.
- CI workflows that trigger on agent-created branches and consume paid minutes.
- Commit author/committer identity, co-authorship, bot attribution, and signed-commit policies.

Do not run repository-provided scripts just because a repository is connected. Setup scripts, build commands, tests, hooks, and CI commands are untrusted code and must execute inside isolated environments.

---

## 7. Agent execution and workspace isolation

### 7.1 Default model: isolated workspace per task/run

Do not let every contributor or agent edit one shared working directory in the MVP. Default to:

- One task/run -> one isolated workspace.
- Workspace starts from a recorded base commit/ref.
- Agent changes stay on a dedicated branch or patch set.
- Human can inspect the diff before publication.
- Multiple agents can work in parallel on independent workspaces.
- Integration happens through a controlled review and merge path.

A true shared live worktree can be considered later for explicitly collaborative sessions. It needs its own concurrency, access, and conflict semantics.

### 7.2 Sandboxing and secrets

Treat project code, README files, issue descriptions, test fixtures, package scripts, build output, generated content, agent output, and external tool responses as untrusted input. Repository content can contain prompt injection or malicious instructions. It must not override system policy, project access controls, or tool authorization.

Execution requirements:

- Ephemeral VM/container/sandbox per task or trust boundary.
- No host filesystem access beyond explicitly mounted workspace paths.
- No ambient access to the user's personal files or local credentials.
- Short-lived, scoped credentials issued just before a permitted operation.
- Do not place GitHub installation tokens or model API keys in prompts, logs, command output, or repository files.
- Secrets are referenced by ID and injected only into approved processes when required.
- Restrict network egress by default; allowlist necessary package registries/services where practical.
- Resource quotas for CPU, memory, disk, wall time, subprocess count, and outbound requests.
- Kill switch and cancellation path for long-running or runaway agents.
- Audit tool calls and high-impact actions.
- Separate build/test secrets from deployment/production secrets.
- No production deployment credentials in contributor agent runs by default.

### 7.3 Permission checkpoints

Re-authorize immediately before:

- Reading a private repository or private thread.
- Starting an agent run.
- Accessing a secret reference.
- Making outbound network calls through privileged tools.
- Publishing a branch or creating/updating a PR.
- Merging, tagging, releasing, or deploying.
- Inviting or removing members.
- Changing project/repository settings.

A queued agent run must not keep permissions it had when it was queued if the user is later suspended or removed.

### 7.4 Agent and project edge cases

- Contributor loses membership while an agent is running.
- Owner revokes a token or uninstalls the GitHub App mid-run.
- Agent times out after writing files but before reporting success.
- Agent crashes after publishing a branch but before storing the result.
- Agent repeats a non-idempotent tool action after a retry.
- Two runs use the same task or branch name.
- Agent attempts to access another project's workspace or secret.
- Prompt injection asks the agent to exfiltrate secrets or alter permissions.
- Repository setup script tries to access metadata services or host paths.
- Agent output includes credentials or personal data.
- Agent creates too many files, huge diffs, or generated noise.
- Agent modifies its own policy/configuration or CI to bypass review.
- Model provider is unavailable or returns malformed/incomplete output.
- User changes agent profile/model during a run.
- Project policy changes during a run.

Pin the policy and agent-profile version for each run. If policy changes, define whether the run is cancelled, allowed to finish under the old restricted policy, or requires explicit re-authorization. Never silently expand privileges mid-run.

---

## 8. Change coordination, review, and integration

### 8.1 MVP integration workflow

1. Agent edits isolated workspace.
2. Workspace produces a change set and diff summary.
3. Static checks and configured tests run in a sandbox.
4. Contributor inspects the diff.
5. Contributor submits the change for review.
6. Maintainer/owner reviews and requests changes or approves.
7. Vivianne checks the base commit and target branch freshness.
8. Vivianne publishes/updates a GitHub PR or merges according to configured policy.
9. Integration result and final commit SHA are recorded.

Default policy: agents and contributors can propose changes; only Maintainer/Admin/Owner can approve integration to protected branches. A project may configure stricter rules. Avoid direct agent pushes to the default branch in the MVP.

### 8.2 Conflict handling

- Detect stale base commit before publish and before merge.
- Attempt automatic rebase only in isolated workspace and only when policy permits.
- Never silently discard human changes to resolve conflicts.
- Show conflicting paths and offer manual resolution/re-run against latest base.
- Preserve the original agent workspace and result until the user chooses to rebase, retry, or abandon.
- Prevent duplicate merge/publish requests using idempotency keys.
- Handle a successful GitHub operation followed by a Vivianne timeout by reconciling provider state before retrying.

### 8.3 Review edge cases

- Reviewer is also the change author or agent initiator.
- Reviewer loses permissions after approving but before merge.
- Required CI is pending, skipped, failed, or reports an obsolete SHA.
- Required review is dismissed or stale after new commits.
- Branch protection changes while review is in progress.
- Target branch advances after approval.
- PR is closed or merged externally.
- Two maintainers approve/reject simultaneously.
- Agent responds to review feedback by force-pushing.
- Change touches security-sensitive files (`.github/workflows`, auth, permissions, secrets, deployment config, package scripts).
- Change set contains binary, generated, vendored, or unusually large changes.
- A contributor leaves while their PR remains open.

Approval is not a permanent authorization token. Re-check current policy and reviewer authority at merge time.

---

## 9. Collaboration threads and project context

### 9.1 Thread model

Projects should contain multiple threads/tasks, rather than one global conversation. Each thread can be:

- Private to its creator.
- Shared with selected project members.
- Shared with all project members.
- Public only when the user explicitly publishes it and the project policy permits it.

The project-level activity feed can show safe metadata (task created, PR opened, change merged) without exposing full private conversations or raw agent traces.

### 9.2 Context sources

A project may have shared, versioned context:

- `PROJECT.md` or project instructions.
- Architecture overview and technical decisions.
- Contribution guidelines.
- Coding conventions and test commands.
- Task dependency references.
- Approved project knowledge entries.
- Links to relevant prior tasks/reviews.

Do not dump every historic conversation into every agent context. Use retrieval with source permissions, recency/relevance, token budgets, provenance, and explicit distinction between trusted project policy and untrusted repository/user content.

### 9.3 Context edge cases

- Old instructions conflict with current project policy.
- A contributor edits shared instructions maliciously or accidentally.
- A private thread is referenced by a public task.
- Project context includes secrets or personally identifiable information.
- Agent summaries omit a key caveat from earlier work.
- Context changes while a run is in progress.
- A member's access is revoked while their local client still caches project content.

Pin the context snapshot/version used by each run, and invalidate or restrict future reads after access revocation. Do not promise instant deletion from a device that is offline; define cache expiry and remote wipe behavior clearly.

---

## 10. Data model proposal

Use relational records for authorization-critical state and immutable event records for auditability. The final schema should match Vivianne's existing database and conventions; this is a logical model, not a mandate to create every table immediately.

### Core entities

- `projects`: ID, slug, name, description, visibility, lifecycle status, join policy, creator, owner, timestamps, policy version.
- `project_memberships`: project ID, user ID, role, status, invited/approved/activated/removed timestamps, actor IDs.
- `project_join_requests`: project ID, requester ID, state, note, decision metadata, expiry, state version.
- `project_invites`: inviter, invitee/email or platform user ID, token hash, expiry, acceptance state.
- `project_policies`: immutable policy versions and effective configuration.
- `repository_connections`: provider type, provider account/install ID, repository ID, canonical URL, capabilities, sync state, last verified state.
- `external_identity_links`: Vivianne user ID to provider identity (e.g. GitHub account ID), verification status.
- `provider_membership_grants`: mapping between Vivianne memberships and external repository/team grants; reference-count/ownership semantics.
- `project_tasks` / `project_threads`: project ID, owner, visibility, status, context snapshot, timestamps.
- `agent_runs`: actor, task, agent profile version, policy version, workspace, status, usage and result references.
- `agent_workspaces`: provider, base commit, branch/ref, sandbox ID, lifecycle state, cleanup state.
- `change_sets`: workspace, diff summary, base SHA, head SHA, publication state, provider change ID.
- `reviews`: change set/PR, reviewer, decision, comments, policy version.
- `project_artifacts`: type, storage key, visibility, size, checksum, retention state.
- `project_secret_refs`: secret metadata/handle only, never plaintext secret material.
- `audit_events`: actor, action, resource, timestamp, request/correlation ID, before/after metadata with secret redaction.
- `provider_webhook_receipts`: provider, delivery ID, signature result, received/processed state.
- `outbox_events`: durable events for background work and notifications.

### Data consistency rules

- Membership and authorization updates must be transactional in Vivianne's database.
- External GitHub actions are asynchronous and reconciled, not included in a database transaction.
- Use a transactional outbox for reliable jobs/notifications.
- Use unique constraints for one membership per `(project_id, user_id)` and deduplicate join requests as policy requires.
- Use optimistic version fields for mutable membership/request/policy records.
- Every external operation must store an idempotency key and result state.
- Keep secrets out of audit payloads, error messages, telemetry, and model context.
- Store timestamps in UTC and render in the user's local timezone.
- Use tombstones for projects/resources whose deletion must propagate to replicas/providers.

---

## 11. API and service boundaries

The exact endpoints should follow Vivianne's existing API conventions. Group operations by domain rather than creating a single oversized project endpoint.

Suggested service boundaries:

- `ProjectService`: create, update, archive, visibility, project discovery.
- `MembershipService`: requests, approvals, invites, role changes, suspension, removal.
- `AuthorizationService`: central policy evaluation for users and agent runs.
- `RepositoryConnectionService`: connect/disconnect, provider capability checks, reconciliation.
- `RepositoryProvider`: provider adapter contract.
- `AgentExecutionService`: authorize, queue, start, cancel, snapshot, finalize runs.
- `WorkspaceService`: create, inspect, publish, cleanup workspaces.
- `ChangeReviewService`: review, checks, integration, conflict state.
- `ProjectContextService`: versioned shared context and permission-aware retrieval.
- `AuditService`: append/read audit events.
- `NotificationService`: deduplicated project/member notifications.

Possible endpoint groups:

- `POST /projects`, `GET /projects`, `GET /projects/:id`, `PATCH /projects/:id`
- `POST /projects/:id/join-requests`, `GET /projects/:id/join-requests`
- `POST /join-requests/:id/approve`, `POST /join-requests/:id/reject`, `POST /join-requests/:id/withdraw`
- `POST /projects/:id/members/:userId/suspend`, `DELETE /projects/:id/members/:userId`
- `POST /projects/:id/repository-connections`, `DELETE /repository-connections/:id`
- `POST /projects/:id/tasks`, `POST /tasks/:id/agent-runs`
- `POST /agent-runs/:id/cancel`, `GET /agent-runs/:id`
- `POST /change-sets/:id/submit`, `POST /change-sets/:id/reviews`, `POST /change-sets/:id/integrate`

Do not expose admin-only endpoints through client-side trust. All endpoints must derive the actor from the authenticated session and perform server-side authorization.

---

## 12. Reliability and operational edge cases

### Background jobs

- Job is delivered more than once.
- Worker crashes after provider operation but before saving success.
- Provider times out after completing an operation.
- Retry storm or poison message.
- Job is delayed until after membership/policy changes.
- Project is archived/deleted while job is queued.
- Notification is duplicated or sent after request state changes.

Use idempotency, bounded exponential backoff with jitter, cancellation checks, dead-letter handling, and reconciliation. Jobs must carry resource IDs, not long-lived credentials or serialized user permissions.

### Service availability

- GitHub API unavailable: project remains usable for non-repository features; repository operations show degraded status.
- Vivianne event/notification service unavailable: core state transition still commits; notification is retried from outbox.
- Agent runner unavailable: run remains queued/blocked with clear state; do not mark it failed prematurely.
- Database failover: prevent split-brain ownership or duplicate integration.
- Storage full: stop accepting new artifacts/workspaces safely; never silently truncate code history.
- Clock skew: do not base security decisions only on client timestamps.

### Observability

Every workflow should have correlated IDs for project, membership, request, job, agent run, workspace, provider operation, and change set. Track:

- Join request to decision latency.
- Approval to GitHub access activation latency.
- GitHub sync failure rate by error category.
- Agent run queue/start/cancel/failure rates.
- Workspace creation/cleanup failures.
- Diff size and conflict rates.
- Review-to-merge time.
- Provider API rate-limit consumption.
- Authorization denials and suspicious access patterns.
- Storage growth and retention/cleanup backlog.

Never log tokens, secrets, raw private file contents, or full prompts by default. Add controlled, consent-aware debugging diagnostics with redaction.

---

## 13. Security, abuse, and trust model

### Threats to design for

- Public join-request spam, fake accounts, harassment, and project squatting.
- Malicious contributor attempts to access other projects or members' private threads.
- Compromised owner/admin account.
- Malicious repository content and prompt injection.
- Agent tool misuse or unintended network exfiltration.
- Leaked GitHub or model-provider credentials.
- Webhook spoofing/replay.
- IDOR/BOLA across project, thread, artifact, run, and repository IDs.
- SSRF through repository URLs, webhook targets, package metadata, or agent tools.
- Path traversal and symlink escapes in archive/patch processing.
- Dependency and build-script compromise.
- Abuse of compute/storage quotas.
- Public page content containing unsafe links, script payloads, or misleading project identity.

### Controls

- Central server-side authorization and tenant isolation tests.
- GitHub App with minimum necessary permissions.
- Short-lived scoped tokens; encrypted-at-rest token storage; rotation/revocation.
- Signed webhook verification, delivery deduplication, and replay protection.
- Strict URL validation and outbound network policies for fetchers/runners.
- Sandboxed execution and resource quotas.
- Explicit secret references and least-privilege mounts.
- No secrets in prompts, logs, repository artifacts, or client bundles.
- Rate limits for discovery, join requests, invites, agent starts, provider operations, and uploads.
- Report/block project and member workflows, moderation queue, and platform suspension controls.
- Audit logs for administrative, authorization, repository, and high-impact agent actions.
- Safe markdown rendering and sanitization for public project descriptions/comments.
- Backup/restore and incident-response procedures.

### Moderation and abuse edge cases

- Project owner publishes deceptive or impersonating project metadata.
- Member repeatedly requests access after rejection.
- Admin abuses member data or removes contributors unfairly.
- Public project is used for spam, malware distribution, or malicious instructions.
- Project is reported while agents are running.
- A suspended project has open PRs and pending jobs.
- Member account is compromised and begins launching expensive agent runs.
- A malicious user changes project description/README to prompt-inject visiting agents.

Support report, block, mute, rate-limit, suspend, preserve-evidence, and appeal/review workflows. A platform suspension should immediately prevent new agent execution and privileged operations while retaining enough audit information to investigate.

---

## 14. Storage, retention, portability, and eventual native infrastructure

### 14.1 Do not build a bespoke version-control engine in the MVP

Use Git and GitHub for code truth initially. Keep project metadata, memberships, task history, agent run records, and audit events in Vivianne's own services. Keep workspaces disposable and reconstructible from a base commit plus a recorded change set wherever practical.

### 14.2 Native storage evolution

A sensible path is:

**Stage A: GitHub adapter**  
GitHub owns the remote repository. Vivianne owns collaboration metadata and orchestration.

**Stage B: Native Git-compatible hosting**  
Vivianne hosts bare Git repositories and supports ordinary clone/fetch/push semantics. Keep repository data and metadata services separated. Add backups, object verification, quotas, repository transfer/export, and disaster recovery before claiming production readiness.

**Stage C: Continuous change history**  
Add an append-only change/event stream for work between commits: actor identity, base version, file operations, timestamps/causal ordering, comments, and links to agent/task context. Preserve Git commits as durable interoperability checkpoints.

**Stage D: Collaborative worktrees**  
Evaluate concurrent editing and conflict-free replication only after concrete use cases justify the complexity. Text files, binary files, file-tree operations, renames, deletes, and generated assets need different conflict semantics. CRDTs are not a universal merge solution.

**Stage E: Optional GitHub federation**  
Let projects use native storage alone, GitHub as an external mirror, or GitHub as the primary remote. Define push/pull direction, conflict rules, identity mapping, and failure recovery explicitly for each mode.

### 14.3 DeltaDB as a reference, not a dependency

Delta's public materials describe a model where changes to worktrees and conversations are recorded continuously, while Git commits/remotes remain usable. Its documentation currently describes a hosted stack with repository/history objects in Cloudflare R2, synchronization state in Durable Objects backed by SQLite, metadata in KV/D1, and cloud runners on E2B. This is useful evidence about the separation of immutable Git history, active change synchronization, metadata, and execution environments. It is not evidence that the full service is a supported self-hosted package.

Before considering direct DeltaDB adoption, verify:

- Current source-code availability and license.
- Supported self-hosting/deployment story, if any.
- Data model/API stability and compatibility guarantees.
- Whether it can operate independently of Delta's hosted services.
- Authentication, tenancy, encryption, backups, migrations, and observability.
- Performance at Vivianne's expected scale and workload.
- Export and recovery behavior.
- Operational and infrastructure costs.

Do not promise Delta integration or base the native storage roadmap on assumptions that are not confirmed by official docs and a technical proof of concept.

### 14.4 Native storage edge cases

- Partial upload or interrupted push.
- Corrupt Git pack/object and checksum mismatch.
- Concurrent pushes to the same ref.
- Force push and branch deletion.
- Snapshot/delta compaction while clients are offline.
- Duplicate, delayed, or causally out-of-order deltas.
- Client reconnects with an old version.
- User loses access while holding an offline replica/cache.
- Binary and large-file edits.
- File rename/delete racing with content edit.
- Merge of incompatible Git settings, line endings, or file modes.
- Storage-region outage and restore from backup.
- Quota exhaustion during commit or compaction.
- Project deletion while replicas/snapshots exist.
- Legal/operational retention requirements versus user deletion requests.
- Provider migration and export without losing commit identity or authorship.
- Multiple Git remotes and external pushes that bypass Vivianne.

Build periodic integrity verification, object checksums, snapshots, backup restore drills, auditability, and export before adding sophisticated collaborative editing.

### 14.5 Retention and deletion

Define separate retention for:

- Project metadata.
- Membership history and audit events.
- Source repositories and Git history.
- Agent workspaces/sandboxes.
- Agent conversations and tool traces.
- Build artifacts and logs.
- Uploaded attachments.
- Secrets and credentials.
- Backups and provider copies.

Project deletion must explain what happens to the external GitHub repository: Vivianne should not delete a user's GitHub repository simply because its project record is deleted. Offer disconnect/archive/export behaviors and make destructive external actions separately confirmed. Define backup expiration and the limits of deletion from offline caches.

---

## 15. Phased implementation roadmap

### Phase 0: Architecture and threat-model groundwork

Deliverables:

- Map existing Vivianne project/thread, user, auth, agent, workspace, and database models.
- Identify current repository integration and secret handling, if any.
- Document current execution isolation and permission boundaries.
- Define permission vocabulary and resource hierarchy.
- Define project lifecycle, visibility, join, membership, and provider sync state machines.
- Define threat model and audit event schema.
- Decide GitHub App installation approach and required permissions.
- Write migration/rollback strategy.

Exit criteria:

- No project service needs to inspect GitHub-specific state to authorize normal project actions.
- All high-impact actions have an authorization point and audit event design.
- Repository operations are behind an adapter boundary.

### Phase 1: Project identity and membership MVP

Build:

- Public/private project creation and editing.
- Project directory and project detail page.
- Join request submission, withdrawal, approve, reject.
- Owner/admin/contributor/viewer roles.
- Member list and management.
- Project activity events for membership changes.
- Archive and restore.
- Report/block/rate-limit basics.

Keep repository integration optional during this phase.

Exit criteria:

- A user can discover a public project and request to join.
- An owner/admin can approve or reject.
- Private project metadata is not exposed to non-members.
- Duplicate/racing requests and approvals are handled correctly.
- Project membership changes are audited.

### Phase 2: GitHub connection and membership sync

Build:

- GitHub App installation and repository picker.
- Repository ownership/admin capability checks.
- External identity linking and verification.
- GitHub invitation/team sync jobs.
- Invitation acceptance status and repair UI.
- Webhook signature verification and deduplication.
- Periodic reconciliation.
- External access reference tracking for repositories connected to multiple projects.

Exit criteria:

- Approval grants Vivianne membership immediately but reports GitHub access accurately.
- Provider failures are visible and retryable.
- No unrelated GitHub access is revoked when one project removes a member.
- No secrets or long-lived credentials are exposed to clients or agents.

### Phase 3: Agent contribution workflow

Build:

- Task/thread within project.
- Agent run authorization against current membership and policy.
- Isolated workspace per task/run.
- Base commit and branch tracking.
- Run status, cancellation, timeout, and cleanup.
- Change set and diff review UI.
- Publish branch / create PR.
- Required checks and human approval before protected-branch integration.
- Agent identity and attributable audit trail.

Exit criteria:

- Two agents can work in parallel without sharing a writable workspace by default.
- A user losing membership cannot start new runs or publish changes.
- Agent execution is sandboxed and cannot access unrelated projects/secrets.
- A failed or timed-out provider operation can be reconciled without duplicate pushes/PRs.

### Phase 4: Collaboration depth and project intelligence

Build selectively based on usage:

- Shared project context with versioning/provenance.
- Thread visibility and sharing controls.
- Task dependencies and assignment.
- Agent handoff and run continuation.
- Review comments anchored to change sets.
- Contributor onboarding summaries.
- Project knowledge retrieval with permissions.
- Optional collaborative sessions for humans and agents.

Do not expose every agent transcript to every project member by default.

### Phase 5: Native Git-compatible hosting

Only begin after measuring GitHub integration pain and validating operational capacity.

Build:

- Bare Git repository hosting.
- Authenticated clone/fetch/push.
- Repository permissions backed by Vivianne's authorization service.
- Branch protection and server-side hooks/policy enforcement.
- Quotas, backups, object verification, monitoring, restore drills.
- Import/export and migration tools.
- GitHub mirror/remote adapter.

Exit criteria:

- Native storage is recoverable, portable, integrity-checked, and secure under multi-tenant load.
- Users can export their repository and history without lock-in.
- GitHub remains optional without changing project membership or agent APIs.

### Phase 6: Continuous synchronization research

Research and prototype:

- Append-only event/delta history.
- Stable actor/change identities.
- Causal ordering and offline client reconciliation.
- Persistent anchors for comments/reviews.
- Text versus binary/file-tree conflict policy.
- Snapshotting and compaction.
- Git checkpoints and export.
- Storage and network performance under multiple agents editing concurrently.

Only move this into production after a proof of concept demonstrates a measurable advantage over isolated worktrees + Git branches for actual Vivianne workloads.

---

## 16. Testing strategy and acceptance scenarios

### Authorization and tenancy

- User A cannot read Project B by changing an ID in a request.
- Viewer cannot start an agent or publish a change.
- Contributor cannot approve their own change by forging a reviewer ID.
- Removed member cannot use an old session/token to access project APIs.
- Agent initiated by a contributor cannot access an owner-only secret.
- Private thread/artifact is inaccessible to other project members unless shared.
- A user belonging to two projects cannot cross-read workspaces or context between them.

### Membership and GitHub synchronization

- Duplicate join request produces one active request.
- Concurrent approve/reject results in one final state.
- GitHub invitation created but acceptance pending is shown accurately.
- GitHub timeout after successful invite does not create duplicate invitations.
- GitHub App uninstalled while invite job is pending produces recoverable state.
- Removing a member from Project A does not revoke access needed by Project B.
- Project owner loses GitHub admin access and receives an actionable warning.
- GitHub repository is transferred or deleted and reconciliation updates the connection.

### Agent/workspace safety

- Two agent runs get separate workspaces and branches.
- Agent is cancelled during file write, test, and network operation.
- Membership is revoked while run is queued and while run is active.
- Agent attempts path traversal, symlink escape, secret access, or cross-project filesystem access.
- Repository instructions attempt prompt injection; platform and project policies remain authoritative.
- Agent output accidentally includes a token; redaction and secret rotation workflow is triggered.
- Workspace cleanup fails; cleanup job retries and surfaces an alert.

### Git and integration

- Branch base advances while agent works.
- Force push occurs before publish.
- Merge conflict is surfaced without discarding the original change set.
- Required CI fails or reports the wrong SHA.
- Branch protection changes between approval and merge.
- External PR is merged/closed before Vivianne processes its webhook.
- Same publish/merge operation is retried after timeout.
- LFS/submodule/binary repository is identified and handled according to supported capability policy.

### Project lifecycle and abuse

- Public project becomes private while a user is viewing it.
- Project is archived with pending requests, queued runs, and open PRs.
- Project is suspended while agents are active.
- Owner account is deleted or compromised.
- Last owner cannot be removed without transfer.
- Project is reported and moderation restricts new agent runs.
- Deleting project does not delete external GitHub repository unexpectedly.

### Reliability

- Webhook is delivered twice, out of order, or not at all.
- Worker crashes after external side effect but before state persistence.
- Outbox/notification worker is unavailable during membership change.
- Provider rate limit is reached.
- Database transaction fails halfway through an approval flow.
- Storage quota is reached during workspace snapshot/publish.

---

## 17. Product metrics

Track outcomes, not just feature usage:

- Public project view -> join request conversion.
- Join request -> decision time.
- Approval -> usable project access time.
- Percentage of GitHub access syncs requiring manual intervention.
- New member's first successful task/run time.
- Agent runs per project and per contributor.
- Agent change sets accepted, revised, rejected, or abandoned.
- Merge conflict rate and integration failure rate.
- Percentage of agent changes passing checks on first attempt.
- Contributor retention and repeat contribution rate.
- Cost per successful contribution, including model and compute cost.
- Abuse reports and confirmed policy violations.
- Workspace cleanup and data-retention success rates.

Do not optimize for number of agents launched. Optimize for safe, reviewable, successfully integrated contributions.

---

## 18. Key decisions to settle before implementation

1. **Project/repository cardinality:** one repository per project for MVP, with schema support for more later.
2. **GitHub identity:** require verified linking before GitHub access sync; decide how to handle users with no GitHub account.
3. **Membership semantics:** Vivianne approval activates project membership; GitHub access is a separate asynchronous status.
4. **Default merge policy:** agent changes are proposals; no automatic merge to protected/default branch.
5. **Default thread visibility:** private to creator until explicitly shared.
6. **Agent workspace model:** isolated workspace per task/run in MVP.
7. **Removal semantics:** immediately block new access/runs; cancel or pause active runs; quarantine unpublished changes; never auto-merge.
8. **Repository authority:** Vivianne membership is canonical for Vivianne features; GitHub permissions remain canonical for GitHub-hosted operations.
9. **Native storage:** Git-compatible hosting first; continuous delta/CRDT layer only after measured need.
10. **Data retention:** specify exact policies for workspace cleanup, agent traces, artifacts, audit logs, backups, and deletion before launch.

---

## 19. Recommended MVP cut line

To keep the first release shippable, the MVP should include:

- Public/private project pages and discovery.
- Join requests and owner/admin approval.
- Basic roles and centralized authorization.
- One optional GitHub repository connection per project.
- GitHub App-based access synchronization with visible pending/failure states.
- Isolated agent workspaces and branch-based contribution.
- Diff review and human-controlled merge/PR workflow.
- Audit log, background-job retries, and basic reporting/rate limits.

Defer:

- Real-time shared worktree editing.
- Native repository hosting.
- CRDT implementation.
- Fully public conversations/agent traces.
- Multi-repository project orchestration.
- Project-wide autonomous agents with broad permissions.
- Automatic default-branch merges.

**The first release should prove that people can safely discover a project, join it, and contribute useful agent-produced changes.** It does not need to solve every future collaboration or storage problem on day one.

---

## 20. References and technical reading

These references are for architectural research, not a declaration that Vivianne should depend on Delta.

- [Zed: Introducing Delta (August 12, 2026)](https://zed.dev/blog/introducing-delta) — Delta's framing as a multiplayer environment for coding with agents; shared thread/worktree context.
- [Delta Docs: Delta & Git](https://delta.dev/docs/concepts/delta-and-git) — Continuous worktree changes alongside Git commits/remotes; checkout and synchronization behavior.
- [Delta Docs: Data Storage & Deletion](https://delta.dev/docs/privacy-and-security/data-storage) — Current documented storage categories, infrastructure, sharing behavior, and retention considerations.
- [DeltaDB](https://delta.dev/deltadb) — Overview of its change-history and Git relationship.

**Research caveat:** Product capabilities, licensing, deployment options, and infrastructure can change. Re-check official documentation and evaluate the implementation directly before choosing any external storage/synchronization dependency.
