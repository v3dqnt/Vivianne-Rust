# 14 - Refs, branches, remotes, registry, worktrees, project files (GitHalo survey)

Source root: `C:/Users/v3dqn/Work/0901/githalo/` (paths below are relative to it).
Manifest: 18 files under `client/src/`. Line counts and read coverage are in section 9.

## 1. What this slice does

The engine layer for everything that changes refs or the repository itself:

- Branch list snapshot (local, remote-tracking, tags) and branch mutations: create, switch, rename, delete, set upstream, check out a remote branch, delete a remote branch.
- Single-ref remote Pull and Push: a preview is computed first, the user confirms, then the preview is re-verified and the operation runs. Pull can fast-forward, merge or rebase. Push can use force-with-lease or stop at a chosen commit.
- Cherry-pick, merge and rebase state machines (files 6, 7, 14 below).
- Repository admin, the saved registry database (repo list), linked worktrees, nested repositories, and project file listing, search and ignore logic.

```mermaid
flowchart TD
  BO[branch_ops.rs<br/>snapshot + local branch CRUD] --> RM[branch_ops/remote.rs<br/>preview + run Pull/Push]
  RM --> REC[branch_ops/remote/recovery.rs<br/>fast-forward rollback]
  BO --> SY[branch_ops/sync.rs]
  BO --> TL[branch_ops/tag_locations.rs]
  BO --> WT[worktree.rs]
  RM --> MO[merge_ops.rs]
  CP[cherry_pick.rs] --> MO
  RB[rebase_ops.rs] --> MO
  RA[repo_admin.rs] --> RG[registry.rs + registry/tests.rs]
  NE[nested.rs] --> RG
  PF[project_files.rs] --> PFD[project_files/document.rs]
  PF --> PFG[project_files/git_paths.rs]
  PF --> PFI[project_files/ignored.rs]
  PF --> PFS[project_files/search.rs]
```

## 2. Files

### 2.1 client/src/branch_ops.rs (830 lines)

Purpose: explicit local branch operations and the branch snapshot that the UI reads. Declares submodules `remote`, `sync`, `tag_locations` (lines 17-19) and re-exports the remote API (21-25).

Main types and functions:
- `WorktreeState` (33-38): target, identity, current branch ref, HEAD oid. Used as the guard for every mutation.
- `WorktreeState::read` (41-67): reads `symbolic-ref --quiet HEAD`, then ref/commit oids. Rejects HEAD that points outside `refs/heads/` (48-50).
- `WorktreeState::verify` (69-74) and `reread` (76-82): fail with the STALE message when the worktree or branch moved.
- `WorktreeState::command` / `remote_command` (84-90): build git commands rooted at the worktree.
- `LocalBranch`, `RemoteBranch`, `TagBranch` (93-125): row structs. `ahead`, `behind`, `upstream_gone`, `worktree_path`.
- `BranchSnapshot` (127-137) with accessors (140-219). `local_branch` does a binary search by reference bytes (158-168).
- `BranchSnapshot::quick_branches` (171-212): merges up to four priority rows (current, preview, selected, filter) with the pre-ranked candidates, sorted, deduped, truncated to 4.
- `pull_candidate` (223-231): has upstream, upstream not gone, and either checked out here or not checked out elsewhere.
- `ranked_branches` (235-255): keeps the top 4 candidates by behind (pull) or ahead (push) with bounded insertion.
- `read_branches` (257-364): one `for-each-ref` call (262-272) with LC_ALL=C and a NUL-separated format; builds the branch, remote and tag lists and a SHA-256 tag fingerprint (278-279, 343-345, 361).
- `create_branch` (366-421): name checks (372-374), `check-ref-format --branch` (377-383), `switch --no-track --create` or `branch --no-track` (395-400), and a diagnostic if the ref was created by a concurrent process (405-419).
- `switch_branch` (423-461): rejects `-` and `@` names (430-432), verifies the branch oid (435-437), runs `switch`.
- `create_branch_at_commit` (464-472): re-reads the snapshot, then calls `create_branch`.
- `rename_branch` (475-519): `branch -m --` after checks (485-509).
- `delete_branch` (522-562): refuses the current branch (534-536) and any branch checked out in a linked worktree (537-542); `-D` when forced, `-d` otherwise (546).
- `list_remote_branches` (565-604): remote-tracking short names, excluding `<remote>/HEAD`.
- `configured_remotes` (607-623) and `split_remote_branch` (625-634): longest-remote-name prefix match.
- `set_branch_upstream` (637-677): `branch --set-upstream-to=` or `--unset-upstream`.
- `checkout_remote_branch` (680-723): `switch --track --create`.
- `delete_remote_branch` (726-754): `push -- <remote> :refs/heads/<branch>`, with low-speed limits (737-746).
- `switch_command` (756-763): `switch --no-guess --no-overwrite-ignore --no-recurse-submodules`.
- `exact_ref_oid` (765-774), `optional_os` (776-778), `parse_upstream_track` (781-803), `operation_failure` (805-814).
- Tests (816-830): `parses_upstream_track_variants`.

Who calls these (grep to confirm in the port): UI call sites are in the shell and the Git tab, outside this manifest. `read_branches` is the entry point for the snapshot; `create_branch`, `switch_branch`, `delete_branch`, `rename_branch`, `set_branch_upstream`, `checkout_remote_branch`, `delete_remote_branch` are the mutation entry points.

### 2.2 client/src/branch_ops/remote.rs (1575 lines)

Purpose: resolve the configured upstream or push target, preview a single-ref Pull or Push, and run it with progress, verification and cleanup.

Main types and functions:
- `RemoteProgress` (25-29): throttled progress snapshot (percent, detail).
- `RemoteOperation` (32-35): Pull or Push.
- `PullStrategy` (38-63): FastForwardOnly (default), Merge, Rebase. Labels and descriptions are localized (46-61).
- `PushOptions` (66-69): `force_with_lease`, `up_to_oid`.
- `RemotePreview` (72-137): the immutable preview (kind, state, branch, oid, remote, remote ref, endpoint, tracking ref, expected tracking oid, outgoing commits). Accessors 88-136.
- `RemoteOutcome` (140-150): Pulled, PulledWithConflict, Pushed.
- `RemoteFailure` (153-174): message plus optional fetched info; `From<String>` for `Box<RemoteFailure>`.
- `RemoteEndpoint` (176-190): url, display (credentials removed), pack override (`uploadpack` or `receivepack`). Debug prints display only.
- `preview_pull` / `preview_pull_branch` / `preview_pull_for_branch` (192-254): resolves upstream (203-229), fetches the remote name, computes tracking oid and whether history diverged (232-239).
- `preview_push` / `preview_push_branch` / `preview_push_for_branch` (256-349): resolves pushremote, pushdefault, `.push` refspecs; refuses `.` and mirror remotes (281-286); computes up to 7 outgoing commits (312-334).
- `resolve_target_branch` (351-386) and `checked_out_worktree_for_branch` (388-416).
- `is_ancestor` (418-427): `merge-base --is-ancestor`, exit 0 and 1 are normal.
- Helpers: `checked_out_branch` (429), `branch_name` (440), `branch_key` / `remote_key` / `config_key` (449-462), `preferred_config` (464), `config_bool` (468), `fetch_remote` (479), `upstream_ref` (495), `default_push_ref` (512-550, handles push.default modes), `configured_push_ref` (552-610, refspec rules), `remote_endpoint` (612-650), `display_url` (652-671), `tracking_ref` (673-728), `check_ref` (730-739), `direct_ref` (741-754), `optional_tracking_oid` (756-765).
- Entry points: `run_remote` (767-773), `run_remote_with_options` (775-782), `run_remote_with_progress` (784-797).
- `verify_preview` (799-815): recomputes the preview and fails if it changed.
- `integrate_pull` (822-838), `fast_forward_non_current` (840-889), `integrate_pull_merge` (891-929), `integrate_pull_rebase` (931-976).
- `run_pull` (978-1070): temporary ref `refs/githalo/pull/<id>` (1007), fetch, update tracking ref, integrate, delete temp ref (1037-1042), combine errors (1043-1068).
- `integrate_stage_label` (1072-1080), `fetch_for_pull` (1082-1140), `update_tracking_ref` (1142-1180, compare-and-swap with zero oid).
- `run_push` (1182-1280): optional up-to commit with ancestor check (1188-1204), force-with-lease (1225-1237), `--no-force`, `--no-mirror`, `--no-follow-tags`, receive-pack (1238-1258), error detail from porcelain stdout (1262-1276).
- `run_streaming_progress` (1288-1375): reads stdout on a thread, parses stderr progress, keeps an error tail capped at 64 KiB (1283, 1330-1340).
- `parse_git_progress_line` (1379-1415): English git progress labels mapped to localized labels.
- `push_url_override` (1424-1438) and `pin_endpoint` (1440-1488): probe `remote get-url --push --all` and pin the endpoint against insteadOf rewrites. `command_config` (1490), `use_stored_history` (1494-1506: disables replace refs and grafts), `redact_error` (1508-1514), `operation_id` (1516-1524).
- Tests (1526-1575).

