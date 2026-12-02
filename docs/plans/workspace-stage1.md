# A shared project names its repository: implementation plan (workspaces, stage 1)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A project's owner can link it to a GitHub repository, and its members see which one.

**Architecture:** The name is a new optional field on the project record, checked and normalized by `vivianne-projects`. One new route in `viv-hub`, one client method, and a field in the app's project Settings.

**Tech Stack:** Rust, `vivianne-projects`, `vivianne-hub`, `vivianne-hub-client`, the GPUI app with Kit components.

**Spec:** `docs/plans/workspace.md`, "1. The project's repository".

## Global Constraints

- The repository is `owner/name`: owner 1 to 39 of `A-Z a-z 0-9 -`; name 1 to 100 of `A-Z a-z 0-9 . _ -`, never `.` or `..`.
- Only github.com. Credentials in a pasted URL are dropped and never stored.
- Only the owner sets or clears it (`Permission::ConnectRepository`); the write follows `revision` and is audited as `project.repository`.
- It is on the record only: never in `wire::Listing` or `about::searchable`.
- A record whose `format` is above `FORMAT` is never rewritten (R3.5). `FORMAT` becomes `3`.
- No database schema change. No new setting. No new crate edge.
- No network in tests (R7). Existing assertions are not changed (R0.2); only add the new field where a test builds a `Project` by hand.
- Files at most 600 lines. `docs/cli-shape.md` lists the route (R5.1).
- Work in place, on a local branch `workspace` cut from `projects`. Commit per task; never push. Stage only the files
  a task names: the tree holds another session's uncommitted work.
- Never `cargo fmt --all` (it would rewrite that work). Run `rustfmt --edition 2024` on the files a task touched.
- A test or lint failure outside `projects`, `hub`, `hub-client` and `shell` is reported, not fixed.
- Before building or starting `viv-hub`, stop the test service that is already running (port 8787, and it holds
  `target/debug/viv-hub.exe`); restart it afterwards on the same scratch copy of the data.
- Commit messages end `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## Review Focus

- A pasted browser URL with more path (`https://github.com/o/n/tree/main`): refused with the message, not cut down to something the owner did not mean (Task 1).
- A look-alike host (`https://github.com.evil.test/o/n`, `https://evil.test/github.com/o/n`): refused (Task 1).
- Someone else changed the project while the owner had Settings open: a conflict is shown and nothing is overwritten (Task 2).
- An archived project: no one can change the link, and the field is not offered (Tasks 2 and 4).
- Text left in the field when another project is opened: it is emptied, so it cannot be linked to the wrong project (Task 4).

---

### Task 0: Branch and documents

- [ ] `git switch -c workspace`
- [ ] Check `git diff docs/plans/README.md` holds only the lines about `workspace.md`, then commit `docs/plans/README.md`,
  `docs/plans/workspace.md` and `docs/plans/workspace-stage1.md` as `docs: the workspace design and its first plan`.

---

### Task 1: The name and the record

**Files:**
- Create: `crates/projects/src/repository.rs` (with its tests)
- Modify: `crates/projects/src/lib.rs`, `model.rs` (field, `FORMAT`, `Invalid`), `service.rs:163` (new records), `agent.rs`, `join.rs`, `permission.rs` (test constructors), `README.md` of `crates/projects/src`

**Interfaces:**
- Produces: `repository::parse(input: &str) -> Option<String>`; `Project.repository: Option<String>` (`#[serde(default)]`); `Invalid::Repository` with the message `a repository is owner/name on github.com, or its address`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn every_way_of_naming_a_repository_becomes_owner_and_name() {
    for typed in [
        "acme/charts",
        "  acme/charts  ",
        "https://github.com/acme/charts",
        "http://github.com/acme/charts/",
        "https://github.com/acme/charts.git",
        "https://someone:ghp_secret@github.com/acme/charts.git",
        "git@github.com:acme/charts.git",
        "ssh://git@github.com/acme/charts",
    ] {
        assert_eq!(parse(typed).as_deref(), Some("acme/charts"), "{typed}");
    }
    assert_eq!(parse("Acme-1/a.b_c-d").as_deref(), Some("Acme-1/a.b_c-d"));
}

