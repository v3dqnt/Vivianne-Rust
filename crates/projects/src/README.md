# projects/src

- `model.rs`: ids, the project record, visibility, lifecycle, join policy and per-resource sharing.
- `about.rs`: what a listing says (description, category, tags, guidance), its checks, and how the directory is searched.
- `repository.rs`: the name of a project's repository on github.com, from what a person typed.
- `page.rs`: a project page's pictures, videos and changelog, and their checks.
- `review.rs`: the check before a project is listed: what in its words, files and install scripts needs a look, and when a reviewer's answer still stands.
- `wire.rs`: the bodies of the hub's calls, shared with clients.
- `permission.rs`: roles, permissions and the one `authorize` check. Deny by default.
- `membership.rs`: membership states, role-change and removal rules, ownership transfer.
- `jobs.rs`: jobs from the phone: what the service, the worker and the phone say to each other.
- `join.rs`: join requests and who may make one.
- `agent.rs`: what an agent run may do, always less than or equal to its initiator.
- `sync.rs`: repository-access states, kept apart from membership.
- `audit.rs`: audit events, with secrets taken out.
- `provider.rs`: the boundary a repository host is behind.
- `store.rs`: the `Store` trait. `memory.rs`: the in-memory one.
- `scenarios.rs`: the acceptance scenarios every backend runs (feature `scenarios`); those about the repository are in `scenarios_repository.rs`.
- `service.rs`, `service_members.rs`, `service_reads.rs`: the operations; each loads the actor's membership and checks it before acting.