Who calls these: `branch_ops.rs` re-exports (21-25); `branch_ops/recovery.rs` uses `branch_key`, `branch_name`, `command_config`, `use_stored_history`; the UI calls the preview and run functions (outside this manifest).

### 2.3 client/src/branch_ops/remote/recovery.rs (206 lines)

Purpose: undo a fast-forward pull when the merge fails, but only when the index and working tree show exactly the changes made before the pull.

- `fast_forward` (15-60): captures `LocalChanges` (19), runs `merge --ff-only --no-autostash --no-overwrite-ignore -- <oid>` (32-39), and on failure calls `recover` and builds a message.
- `recover` (62-105): compares the changes again; only if the checkout is at the incoming tree does it run `read-tree -m -u <incoming> <old>` (88-99) to roll back the checkout.
- `describe_unrestored` (107-139): builds the text that says HEAD, index and worktree state after a failed recovery.
- `LocalChanges` (141-156): two fingerprints, index (`diff --cached --raw`) and worktree (`diff --patch`).
- `diff_command` (158-171): `--no-ext-diff --no-textconv --no-renames`, submodule short.
- `fingerprint` (173-206): streams diff stdout through `DefaultHasher` on a thread and counts bytes; errors are returned as text.

Who calls these: `remote.rs:834` (`fast_forward`).

## 3. Features

Slice 14 IDs. Each item is one distinct behaviour seen in the code.

Branch snapshot and reads
- [ ] 14-001 See all local branches, remote-tracking branches and tags with ahead/behind, upstream, and the worktree that has each branch checked out: branch_ops.rs:257-364
- [ ] 14-002 Current branch is always listed first in quick menus: branch_ops.rs:171-212, 199-208
- [ ] 14-003 Quick menus show at most four rows, merged from current, preview, selected, filter and the best-ranked candidates: branch_ops.rs:171-212, 235-255
- [ ] 14-004 Local branch lookup by exact full reference (binary search), not by the lossy short label: branch_ops.rs:156-168
- [ ] 14-005 Symbolic refs (for example `origin/HEAD`) are skipped in the snapshot: branch_ops.rs:300-302, 324-326
- [ ] 14-006 Tag fingerprint (SHA-256) lets the UI detect tag changes: branch_ops.rs:278-279, 343-345, 361
- [ ] 14-007 Detached HEAD is reported as "no branch": branch_ops.rs:53, 56-60

Branch mutations
- [ ] 14-008 Create a branch from HEAD or from an explicit full commit id: branch_ops.rs:366-421, 464-472
- [ ] 14-009 Create a branch and switch to it in one step (no tracking): branch_ops.rs:396-397
- [ ] 14-010 Refuse empty names, names starting with `-`, and the name `@`: branch_ops.rs:372-374
- [ ] 14-011 Refuse a start point that is not a full commit id: branch_ops.rs:387-389
- [ ] 14-012 Clear error when a branch with the name already exists, with its oid, and when it was created by someone else at the same moment: branch_ops.rs:405-419
- [ ] 14-013 Switch to a local branch (no guessing, no overwrite of ignored files, no submodules): branch_ops.rs:423-461, 756-763
- [ ] 14-014 Refuse to switch to a branch named `-` or `@` (git shorthand): branch_ops.rs:430-432
- [ ] 14-015 Rename a local branch, after checking the new name and that it does not exist: branch_ops.rs:475-519
- [ ] 14-016 Refuse to rename to the same name: branch_ops.rs:504-506
- [ ] 14-017 Delete a local branch safely (`-d`, fails if unmerged): branch_ops.rs:522-562
- [ ] 14-018 Force delete a local branch (`-D`), with a separate error message: branch_ops.rs:546-559
- [ ] 14-019 Refuse to delete the checked-out branch: branch_ops.rs:534-536
- [ ] 14-020 Refuse to delete a branch checked out in another linked worktree and show that worktree path: branch_ops.rs:537-542
- [ ] 14-021 Set the upstream of a local branch to a chosen remote branch: branch_ops.rs:637-677
- [ ] 14-022 Unset the upstream of a local branch: branch_ops.rs:661-665
- [ ] 14-023 Check out a remote-tracking branch as a new local tracking branch: branch_ops.rs:680-723
- [ ] 14-024 Refuse to check out a remote branch if a local branch with that name exists: branch_ops.rs:709-711
- [ ] 14-025 Delete a branch on the remote (`push --delete`): branch_ops.rs:726-754
- [ ] 14-026 Remote-branch list (short names) for menus, excluding `<remote>/HEAD`: branch_ops.rs:565-604, 324-326

Stale-state guards
- [ ] 14-027 Every mutation re-reads HEAD and the branch tip, and refuses with a "changed, refresh" message if either moved: branch_ops.rs:41-82, 376, 391, 434-437, 490-493, 533-545, 648-651, 695-698
- [ ] 14-028 A branch whose checkout moved to another worktree is detected by identity change: branch_ops.rs:78-80