#[test]
fn anything_that_could_point_elsewhere_is_refused() {
    let long_owner = format!("{}/x", "a".repeat(40));
    let long_name = format!("x/{}", "a".repeat(101));
    for typed in [
        "", "acme", "acme/", "/charts", "acme/..", "../charts", "acme/.", "acme/..git",
        "acme/charts/pulls", "https://github.com/acme/charts/tree/main",
        "acme/charts?per_page=1", "acme/charts#x", "acme/%2e%2e", "acme/ch arts",
        "ac_me/charts", "acme\\charts", "acmé/charts",
        "https://gitlab.com/acme/charts", "https://github.com.evil.test/acme/charts",
        "https://evil.test/github.com/acme/charts", "https://github.com@evil.test/acme/charts",
        long_owner.as_str(), long_name.as_str(),
    ] {
        assert_eq!(parse(typed), None, "{typed}");
    }
}
```

In `model.rs`:

```rust
#[test]
fn a_record_from_format_two_reads_with_no_repository() {
    let old = serde_json::json!({
        "format": 2, "id": "p", "slug": "old-one", "name": "Old", "summary": "",
        "visibility": "public", "lifecycle": "active", "join_policy": "approval",
        "policy": {}, "policy_version": 1, "revision": 1,
    });
    let read: Project = serde_json::from_value(old).expect("reads");
    assert_eq!(read.repository, None);
}
```

- [ ] **Step 2:** Run `cargo test -p vivianne-projects`. Expected: fails to compile, `parse` and `repository` not found.
- [ ] **Step 3: Implement.** Trim; strip one of the prefixes `https://`, `http://` (then drop `user[:password]@` from the host part, and require the host to equal `github.com`), `ssh://git@github.com/`, `git@github.com:`; strip one trailing `/` and `.git`; require exactly two segments that meet the constraints. No URL crate.
- [ ] **Step 4:** Run `cargo test -p vivianne-projects` and `cargo check --workspace --all-targets`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(projects): a project record can name a GitHub repository`.

### Task 2: Setting it, under the rules

**Files:**
- Modify: `crates/projects/src/service.rs`, `scenarios.rs`, `wire.rs`, `crates/hub/src/api.rs` (`refused` matches every
  `Error`, so `Error::Newer` answering 409 is added here), `docs/plans/projects.md` section 7 (format 3; a newer record
  is now refused)

**Interfaces:**
- Consumes: Task 1.
- Produces: `Projects::set_repository(&self, call: &Call, id: &ProjectId, revision: u64, repository: Option<&str>) -> Result<Project, Error>`; `Error::Newer` ("this project was saved by a newer version and is left as it is"); `wire::SetRepository { revision: u64, #[serde(default)] repository: Option<String> }`.

- [ ] **Step 1: Write the failing scenario** (add it to `scenarios::all`, so every store runs it)

```rust
fn only_the_owner_links_a_repository<S: Store>(store: &S) {
    let id = project(store, Visibility::Public);
    add(store, &id, "ada", Role::Admin);
    let projects = service(store);
    let now = |user| projects.view(&call(user), &id).expect("seen");
    let revision = now("owner").revision;
    assert_eq!(
        projects.set_repository(&call("ada"), &id, revision, Some("acme/charts")),
        Err(Error::Denied(Denied::Role))
    );
    assert_eq!(
        projects.set_repository(&call("owner"), &id, revision, Some("nonsense")),
        Err(Error::Invalid(Invalid::Repository))
    );
    let linked = projects
        .set_repository(&call("owner"), &id, revision, Some("https://github.com/acme/charts.git"))
        .expect("linked");
    assert_eq!(linked.repository.as_deref(), Some("acme/charts"));
    assert_eq!((linked.revision, linked.format), (revision + 1, FORMAT));
    assert!(!searchable(&linked).contains("acme"));
    assert_eq!(
        projects.set_repository(&call("owner"), &id, revision, None),
        Err(Error::Store(StoreError::Conflict))
    );
    let log = projects.audit_log(&call("owner"), &id).expect("read");
    assert!(log.iter().any(|e| e.action == "project.repository"));
    assert_eq!(
        projects.set_repository(&call("owner"), &id, linked.revision, None).map(|p| p.repository),
        Ok(None)
    );
}
```

Two more scenarios:

- `an_archived_project_keeps_its_repository`: after `set_lifecycle(Archived)`, `set_repository` is
  `Err(Error::Denied(Denied::Lifecycle))`.
- `a_newer_record_is_not_rewritten`: on its own active project, write the record back with `format: FORMAT + 1` through
  `store.commit(vec![], vec![Write::Project(newer)], vec![])`. Then `edit_listing`, `set_visibility(Private)`,
  `set_lifecycle(Archived)` (a change of state: the same state returns early) and `set_repository` each return
  `Err(Error::Newer)`, and the stored record is unchanged.

- [ ] **Step 2:** Run `cargo test -p vivianne-projects`. Expected: compile error, `set_repository` not found.
- [ ] **Step 3: Implement.** `set_repository` follows `edit_listing`: `allowed(.., ConnectRepository)`, revision check, `repository::parse`, `format = FORMAT`, `revision += 1`, event details `("to", name or "none")`. A private `writable(&Project) -> Result<(), Error>` is called in all four methods that rewrite an existing record, after the authorization check.
- [ ] **Step 4:** Run `cargo test -p vivianne-projects` and `cargo check --workspace --all-targets`. Expected: all pass.
- [ ] **Step 5:** Commit `feat(projects): the owner links the repository`.

### Task 3: The route and the client

**Files:**
- Modify: `crates/hub/src/api.rs` (`project_route`), `api_tests.rs`, `crates/hub-client/src/lib.rs`, `tests.rs`, `docs/cli-shape.md` (the viv-hub table)

**Interfaces:**
- Consumes: Task 2.
- Produces: `PUT /v1/projects/{id}/repository` with `revision`, `repository?`; `Client::set_repository(&self, id: &ProjectId, revision: u64, repository: Option<&str>) -> Result<Project, Error>`.

- [ ] **Step 1: Write the failing test** in `api_tests.rs`

```rust
#[test]
fn the_repository_is_the_owners_to_set_and_only_members_see_it() {
    let hub = Hub::new();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "demo");
    let path = format!("/v1/projects/{id}/repository");
    let to = json!({ "revision": 2, "repository": "acme/charts" });
    assert_eq!(hub.send(&ann, "PUT", &path, &to).status, 403);
    let done = hub.send(&owner, "PUT", &path, &to);
    assert_eq!((done.status, &done.body["repository"]), (200, &json!("acme/charts")));
    assert_eq!(hub.send(&owner, "PUT", &path, &to).status, 409);
    let bad = json!({ "revision": 3, "repository": "https://evil.test/a/b" });
    assert_eq!(hub.send(&owner, "PUT", &path, &bad).status, 400);
    let outsider = hub.send(&ann, "GET", &format!("/v1/projects/{id}"), &json!({}));
    assert_eq!(outsider.status, 200);
    assert!(!outsider.body.to_string().contains("acme"));
}
```

In `crates/hub-client/src/tests.rs`, one test that sets then clears the name through `Client` and reads it back from `Client::project` as `Seen::Record`.

- [ ] **Step 2:** Run `cargo test -p vivianne-hub -p vivianne-hub-client`. Expected: the hub test fails with 404; the client test fails to compile.
- [ ] **Step 3: Implement** the route beside `("PUT", ["lifecycle"])`, the client method beside `set_visibility`, and the table row.
- [ ] **Step 4:** Run the same command. Expected: all pass. Also `cargo clippy -p vivianne-hub --features postgres --all-targets -- -D warnings`: clean for the files touched.
- [ ] **Step 5:** Commit `feat(hub): a route and client call for the project's repository`.

### Task 4: The field in the app

**Files:**
- Modify: `crates/shell/src/explore/mod.rs` (`repository_input`), `detail.rs` (settings and overview), `manage.rs` (actions), `list.rs` (empty it with the other inputs), `flow_tests.rs`, `README.md`

**Interfaces:**
- Consumes: Task 3.
- Produces: `ExploreView::link_repository(&mut self, cx)`, `ExploreView::unlink_repository(&mut self, cx)`; stage 2 reads `Project.repository` from `Open.record`.

- In Settings, shown only when `allowed(open, Permission::ConnectRepository)`: the label `GitHub repository`, the input (placeholder `owner/name`), `Link`; when one is linked, its name and `Unlink`.
- Enter in the input does what `Link` does.
- Text that `repository::parse` refuses sets `problem` to `Invalid::Repository`'s message and sends nothing.
- Success notices: `Repository linked.` and `Repository unlinked.`
- Overview, members only: `Repository: owner/name` as plain text (no link), shown only when
  `repository::parse` gives the record's value back unchanged: the app checks what a service sends before using it. An owner with none sees `Link a repository in Settings.`
- Both act on `open.record`'s `revision`; with no record they do nothing.

- [ ] **Step 1: Write the failing test** in `flow_tests.rs`, `an_owner_links_and_unlinks_a_repository`: make and publish a project as the existing flow test does; set `repository_input` to `https://evil.test/a/b`, call `link_repository`, assert `problem` is the message and the record's `repository` is `None`; set it to `https://github.com/acme/charts`, link, `run_until_parked`, assert `Some("acme/charts")` and the notice; unlink, assert `None`. Then type into the input, open the directory and the project again, draw, and assert the input is empty.
- [ ] **Step 2:** Run `cargo test -p vivianne-shell explore`. Expected: compile error, `repository_input` not found.
- [ ] **Step 3: Implement**, using `ui::field` and the existing `change` helper.
- [ ] **Step 4:** Run `cargo test -p vivianne-shell explore`. Expected: all pass.
- [ ] **Step 5: Check everything.** `cargo test --workspace`; `bash scripts/check-boundaries.sh`; `cargo clippy -p vivianne-projects -p vivianne-hub -p vivianne-hub-client -p vivianne-shell --all-targets -- -D warnings` and `rustfmt --edition 2024 --check` on the touched files, comparing with `projects` since both fail there already: no new finding in files this plan touched. Start a debug build of the app and confirm it stays up.
- [ ] **Step 6:** Commit `feat(shell): link a repository from a project's settings`.

**Not covered by tests:** how the field looks. A person checks it in the app against a `viv-hub` built from this branch.