Remote Pull and Push
- [ ] 14-029 Preview a Pull of the current branch: upstream, remote, whether history diverged: remote.rs:192-254, 232-239
- [ ] 14-030 Preview a Pull of a non-current branch: remote.rs:196-201, 208-215
- [ ] 14-031 Refuse a Pull of a branch checked out in another worktree (unless that is this worktree): remote.rs:364-384
- [ ] 14-032 Preview a Push of the current or chosen branch with its push target (pushremote, pushdefault, push refspecs): remote.rs:256-349
- [ ] 14-033 Show up to seven commits that would be pushed: remote.rs:312-334
- [ ] 14-034 Refuse a Push to the local repository (`.`), a mirror remote, or a non-branch target: remote.rs:281-286, 299-301
- [ ] 14-035 Choose the push target by `push.default` mode (current, simple, upstream/tracking, matching, nothing): remote.rs:512-550
- [ ] 14-036 Refuse a `push.default=matching` and `nothing` setting with a clear message: remote.rs:541-544
- [ ] 14-037 Honour explicit `remote.<name>.push` refspecs including `^` exclusions and `*` wildcards; refuse force (`+`) rules: remote.rs:552-610
- [ ] 14-038 Pull strategy choice: fast-forward only (default), merge, or rebase with autostash: remote.rs:37-43, 817-838
- [ ] 14-039 Merge pull with `--no-edit`, merge options reset and no editor: remote.rs:891-929
- [ ] 14-040 Rebase pull with autostash and no editor: remote.rs:931-976
- [ ] 14-041 A pull that stops with conflicts is reported as a conflict outcome, not a failure: remote.rs:911-924, 956-960, 994-998
- [ ] 14-042 A rebase whose autostash pop conflicts is reported with its own message: remote.rs:961-971
- [ ] 14-043 Update a non-current branch by fast-forward with `update-ref` (no checkout): remote.rs:840-889
- [ ] 14-044 Refuse to update a diverged non-current branch and say so: remote.rs:885-888
- [ ] 14-045 Fetch the Pull source into a temporary ref, then update the tracking ref only if it still has the observed value: remote.rs:1007, 1013-1036, 1142-1180
- [ ] 14-046 The temporary pull ref is always removed, and a cleanup failure is reported alongside the result: remote.rs:1037-1068
- [ ] 14-047 Push with force-with-lease using the tracking oid frozen at preview time, never an unprotected force: remote.rs:1225-1237, 1229-1236
- [ ] 14-048 Push up to a chosen commit only when that commit is an ancestor of the current branch head: remote.rs:1188-1204
- [ ] 14-049 Push refuses a non-full commit id: remote.rs:1190-1192
- [ ] 14-050 Push never follows tags, never mirrors, never prunes, never recurses into submodules: remote.rs:1244-1247
- [ ] 14-051 Remote failure message includes the server's per-ref reason when git reports one: remote.rs:1260-1276
- [ ] 14-052 Verify the whole preview is still current before running (network work can take long): remote.rs:799-815, 1015
- [ ] 14-053 Show connection, fast-forward, merge or rebase stage labels during the run: remote.rs:1009-1012, 1031-1034, 1072-1080, 985-987
- [ ] 14-054 Throttled progress (about 120 ms), with percentages for Git stages: remote.rs:1282, 1316-1328, 1379-1415
- [ ] 14-055 Progress lines are localized and numbers are compact (middle dot separators): remote.rs:1404-1410
- [ ] 14-056 Remote URLs shown to the user have credentials and query removed: remote.rs:652-671, 132-136
- [ ] 14-057 Error and progress text is redacted for URLs before display: remote.rs:1508-1514, 1134-1137, 1268-1277, 748-751 (branch_ops.rs)
- [ ] 14-058 Remote URL is pinned so no `insteadOf` rewrite applies a second time: remote.rs:1440-1461
- [ ] 14-059 Push checks the remote URL before any network traffic to avoid pushing twice: remote.rs:1463-1482, 1424-1438
- [ ] 14-060 Mirror setting is forced off for the run: remote.rs:1486
- [ ] 14-061 Replace refs and grafts are ignored for fast-forward checks: remote.rs:1494-1506
- [ ] 14-062 Transport speed guard (abort after 30 s under 1000 bytes/s) for fetch, push and remote branch delete: remote.rs:1095-1097, 1217-1219; branch_ops.rs:739-741
- [ ] 14-063 Custom upload-pack and receive-pack commands from remote config are honoured: remote.rs:639-649, 1116, 1252-1254
- [ ] 14-064 Error output from git is kept to the last 64 KiB: remote.rs:1283, 1330-1340

Fast-forward recovery
- [ ] 14-065 Failed fast-forward pull is rolled back when the checkout moved and local changes are unchanged: recovery.rs:15-105
- [ ] 14-066 If rollback is not safe, the message explains the HEAD, index and worktree state: recovery.rs:107-139
- [ ] 14-067 Local-change fingerprint compares index and worktree before and after: recovery.rs:141-171

Cross-cutting
- [ ] 14-068 Empty or invalid branch and remote names are rejected: branch_ops.rs:372-374, 485-502, 690-707, 731-735
- [ ] 14-069 Ref names are checked with `git check-ref-format`: branch_ops.rs:377-383, 494-499, 699-707; remote.rs:730-739
- [ ] 14-070 Tracking refs must be fully qualified and must not hit local ref namespaces (heads, tags, replace, bisect, rewritten, worktree): remote.rs:730-739, 682-723 (check at 708-723)
- [ ] 14-071 Symbolic tracking refs are refused: remote.rs:741-754
- [ ] 14-072 A pull with a remote named `.` (local upstream) skips the network: remote.rs:983-999, 217-219

## 4. UI

This manifest has no UI code. The types it returns (snapshot rows, previews, progress snapshots, outcomes, failures) are what the UI renders. The UI lives in the GitHalo shell, outside this slice.

## 5. Child processes and network

All commands run `git` through `crate::git` helpers (`run`, `checked`, `read_command`, `worktree_command`, `worktree_command_for_remote`, `git_spawn`). Their timeout and output caps are defined outside this manifest (see section 8).

| Where | Git arguments (exact) | Timeout | Output cap | Cancel | Untrusted input guard |
|---|---|---|---|---|---|
| branch_ops.rs:44 | `symbolic-ref --quiet HEAD` | none here | none here | none | ref name must start with `refs/heads/` (48) |
| branch_ops.rs:262-272 | `for-each-ref --sort=refname --format=... -- refs/heads/ refs/remotes/ refs/tags/` (LC_ALL=C) | none here | unbounded | none | NUL-split fields, strict record checks (281-298) |
| branch_ops.rs:378 | `check-ref-format --branch <name>` | none | none | none | output must equal input (381) |
| branch_ops.rs:397 / 399 | `switch --no-guess --no-overwrite-ignore --no-recurse-submodules --create ... -- <start>` or `branch --no-track -- <name> <start>` | none | none | none | name must not start with `-` (372) |
| branch_ops.rs:439 | `switch ... -- <name>` | none | none | none | `--` separator |
| branch_ops.rs:510-514 | `branch -m -- <old> <new>` | none | none | none | checks above (487-509) |
| branch_ops.rs:549 | `branch -d|-D -- <name>` | none | none | none | `--` separator |
| branch_ops.rs:569-577 | `for-each-ref ... -- refs/remotes/` | none | unbounded | none | field checks |
| branch_ops.rs:609-611 | `remote` | none | unbounded | none | lines trimmed |
| branch_ops.rs:653-664 | `branch --set-upstream-to=<name> --` or `branch --unset-upstream --` | none | none | none | trimmed, non-empty |
| branch_ops.rs:713-715 | `switch ... --track --create <local> -- <remote ref>` | none | none | none | name check |
| branch_ops.rs:737-746 | `-c http.lowSpeedLimit=1000 -c http.lowSpeedTime=30 push -- <remote> :refs/heads/<branch>` | 30 s low-speed | output via `failure()` | none | remote and branch trimmed; not `check-ref-format` checked (see section 7) |
| branch_ops.rs:765-772 | `show-ref --verify --hash --` | none | none | none | oid validated (773) |
| remote.rs:211-215 | config reads (`branch.<n>.merge`), `check-ref-format` | none | none | none | refs must start with `refs/` (732) |
| remote.rs:262-287 | config reads (`branch.<n>.pushremote`, `remote.pushdefault`, `remote.<n>.mirror`, `remote.<n>.push`) | none | none | none | refusals at 281, 284 |
| remote.rs:312-326 | `log -7 --no-show-signature --no-notes --format=%H%x09%s <base>..<oid> --` | none | 7 commits | none | errors turned into None (326) |
| remote.rs:418-427 | `merge-base --is-ancestor <a> <d>` (stored history) | none | none | none | exit codes 0 and 1 only |
| remote.rs:469-471 | `config --bool --get --` | none | none | none | exit codes 0, 1 |
| remote.rs:483-486 | `remote` | none | unbounded | none | single line check (487-491) |
| remote.rs:617-633 | `remote get-url [--push --all] --` | none | none | none | single valid URL (635-637) |
| remote.rs:742-745 | `symbolic-ref --quiet --no-recurse <ref>` | none | none | none | exit codes |
| remote.rs:863-868 | `update-ref --no-deref -m "pull: fast-forward" -- <ref> <new> <old>` | none | none | none | compare-and-swap |
| remote.rs:903-913 | `-c branch.<n>.mergeoptions= -c core.editor=true -c submodule.recurse=false merge --no-edit --no-overwrite-ignore -- <oid>` (env GIT_EDITOR=true, LC_ALL=C) | none | none | none | oid from preview |
| remote.rs:936-949 | `-c core.editor=true -c submodule.recurse=false rebase --autostash -- <oid>` (env GIT_EDITOR, GIT_SEQUENCE_EDITOR=true) | none | none | none | oid from preview |
| remote.rs:963 | `ls-files --unmerged -z --` | none | none | none | ignored on error |
| remote.rs:1087-1121 | `-c http.lowSpeedLimit=1000 -c http.lowSpeedTime=30 fetch --progress --porcelain --no-tags --no-prune --no-prune-tags --no-recurse-submodules --no-update-head-ok --no-auto-maintenance --no-write-commit-graph --no-write-fetch-head --refmap= --upload-pack <pack-or-git-upload-pack> -- <remote> <ref>:<temp ref> ^refs/... (exclusions)` (env LC_ALL=C) | 30 s low-speed | stderr: progress, error tail up to 64 KiB (1283); stdout unbounded (1300) | none | pinned URL (1440); exclusion refspecs (1123-1131) |
| remote.rs:1157-1168 | `update-ref --no-deref -m "pull: fetch upstream" -- <tracking> <new> <old or zeros>` | none | none | none | compare-and-swap |
| remote.rs:1037-1041 | `update-ref --no-deref -d <temp ref>` | none | none | none | temp ref name from operation_id |
| remote.rs:1193-1197 | `merge-base --is-ancestor <resolved> <head>` | none | none | none | oid validated (1190) |
| remote.rs:1215-1258 | `-c http.lowSpeedLimit=1000 -c http.lowSpeedTime=30 push --progress --porcelain --no-force [--force-with-lease=<ref>:<oid> --force-if-includes | --no-force-with-lease --no-force-if-includes] --no-mirror --no-follow-tags --no-recurse-submodules --no-prune --receive-pack <pack-or-git-receive-pack> -- <remote> <oid>:<ref>` (env LC_ALL=C) | 30 s low-speed | stderr progress, error tail 64 KiB; stdout unbounded | none | pinned URL; probe at 1465-1475 |
| remote.rs:1469-1472 | `remote get-url --push --all --` (probe, local) | none | none | none | Git 2.43 behaviour handled (1425-1438) |
| remote.rs:1295-1300 (reader) | stdout of fetch or push read to end on a thread | none | unbounded | none | n/a |
| recovery.rs:32-39 | `merge --ff-only --no-autostash --no-overwrite-ignore -- <oid>` with `use_stored_history` (replace refs and grafts off), `branch.<name>.mergeoptions=` cleared and `submodule.recurse=false` (22-30) | none | none | none | oid from preview |
| recovery.rs:74-77 | `merge-base --is-ancestor <old> <incoming>` | none | none | none | error if not zero |
| recovery.rs:88-99 | `-c submodule.recurse=false read-tree -m -u <incoming> <old>` (rollback) | none | none | none | Git refuses to overwrite conflicting edits |
| recovery.rs:149-156 | `diff --cached --raw --no-abbrev -z <tree> --` and `diff --full-index --patch <tree> --` | none | streamed, hashed | none | none |

Network: the only network I/O in this slice is the fetch, push and remote-branch delete above (the `git` transports). Endpoint URLs are reported after credential removal (remote.rs:652-671).

Process spawning: `remote.rs:1293` (`git_spawn`), `recovery.rs:177` (`git_spawn`). Stdout and stderr are piped. Stdin is not set here; the child inherits the parent's stdin unless `git_spawn` changes it (unclear, see section 8).

Cancellation: none. No path in this slice can abort a running Pull or Push; `on_progress` only receives updates. A stalled transfer ends only through the 30-second low-speed rule.

### 2.4 client/src/branch_ops/sync.rs (435 lines)

Purpose: read-only comparison of local refs with their upstreams and push targets, for the sidebar status. No write authority.
- Limits (9-12): MAX_REFS 32768, MAX_BRANCHES 4096, MAX_ARG_BYTES 12000, MAX_PUSH_RULES 128.
- `Policy` (105-153): `Policy::read` runs `config --null --get-regexp` (105-137, no timeout); `Policy::command` sets `GIT_NO_LAZY_FETCH=1` and `push.default=current` when simple (143-153).
- `read_refs` (215-313): `for-each-ref --count=MAX_REFS+1`; returns None over the limit.
- `compare_batch` (315-358): batches comparisons by argv bytes.
- `read_summary` (360-435): reuses the previous result for unchanged refs, then compares in batches. Called from `workspace/status.rs:823`.

### 2.5 client/src/branch_ops/tag_locations.rs (335 lines)

Purpose: show which remotes carry each tag, using remote-tag listings that never touch the local tag set.
- Limits (15-18): MAX_BYTES 32 MiB, MAX_NAMES 200k, MAX_LINE 16 KiB, TIMEOUT 15 s.
- `TagRemotes::read` (29-50): `remote -v`; keeps names and a digest only.
- `read_remote_tags` (97-140): `ls-remote --tags` with `GCM_INTERACTIVE=Never` and `credential.interactive=false`, read through `read_bounded` with a live cancel closure; identity and fingerprint re-checked before and after.
- `RemoteTags::parse` (176-239): strict line validation; rejects all-zero oids.
- `local_projection` (241-281).
- Line 210 has a doubled backslash in a byte-string literal. Harmless, noted only.
- Callers: `ui/tag_locations.rs:554`, `ui/tag_locations.rs:851` (test), tests in `tests/integration/branches_panel_ops.rs:259-301`.

### 2.6 client/src/cherry_pick.rs (733 lines)

Purpose: cherry-pick one or many commits with a preview, conflict state, continue, skip and abort.
- `preview` (168-197); `execute` (200-271): `-x` and `-m` mainline checks (218-231).
- `execute_batch` (274-350): oldest first; merge commits refused. Caller `workspace/cherry_pick.rs:210`.
- `mark_resolved` (353-399), `continue_pick` (402-445), `skip_pick` (448-475), `abort_pick` (478-496).
- Private `Checkout` (498-690): `write_command` (518-524; GIT_EDITOR=true, GIT_SEQUENCE_EDITOR=true, `submodule.recurse=false`), `pseudo_ref_oid` (555-573), `ensure_idle` (575-600), `commit_metadata` (645-689).
- Helpers: `verify_status` (692), `has_conflict_markers` (704, uses `conflict_ops`), `join_paths` (708), `command_details` (716), `operation_failure` (726).
- Duplicates the `Checkout` struct also found in `merge_ops.rs` and `rebase_ops.rs` (see section 7).

### 2.7 client/src/merge_ops.rs (663 lines)

Purpose: merge preview, execute, conflict resolution, commit and abort.
- `MergeMode` (28-45): Default, NoFastForward, FastForwardOnly, Squash.
- `read_state` (175-211): MERGE_HEAD or SQUASH_MSG file.
- `preview` (215-259): relation through `is_ancestor`.
- `execute` (262-334): clears `branch.<name>.mergeoptions` (286-294), then `merge --no-edit` plus mode flag and source ref.
- `mark_resolved` (337-376), `commit_merge` (379-417; caller `workspace/repo_ops.rs:941`), `abort_merge` (420-451; `reset --merge` for squash).
- `read_merge_message` (625-632).

### 2.8 client/src/nested.rs (210 lines)

Purpose: find git repositories nested inside a folder.
- `scan_nested_repos(root, max_depth, max_dirs)` (57-144): breadth-first; never follows symlinks (`crate::platform::can_descend`); does not descend into a repo root; skips SKIP_DIRS (12-38) and names starting with `.`.
- Callers: `workspace.rs:1354`, `workspace.rs:2165`, `workspace.rs:2176`; tests at 153-210 (`windows.rs:264` integration).

### 2.9 client/src/worktree.rs (195 lines)

Purpose: value types for a worktree and its sync state.
- `WorktreeId` (8-19, positive i64), `WorktreeTarget` (23-29: id, root, path_revision), `UpstreamConfig` (33-38), `SyncCounts` (42-55), `UpstreamStatus` (59-82), `SyncStatus` (86-107), `SyncSnapshot` (123-126). Tests 128-195.

### 2.10 client/src/rebase_ops.rs (1024 lines)

Purpose: rebase preview, execute, interactive rebase with reword/squash/drop, conflict state, continue/skip/abort.
- Types: `RebaseStatus` (30-76), `RebasePreview` (79-117), `InteractiveRebasePreview` (120-149), `RebaseTodoAction` (152-170), `RebaseOutcome` (179-191).
- `read_state` (199-239), `preview_rebase` (242-278), `execute_rebase` (281-300), `checkout_and_rebase` (303-347), `preview_interactive` (350-387).
- `execute_interactive` (390-511): checks items against preview oids (405-414); writes reword and squash messages to `git_dir/githalo-rebase-msgs/by-oid/<oid>.txt` (444-478); writes `todo.txt`; sets GIT_SEQUENCE_EDITOR to `cp '<todo>' ` (487, 491). Caller `workspace/repo_ops.rs:1321`.
- `mark_resolved` (514-553), `continue_rebase` (556-575), `skip_rebase` (578-590), `abort_rebase` (593-609), `finish_rebase_command` (611-640), `is_autostash_conflict_output` (642-648).
- Private `Checkout` (650-881); `commits_between` (832-880, unbounded `git log`).
- `shell_quote` (913-917); `write_rebase_editor_script` (919-978, a POSIX sh script using sed, awk, wc and cp, written every time, chmod 0700 on unix); `attach_rebase_editor` (980-993, sets GIT_EDITOR to `sh <path>`).

### 2.11 client/src/registry.rs (1234 lines)

Purpose: the saved repository list (groups, repos, worktrees, nested repos, caches, notes) in one SQLite database.
- SCHEMA_VERSION 3 (18); note limit 512 characters (20); SCHEMA_V1 (31-69), MIGRATION_V2 (71-86), MIGRATION_V3 (88-107: nested_repos, nested_preferences, dismissed_nested).
- `Registry::open` (222-264): busy_timeout 5 s, foreign_keys on, WAL, synchronous NORMAL, temp_store MEMORY, migrations in one IMMEDIATE transaction; a newer unknown schema is refused (255, 259).
- `board()` (267-375): read snapshot. Groups (388-496): `delete_group_with_repos` (416-425), `clear_group` (430-464; `None` removes all ungrouped top-level repos).
- Registration (499-556); `unregister` (558-562); `unregister_with_nested` (566-594); nested operations (607-754); `move_member` (756-772).
- `repair_path` (775-802): bumps path_revision, deletes fetch and comparison caches.
- Caches: `record_fetch_success` (806-834), `last_fetch_success` (837-867), `record_comparison` (871-907), `last_comparison` (909-957).
- Helpers: `write_note` (964-977; limit checked before trim), `group_name` (979-985; no max length), `delete_orphan_candidates` (1086-1126), `expand_and_delete_worktrees` (1128-1163), `encode_root` (1165-1170; absolute path required), `encode_os_str` / `read_os_string` (1172-1213; Windows uses UTF-16LE blobs), `encode_fetch_time` / `decode_fetch_time` (1215-1231).
- All SQL is parameterized.
- Callers: `workspace/*`, `ui/repository_note.rs`, `ui/sidebar/order.rs`, `ui/overlay.rs`, `ui/rebase.rs`; exact lines are not recorded in this pass (see section 8).

### 2.12 client/src/registry/tests.rs (945 lines)

Tests for the registry: reopen persistence, group moves and deletes, path repair rejecting stale fetch results, fetch scoping, two instances sharing one registration, expansion toggles across connections, non-UTF-8 paths and refs round trip (unix), refusing a newer schema, v1 to v3 migration, comparison cache scoping, nested repos, `delete_group_with_repos`, `clear_group`, `unregister_with_nested`, repository notes, and the Unicode note limit with an atomic failed registration (lines 1-945).

### 2.13 client/src/repo_admin.rs (1677 lines)

Purpose: clone, init, remotes, linked worktrees, worktree sync and the shared git command builder.
- `clone_repository` (140-145) and `clone_repository_with_proxy` (149-225): rejects a URL starting with `-`; `protocol.file.allow=always` only through `bare_git_command(allow_file)` for explicit local URLs (1355-1365); `--origin` when a custom proxy is used; remote name restored by `restore_clone_remote_name` (245-286). Caller `workspace/repo_ops.rs:1443`.
- `init_repository` (289-324; caller `workspace/repo_ops.rs:1480`).
- Remotes: `list_remotes` (327-357), `add_remote` (360-378), `set_remote_url` (381-419), `remove_remote` (422-433); callers `workspace/repo_ops.rs:1506-1535`.
- Worktrees: `list_worktrees` (436-445), `add_worktree` (449-488; `-b` check; destination through `wsl::worktree_destination` on Windows), `lock_worktree` / `unlock_worktree` (491-522), `remove_worktree` (525-556; refuses the main worktree; `--force` optional), `remove_worktree_with_branch` (559-599; `branch -d/-D`), `prune_worktrees` (1125-1135), `parse_worktrees_porcelain` (1137-1193).
- Metrics: `read_worktree_metrics` (602-676; up to 4 threads, cap 32, cancel closure; caller `workspace/repo_ops.rs:593`), `read_ahead_behind_commits` (678-690; `rev-list --left-right --count`).
- `detect_in_progress_op` (693-724).
- Sync: `preview_worktree_sync` (727-814; `read_incoming_commits` capped at 50), `execute_worktree_sync` (817-949; FF, Rebase, Merge strategies; autostash rebase at 861), `finish_sync_rebase` (951-994), `resolve_sync_base` (996-1023), `probe_ahead_remote_upstream` (1025-1068).
- `Checkout` (1195-1309), `exact_ref_oid` (1311), `commit_oid` (1322-1333).
- `is_explicit_local_url` (1355-1365), `bare_git_command` (1367-1410: strips GIT_DIR, GIT_WORK_TREE, GIT_CONFIG and related variables; GIT_TERMINAL_PROMPT=0; stdin null; low-speed flags; default GIT_SSH_COMMAND with BatchMode and ConnectTimeout=15).
- `operation_failure` (1412-1419), `is_valid_repo_dir_segment` (1426-1433), `infer_repo_dir_name` (1438-1482), `join_clone_destination` (1485-1506), `build_default_clone_destination` (1509-1512), `resolve_picked_clone_destination` (1516-1532).
- Tests 1534-1677 describe expected behaviour (integration: `tests/integration/repo_admin_ops.rs`, `proxy_flow.rs`).

### 2.14 client/src/project_files.rs (1086 lines)

Purpose: file tree, safe reads and writes, editor reads, git status and gutter markers for the project files view.
- MAX_PREVIEW_BYTES 2 MiB (22).
- Paths: `validate_relative` (72-90; rejects non-Normal components; `.git` rejected only as first component, 85-87), `resolve_with_root` (111-122), `resolve_new_target` (155-193), `resolve_existing_nofollow_leaf` (197-222).
- Reads: `children` (224-270), `read_file` (272-275), `read_for_editor` (285-327; caller `workspace/details.rs:1305`), `read_resolved` (329-363; 2 MiB cap, NUL probe over 8 KiB).
- Versions and saves: `FileVersion` (367-391, SHA-256); `ProjectFileSave::write` (414-429; Windows FILE_SHARE_READ at 423); `write_open` (431-465; unix try_lock at 438; hash check, then in-place rewrite).
- Mutations: `create_file` (468-485, create_new), `create_dir` (487-497), `rename_entry` (499-525), `delete_entry` (527-556, remove_dir_all).
- Git: `line_diff_markers` (606-699; `cat-file -e HEAD:<path>`, `git diff -U0 HEAD --` with 512 KiB cap; caller `workspace/details.rs:1369`), `parse_unified_zero_hunks` (701-756), `parse_hunk_header` (758-773), `rollback_hunk_in_text` (777-796), `git_status_map` (799-863; `status --porcelain=v1 -z --untracked-files=normal`, 4 MiB cap; caller `workspace/details.rs:1139`).
- Tests 865-1086.

### 2.15 client/src/project_files/document.rs (90 lines)

- `PreparedDocument::new` (14-26), `normalize_newlines` (29-35), `compute_line_starts` (37-45), `detect_indent_spaces_with_default` (47-90; scans 80 lines, falls back by extension).

### 2.16 client/src/project_files/git_paths.rs (19 lines)

- Re-exports `read_bounded` as `read` (4); unit test stops at a byte limit (4-18).

### 2.17 client/src/project_files/ignored.rs (273 lines)

Purpose: which paths are ignored, for the project tree.
- Limits (9-13): MAX_BATCH 256, MAX_PATH 4096, MAX_INDEX_BYTES 16 MiB, MAX_TRACKED 500k, TIMEOUT 2 s.
- `Tracked::parse` (23-42), `covers` (53-70), `query` (82-133: `check-ignore --no-index --stdin -z`; GIT_LITERAL_PATHSPECS removed; `./` anchoring; `ls-files --cached -z` read once). Tests 135-273.

### 2.18 client/src/project_files/search.rs (752 lines)

Purpose: file name search over the project, with an index from git.
- Constants: QUERY_LIMIT 256 (10), MAX_FILES 300k, MAX_OUTPUT 32 MiB, MAX_TEXT 16 MiB, INDEX_TIMEOUT 8 s, MATCH_TIMEOUT 1 s, IGNORED bit 1<<31.
- QUERY_LIMIT is used by `ui/file_viewer.rs:116` and `:121` (UI, outside this slice). Resolved.
- `FileIndex::read` (161-186): `ls-files -z -t --others --exclude-standard`, plus `--cached --stage --deleted` or `--ignored`. Caller `workspace/file_search.rs:155`.
- `FileIndex::parse` (193-283): skips gitlinks (`160000`) and tag S entries; skips names ending in `/`; `safe_path` (337-347).
- `matches` (285-334): full O(N) scan per query, 1 s timeout, bucketed ranking.
- `PathQuery` (396-498). `original_offsets` (506-532). Tests 534-752.

## 3. Features (continued, 14-073 onward)

Repo admin (repo_admin.rs)
- [ ] 14-073 Clone a repository with an optional branch and destination; refuse a URL starting with `-`: repo_admin.rs:140-225
- [ ] 14-074 Clone through a custom proxy with the remote name kept as `origin`: repo_admin.rs:149-286
- [ ] 14-075 Allow `file://` or local-path clones only for explicit local URLs: repo_admin.rs:1355-1365
- [ ] 14-076 Initialise a repository with an optional first branch name: repo_admin.rs:289-324
- [ ] 14-077 List remotes with fetch and push URLs: repo_admin.rs:327-357
- [ ] 14-078 Add, change and remove remotes (URL changes keep the same name): repo_admin.rs:360-433
- [ ] 14-079 List linked worktrees from the porcelain output: repo_admin.rs:436-445, 1137-1193
- [ ] 14-080 Add a linked worktree on a new or existing branch at a start point: repo_admin.rs:449-488
- [ ] 14-081 Lock and unlock a worktree with an optional reason: repo_admin.rs:491-522
- [ ] 14-082 Remove a linked worktree, optionally forced; refuse the main worktree: repo_admin.rs:525-556
- [ ] 14-083 Remove a worktree and delete its branch (`-d` or `-D`): repo_admin.rs:559-599
- [ ] 14-084 Prune stale worktree records: repo_admin.rs:1125-1135
- [ ] 14-085 Show dirty counts and ahead/behind per worktree, with up to 4 threads and a cancel check: repo_admin.rs:602-690
- [ ] 14-086 Detect an in-progress merge, rebase, cherry-pick or revert in a worktree: repo_admin.rs:693-724
- [ ] 14-087 Preview syncing a worktree with its upstream or a chosen base (fast-forward, rebase or merge), listing up to 50 incoming commits: repo_admin.rs:727-814
- [ ] 14-088 Execute a worktree sync with FF, rebase (autostash) or merge: repo_admin.rs:817-949
- [ ] 14-089 Finish a sync rebase or report its conflict state: repo_admin.rs:951-994
- [ ] 14-090 Pick the sync base from upstream, or from a remote that is ahead: repo_admin.rs:996-1068
- [ ] 14-091 Detect the worktree's real path on Windows and WSL-mapped paths: repo_admin.rs:449-488 (wsl::worktree_destination)
- [ ] 14-092 Build a default clone folder name from the URL and check that each name segment is safe: repo_admin.rs:1426-1532
- [ ] 14-093 Run every admin command with a clean environment (no GIT_DIR, no terminal prompt, no interactive SSH, low-speed limits): repo_admin.rs:1367-1410

Nested repositories (nested.rs)
- [ ] 14-094 Find repositories nested in a folder, up to depth 4 and 4000 folders, without following symlinks: nested.rs:57-144
- [ ] 14-095 Skip build and vendor folders and any hidden folder: nested.rs:12-38, 57-144

Cherry-pick
- [ ] 14-096 Preview cherry-pick of one or many commits: cherry_pick.rs:168-197
- [ ] 14-097 Cherry-pick with `-x` (origin reference) or with a chosen parent for merge commits: cherry_pick.rs:200-271, 218-231
- [ ] 14-098 Cherry-pick a batch oldest first; refuse merge commits in a batch: cherry_pick.rs:274-350
- [ ] 14-099 Mark conflicts resolved, continue, skip or abort a cherry-pick: cherry_pick.rs:353-496
- [ ] 14-100 Refuse to start when the worktree is busy with another operation: cherry_pick.rs:575-600

Merge
- [ ] 14-101 Merge with default, no-fast-forward, fast-forward-only or squash mode: merge_ops.rs:28-45, 262-334
- [ ] 14-102 Read merge or squash state from the git dir: merge_ops.rs:175-211
- [ ] 14-103 Mark merge conflicts resolved, commit the merge with a message, or abort (squash uses reset --merge): merge_ops.rs:337-451
- [ ] 14-104 Clear the branch's saved merge options before a merge: merge_ops.rs:286-294

Rebase
- [ ] 14-105 Preview and run a rebase onto a chosen commit, with optional autostash and optional checkout first: rebase_ops.rs:242-347
- [ ] 14-106 Interactive rebase with pick, reword, squash and drop, checked against the preview: rebase_ops.rs:350-511
- [ ] 14-107 Write reword and squash messages per commit id under the git dir: rebase_ops.rs:444-478
- [ ] 14-108 Continue, skip or abort a rebase; report autostash conflicts with their own text: rebase_ops.rs:556-648
- [ ] 14-109 Show commits between two refs for preview: rebase_ops.rs:832-880 (unbounded, see section 7)

Registry (registry.rs)
- [ ] 14-110 Keep saved repositories in groups; move, rename, delete a group, or delete a group with its repositories: registry.rs:388-496, 756-772
- [ ] 14-111 Register and unregister repositories; unregister also removes nested entries: registry.rs:499-594
- [ ] 14-112 Remember nested repositories and per-nested preferences, and dismissed nested entries: registry.rs:607-754, 88-107
- [ ] 14-113 Repair a repository path and invalidate its caches: registry.rs:775-802
- [ ] 14-114 Store the last fetch time and last comparison per repository: registry.rs:806-957
- [ ] 14-115 Store a repository note of up to 512 characters, checked before trimming: registry.rs:964-977, 20
- [ ] 14-116 Store paths and refs byte-for-byte (Unix bytes, Windows UTF-16LE): registry.rs:1165-1213
- [ ] 14-117 Refuse to open a database written by a newer version: registry.rs:255, 259
- [ ] 14-118 Migrate v1 and v2 databases in one transaction: registry.rs:71-107, 222-264
- [ ] 14-119 Two app instances can share one database (WAL, 5 s busy timeout): registry.rs:222-240; registry/tests.rs

Worktree identity and sync values
- [ ] 14-120 Worktree id is a positive database key; each worktree target carries a path revision: worktree.rs:8-29
- [ ] 14-121 Upstream and sync status values (ahead, behind, gone, etc.): worktree.rs:33-107

Read-only sync and tags
- [ ] 14-122 Compare local refs with upstreams and push targets in batches, reusing earlier results for unchanged refs: sync.rs:215-435
- [ ] 14-123 Refuse a ref listing above 32768 refs or a branch list above 4096: sync.rs:9-12, 215-313
- [ ] 14-124 Show which remotes carry each tag, using `ls-remote --tags` with no prompts and a 15 s limit: tag_locations.rs:15-140
- [ ] 14-125 Reject bad or all-zero oids from remote tag listings: tag_locations.rs:176-239

Project files
- [ ] 14-126 Browse folders in the project with the safe path rules: project_files.rs:72-270
- [ ] 14-127 Refuse a path that escapes the project root, and refuse a symlink as the last part of a path: project_files.rs:111-222
- [ ] 14-128 Read a text file up to 2 MiB and refuse binary files (NUL in first 8 KiB): project_files.rs:272-363
- [ ] 14-129 Detect the file version by hash and refuse to save over a changed file: project_files.rs:367-465
- [ ] 14-130 Create, rename and delete files and folders: project_files.rs:468-556
- [ ] 14-131 Show gutter markers for changed lines against HEAD: project_files.rs:606-773
- [ ] 14-132 Revert one change hunk in the text: project_files.rs:777-796
- [ ] 14-133 Show git status (modified, new, ignored) for the file tree, capped at 4 MiB: project_files.rs:799-863
- [ ] 14-134 Detect indentation and line endings for a document: project_files/document.rs:14-90
- [ ] 14-135 Decide whether a path is ignored, in batches of 256 with a 2 s limit: project_files/ignored.rs:9-133
- [ ] 14-136 Search file names over a git index (tracked, untracked, ignored), with a 300k file cap and a 1 s match limit: project_files/search.rs:10-334

## 4. UI

This slice has no drawing code. The types here are what the UI shows:
- Repo admin: `LinkedWorktreeInfo` (used in `ui/overlay.rs:16`, `ui/worktrees.rs:11`), `RemoteEntry` (`ui/admin.rs:98`), clone destination helpers (`ui/admin.rs:607`, `ui/admin.rs:646`), worktree sync preview and outcome (`workspace/repo_ops.rs:1558-1594`).
- Branches and tags: `ui/tag_locations.rs:554` and `:851` call `read_remote_tags`. `ui/branches.rs:4001` calls `read_branches` in a test.
- Project files: search limit `QUERY_LIMIT` in `ui/file_viewer.rs:116-121`; the search UI is `ui/file_search.rs`.
- Registry: `ui/repository_note.rs`, `ui/sidebar/order.rs`, `ui/overlay.rs`, `ui/rebase.rs`, `ui/cherry_pick.rs`, `ui/repo_ops.rs`.
- Git tab port note: any of these dialogs that today sits in the shell must be wired to the new Git tab. Each action needs a confirm step for destructive ones (delete branch -D, remove worktree --force, delete group with repositories, clear group, delete remote branch).

## 5. Child processes and network (continued)

| Where | Git arguments (exact) | Timeout | Output cap | Cancel | Untrusted input guard |
|---|---|---|---|---|---|
| branch_ops/sync.rs:105-137 | `config --null --get-regexp` | none | unbounded | none | n/a |
| branch_ops/sync.rs:215-313 | `for-each-ref --count=32769 ...` | none | 32768 refs | none | refused over limit |
| branch_ops/sync.rs:315-435 | batched comparisons, argv capped at 12000 bytes | none | per batch | none | n/a |
| branch_ops/tag_locations.rs:29-50 | `remote -v` | none | names and digest only | none | n/a |
| branch_ops/tag_locations.rs:97-140 | `ls-remote --tags <remote>` (GCM_INTERACTIVE=Never, credential.interactive=false) | 15 s | 32 MiB, 200k names, 16 KiB line | live cancel closure (read_bounded) | identity and fingerprint re-check |
| cherry_pick.rs:200-271 | `cherry-pick [-x] [-m N] -- <oid>` (GIT_EDITOR=true, GIT_SEQUENCE_EDITOR=true) | none | none | none | oid validated (218-231) |
| cherry_pick.rs:402-496 | `cherry-pick --continue / --skip / --abort` | none | none | none | state check (575-600) |
| merge_ops.rs:262-334 | `merge --no-edit <mode> -- <ref>` | none | none | none | ref from preview |
| merge_ops.rs:379-451 | `commit --no-edit` / `reset --merge` | none | none | none | state check |
| rebase_ops.rs:281-300 | `rebase --autostash -- <onto>` | none | none | none | oid from preview |
| rebase_ops.rs:390-511 | `rebase -i` with GIT_SEQUENCE_EDITOR=`cp '<todo>' ` and GIT_EDITOR=`sh <script>` | none | none | none | items checked against preview oids (405-414) |
| rebase_ops.rs:832-880 | `log` between two refs | none | unbounded | none | ref checks |
| repo_admin.rs:149-225 | `clone [--origin] [--branch] -- <url> <dir>` | none (env-level SSH ConnectTimeout 15) | none | none | URL must not start with `-`; file transport only for explicit local URLs |
| repo_admin.rs:289-324 | `init [--initial-branch] -- <dir>` | none | none | none | dir validated |
| repo_admin.rs:327-433 | `remote`, `remote add/set-url/remove` | none | list unbounded | none | name checks |
| repo_admin.rs:436-599 | `worktree list --porcelain`, `worktree add/lock/unlock/remove`, `branch -d/-D` | none | porcelain unbounded | none | refuse main worktree |
| repo_admin.rs:602-690 | status and rev-list per worktree (up to 4 threads) | none | cap 32 | cancel closure | n/a |
| repo_admin.rs:727-949 | `merge-base`, `log` (cap 50), `merge --ff-only`, `merge --no-edit`, `rebase --autostash` | none | incoming capped at 50 | none | oids from preview |
| repo_admin.rs:1025-1068 | `ls-remote`/remote probe of ahead upstream | none | none | none | n/a |
| repo_admin.rs:1125-1135 | `worktree prune` | none | none | none | n/a |
| project_files.rs:606-699 | `cat-file -e HEAD:<path>`, `diff -U0 HEAD --` | none on wait | 512 KiB | none | path resolved under root |
| project_files.rs:799-863 | `status --porcelain=v1 -z --untracked-files=normal` | none | 4 MiB | none | n/a |
| project_files/ignored.rs:82-133 | `check-ignore --no-index --stdin -z`; `ls-files --cached -z` | 2 s | 256 paths per batch, 500k tracked | none | literal pathspecs off; `./` anchoring |
| project_files/search.rs:161-186 | `ls-files -z -t --others --exclude-standard` (+ `--cached --stage --deleted` or `--ignored`) | 8 s | 300k files, 32 MiB | closure (`|| true` in tests, `current` in workspace) | safe_path (337-347) |

Network in this slice: `ls-remote` (tag_locations), fetch and push (remote.rs), remote branch delete (branch_ops.rs:726-754), clone and worktree-sync probe (repo_admin.rs). Remote URLs are shown after credential removal.

Process spawning: all through `crate::git` helpers, not defined in these files (section 8).

## 6. State and files on disk

Saved repository list (registry.rs):
- One SQLite database. Path is set by the caller (section 8). WAL mode, synchronous NORMAL, busy timeout 5 s, foreign keys on. Schema v3 with tables for groups, repositories, worktrees, nested repos, nested preferences, dismissed nested entries, fetch cache, comparison cache and repository notes.
- Caps: note text 512 characters (registry.rs:20). Group names have no length cap (979-985).
- Paths and refs are stored as raw bytes (Unix) or UTF-16LE (Windows) (1165-1213).

Repository files (inside each repo's git dir):
- `githalo-rebase-msgs/by-oid/<oid>.txt` (rebase_ops.rs:444-478), `todo.txt`, and the editor script written by `write_rebase_editor_script` (rebase_ops.rs:919-978). The script is written on each run and set to mode 0700 on unix.
- Temporary ref `refs/githalo/pull/<id>` for a Pull, always deleted at the end (remote.rs:1007, 1037-1042).
- Merge state: `MERGE_HEAD`, `SQUASH_MSG` (merge_ops.rs:175-211).

Project files:
- Saves rewrite the file in place after a hash check (project_files.rs:431-465). Not atomic.
- Reads capped at 2 MiB (project_files.rs:22, 329-363).

In-memory caps:
- sync: 32768 refs, 4096 branches, 12000 argv bytes, 128 push rules (sync.rs:9-12).
- tag listing: 32 MiB, 200k names, 16 KiB line (tag_locations.rs:15-18).
- ignored: 16 MiB index, 500k tracked (ignored.rs:9-13).
- search: 300k files, 32 MiB output, 16 MiB text (search.rs).
- nested scan: depth 4, 4000 folders by default (nested.rs).
- Pull and Push stderr tail: 64 KiB (remote.rs:1283).

Config keys read or written by this slice: `branch.<name>.merge`, `branch.<name>.remote`, `branch.<name>.pushremote`, `branch.<name>.mergeoptions` (cleared, merge_ops.rs:286-294), `remote.pushdefault`, `remote.<name>.push`, `remote.<name>.mirror`, `push.default`, `submodule.recurse`.

## 7. Suspicions (all unverified; none tested or built)

- S-14-01 (security): `project_files.rs:85-87` rejects `.git` only as the first path component. Paths such as `sub/.git/hooks/x` may pass. On Windows, names like `.git.` or `.git ` may also pass. Unverified.
- S-14-02 (security): `repo_admin.rs:373` and `:396` (`add_remote`, `set_remote_url`) use `git_location_for(url)`. If a URL names an existing local path, it may be treated as a path. Unverified; the helper is outside this slice.
- S-14-03 (security): `branch_ops.rs:726-754` (`delete_remote_branch`) does not run `check-ref-format` on the branch and does not call `pin_endpoint`, unlike the Pull and Push paths. Compare remote.rs:1440-1488.
- S-14-04 (safety): `merge_ops.rs:262-334` (`execute`) and `repo_admin.rs:873-878, 917-922` (FF paths) do not pass `--no-overwrite-ignore`. Git's `merge.autoStash` setting may apply. Unverified.
- S-14-05 (data loss): `project_files.rs:431-465` saves in place. A crash mid-write may corrupt the file. Unverified.
- S-14-06 (lock contention): `project_files.rs:799-863` runs `git status` without `--no-optional-locks`, which can take the index lock while the user edits. Unverified.
- S-14-07 (hang risk): `project_files.rs:606-699` waits on `git diff` with no timeout. `repo_admin.rs:1025-1068`, `branch_ops/sync.rs:105-137` (`config --get-regexp`), and `rebase_ops.rs:832-880` (`git log`) also have no timeout. Unverified.
- S-14-08 (memory): `branch_ops.rs:262-272` (`for-each-ref`), `remote.rs:1295-1300` (stdout read to end), and `rebase_ops.rs:832-880` have no output cap. Unverified.
- S-14-09 (performance): `project_files/search.rs:285-334` scans all files on every query, with no narrowing from the last query. Unverified.
- S-14-10 (correctness): `search.rs:506-532` (`original_offsets`) may shift offsets after lossy UTF-8 conversion, which could break highlight ranges or slicing. Unverified.
- S-14-11 (duplication): `Checkout` is defined in `cherry_pick.rs:498-690`, `rebase_ops.rs:650-881`, and `repo_admin.rs:1195-1309`. Their copies may drift. Unverified.
- S-14-12 (portability): `rebase_ops.rs:919-993` writes a POSIX shell script and runs it with `sh`. On Windows this depends on `sh` being installed. Unverified.
- S-14-13 (destructive default): `registry.rs:430-464` (`clear_group` with `None`) removes all ungrouped top-level repositories. Confirm in the UI. Not a bug in the code; a risk.
- S-14-14 (cancel): Pull and Push have no cancel path (remote.rs; section 2.2). Only the 30 s low-speed rule ends a stall.
- S-14-15 (rebase helper): `rebase_ops.rs:642-648` checks autostash conflict text in command output. This depends on git's wording and may change across versions. Unverified.

## 8. Unclear (needs grep or a read outside this manifest)

- U-14-01: `crate::git` helpers (`run`, `checked`, `read_command`, `git_spawn`, `read_bounded`) are not in the manifest. Their default timeout, cancel and stdin behaviour are not known here. Affects section 5.
- U-14-02: Where the registry database file is opened (path choice). Callers are in `workspace/*` and `ui/*`; exact lines were not recorded.
- U-14-03: Whether `git_spawn` attaches stdin. Section 2.3 lists it as unknown.
- U-14-04: `wsl::worktree_destination` and `platform::can_descend` are used but not read.
- U-14-05: `conflict_ops` (used by cherry_pick.rs:704) is outside the manifest.
- U-14-06: `git_location_for` (repo_admin.rs:373, 396) is outside the manifest. S-14-02 depends on it.
- U-14-07: Whether the four `Checkout` copies are identical (S-14-11).
- U-14-08: The exact callers of `Registry` methods (for example `board()`, `repair_path`) are not listed one by one. A grep is needed for the port.
- U-14-09 (resolved): `QUERY_LIMIT` is used by `ui/file_viewer.rs:116` and `:121`. It is not used in the manifest's own logic.

## 9. Coverage

Each manifest file was read in full, end to end, in this pass. Totals: 12,282 lines across 18 files.

| File | Lines | Read | Last line read |
|---|---|---|---|
| client/src/branch_ops.rs | 830 | full | 830 |
| client/src/branch_ops/remote.rs | 1575 | full | 1575 |
| client/src/branch_ops/remote/recovery.rs | 206 | full | 206 |
| client/src/branch_ops/sync.rs | 435 | full | 435 |
| client/src/branch_ops/tag_locations.rs | 335 | full | 335 |
| client/src/cherry_pick.rs | 733 | full | 733 |
| client/src/merge_ops.rs | 663 | full | 663 |
| client/src/nested.rs | 210 | full | 210 |
| client/src/worktree.rs | 195 | full | 195 |
| client/src/rebase_ops.rs | 1024 | full | 1024 |
| client/src/registry.rs | 1234 | full | 1234 |
| client/src/registry/tests.rs | 945 | full | 945 |
| client/src/repo_admin.rs | 1677 | full (4 chunks: 1-420, 421-840, 841-1260, 1261-1677) | 1677 |
| client/src/project_files.rs | 1086 | full | 1086 |
| client/src/project_files/document.rs | 90 | full | 90 |
| client/src/project_files/git_paths.rs | 19 | full | 19 |
| client/src/project_files/ignored.rs | 273 | full | 273 |
| client/src/project_files/search.rs | 752 | full | 752 |

Feature count: 136 (14-001 to 14-136). Callers were checked by grep for the main entry points; the grep list is in section 2 and section 8.

Output file: `C:/Users/v3dqn/Work/0901/Vivianne.rs-history/docs/git/githalo/14-refs-registry.md`.
