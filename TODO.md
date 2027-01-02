# TODO

The one checklist of unbuilt work. Speed, bugs, the new memory system and Superbot on the desktop are in
[CHECKLIST.md](CHECKLIST.md). It replaces the old plans, gap files and notes in `docs/`, which were removed.
Each item says what is missing and where it lives. Items already built were left out. Design reasons were
dropped with the old files; rebuild a feature from its item and the code it names.

Sources: the desktop plans and gap files on `imp/docs-cleanup`, the Git notes and maps in the working copy at
`viv-build` (not on this branch; see the last section), and the checks against that working copy's code.

## 1. Verified wiring gaps

- [ ] Providers cannot stream: Mistral (`ApiKind::MistralChat`), Bedrock and Azure OpenAI Responses. `StreamCall::run` in `crates/providers/src/ai_provider.rs` (~line 148) refuses them as "not wired yet". Add the three streams or hide them from the picker. Non-stream completion refuses Bedrock and Azure in `crates/ai/src/ai/completion.rs` (~line 88).
- [ ] `crates/plugins` is depended on by nothing (only the root `Cargo.toml` lists it). Wire it into a surface or delete it.
- [ ] `crates/metering` is not wired into `cloud/hub` (no dependency edge; only a comment in `cloud/hub/src/usage.rs`). See section 6.
- [ ] Unused: `crates/runtime/src/edits/uncommitted.rs` `uncommitted`. Use it for the Changes page "uncommitted" marker (section 7) or delete it.
- [ ] Unused: `crates/runtime/src/orchestration/subagents.rs` `cut` (no caller in that file). Use or delete.
- [ ] Unused: `crates/host/src/settings/advisors.rs` `is_a_council`. Wire it into the advisor or council setting (section 3) or delete it.
- [ ] Unused outside tests: `app/src/bridge/chat.ts` `openChat` (used only by `chat.test.ts`). Wire it to the chat screen or delete it.
- [ ] Unused: `app/src/bridge/settings.ts` `tasks.savable` (line ~156; calls `native.taskSavable`). Use it in the task form or delete it.
- [ ] Unused component: `Drawer` in `app/src/ui/motion.tsx` (line ~107).
- [ ] Unused component: `Placeholder` in `app/src/screens/explore/Layout.tsx`.
- [ ] Unused component: `Pressable` in `app/src/screens/explore/Market.tsx` (line ~57).
- [ ] Settings, Upkeep page (`app/src/screens/settings/Settings.tsx`): the Install buttons do nothing. Wire each to its install path or remove the button.
- [ ] Settings, Account page (`app/src/screens/settings/pages/Account.tsx`): Links, Connected accounts, Contributions and Achievements are "coming soon" or hard-coded. Back them with data or show an honest empty state.
- [ ] People (`app/src/screens/explore/PeopleView.tsx`): messages are "coming soon".

## 2. Agent loop: ask, memory, recall

- [ ] `ask`: add the recall-first check before a question is asked (`crates/interaction`, `crates/runtime`).
- [ ] `ask`: save an open question with its thread so an answer after a restart is still matched. The restart path works; the saved-with-thread record does not exist yet.
- [ ] `ask`: add the `--json` output and the ACP surface for questions (`crates/cli`, `crates/remote/src/acp`). Keep new JSON fields additive.
- [ ] Memory writes (`crates/memory`): near-duplicate writes become updates beyond the background merge.
- [ ] Memory writes: limit to five writes per turn.
- [ ] Memory writes: a thread row with undo for each write, shown in the app.
- [ ] Recall: show the pre-turn recall as a visible row in the transcript, or decide to keep it hidden (decision still open).
- [ ] Recall: run recall before `ask` and before a plan is made.
- [ ] Recall: `ask` itself does not run recall yet.
- [ ] Plan gate: the loop must hold a plan that did not go through `present_plan` (today the tool and its marks exist, the hold does not).
- [ ] Composer commands with no backend: `/model`, `/compact`, `/goal`, `/feedback`, and skills. Each needs an action; remove the ones that will not be built.
- [ ] Composer: a reveal per secret value in sent messages (today it is per message); masks in monospace.
- [ ] Plan cards and plan review: there is no `submit_plan` tool yet.
- [ ] Auto review preset: no reviewer exists, so the preset is not offered.
- [ ] Trace view: zoom, pan and drag on the timing strip; subcalls; tokens per record (only totals are kept); images in the inspector.

## 3. Advisor and council

- [ ] Advisor row in the app (`app/src/screens/settings`): not built. `advisorModel` exists in `app/src/bridge/settings.ts`; check before adding.
- [ ] Usage by role (advisor, council, agent) in the usage page.
- [ ] Settings control for the advisor and the council (`councilModels`). Decide whether a person may add a model that is not on Vivianne's list (open decision).
- [ ] Advisor list: `crates/core/src/advisors.rs` holds the eligible list; confirm the list and its test before any UI.

## 4. Schedules (tasks that run later)

- [ ] Engine: RFC 5545 `rrule` timing is not ported (no engine in the tree). Only `after`, `at`, `every`, `daily`, `weekly` and `cron` exist (`crates/runtime/src/schedule/domain.rs`).
- [ ] Firing happens only while the app is open. `viv` and the remote server do not fire tasks. Decide whether the host service should fire them, or document it.
- [ ] Delivery path (`crates/runtime/src/schedule`, the app) has no test and was never run by hand.
- [ ] Batch reminder form (`domain::reminder_batch`) is unused; the app sends one message per task.
- [ ] Create spec: the folder and agent profile are stored but a new thread uses the open project's folder.
- [ ] Delivery history keeps 20 entries; no history pages and no retention setting.
- [ ] Schedules UI: date and clock pickers; a workspace choice (delivery ignores it today); the saved instruction per record; drafts kept after leaving the page; clock marks in the header and thread list; the card shown after `schedule_create`.

## 5. Tools, sandbox, jobs and terminal

- [ ] Web search: no `web_search` tool is registered in `crates/tools`. Add Tavily, Brave and Exa behind one tool, keys in the system keychain, the query sent only to the chosen service, and a "Test search" control. (`crates/tools/src/connections/catalog.rs` names Tavily; check it first.)
- [ ] Tool switches: a saved list of switched-off tools, read where the session's tools are assembled (`crates/tools`, `crates/runtime`). Verify nothing already reads it before building.
- [ ] Cost-aware routing: the switches are saved, but nothing in the agent loop calls `crates/ai/src/inference/routing.rs` (only the add-on reads and sets it, in `crates/addon/src/providers.rs`). Call it from the loop with person-named tiers.
- [ ] Read replies aloud: system speech (SAPI on Windows, `say` on macOS). Not started.
- [ ] Sandbox: the Linux `bwrap` and macOS Seatbelt argument lists are tested but no Linux or macOS machine has run them (`crates/sandbox/src/confine.rs`).
- [ ] Sandbox: no Linux Landlock fallback (needs a helper binary).
- [ ] Sandbox coverage: `lsp_edit`, `convert_to_pdf`, `debug`, MCP tools and coding agents are not held to the sandbox mode. Default is `danger-full-access`; the remote server cannot confine on Windows unless hosted by `viv` or the app.
- [ ] Sandbox on Windows: the seam-managed mode (grant once, `--write-sid`), revoking a grant, the ACL diagnosis skill and repair script, the control pipe on file descriptor 7, and a warning for large trees or FAT volumes.
- [ ] Sandbox helper: confirm that confined commands are refused, not run unconfined, when the helper is missing (`gpuix-host` note).
- [ ] Jobs: only `shell` starts jobs; workflows and terminals do not (`crates/tools/src/jobs`).
- [ ] Jobs: each toolbox has its own registry; the owner fencing is tested but unused. Share one registry or delete the fencing.
- [ ] Jobs: `job/registered` and `job/settled` session records and archive admission are not written.
- [ ] Jobs: limits (wait cap, wake cap, live jobs per owner) are fixed; no configuration.
- [ ] Jobs: a notice that arrives mid-run is not drawn in the transcript until the thread is reopened.
- [ ] Jobs: the app's idle wake has never been run on screen.
- [ ] Terminal (`crates/tools/src/terminal`): waiting for a prompt (`stdin_read`, prompt detection). Every wait at a prompt takes 3 s of silence today.
- [ ] Terminal: bash or PowerShell dialect, shell path and limits are not configurable.
- [ ] Terminal: closing does not wait for the process tree; a program it detached can survive.
- [ ] Terminal: a person's own view of the agent's terminals.
- [ ] Terminal, jobs, subprocess: all tested on Windows only; Unix paths were never compiled or run.
- [ ] Subprocess: MCP servers, ACP coding agents, one-shot checkers, the dev server and document converters still start processes their own way. Move them to `sandbox::spawn`.
- [ ] Subprocess: Linux systemd scopes and process inspectors are not ported.
- [ ] `run_code`: no Python backend (experimental in the original); no script mode (`vm-script`); no top-level `await`.
- [ ] `run_code`: `sandbox-unavailable` failure kind exists but nothing raises it.
- [ ] Repeat reminder (`crates/runtime/src/repeats.rs`): no include or exclude patterns; the note is not tested in a real conversation.
- [ ] Core: compaction replaces the head instead of hiding it; no UI for thread fork; no `${variable}` substitution in system prompt sections.

## 6. Cloud, projects, subscriptions

- [ ] Hub (`cloud/hub`): not deployed; one SQLite database; no outbox; no webhooks; the Postgres database tests have never run against Supabase.
- [ ] Projects Phase 2: GitHub connection and sync (only the sync state machine exists in `crates/projects/src/sync.rs`).
- [ ] Projects Phase 3: agent contribution (only the permission intersection exists; needs the sandbox from section 5 first).
- [ ] Projects Phase 4: collaboration depth. Not started.
- [ ] Projects Phase 5: native hosting. Not started.
- [ ] Projects Phase 6: continuous sync research. Not started.
- [ ] Public projects proposal: open decisions still unanswered (one repository per project at first; co-ownership; submodules; a shared live worktree later).
- [ ] Shared agents (`crates/swarm`, `crates/realtime`): nothing run against Supabase Realtime. Build in the order the design gave: presence, claims, conflict prediction, shared memory entries, then the realtime slice.
- [ ] Shared agents: the webhook test for `X-Hub-Signature-256` and the body cap run only in tests, not against a live service.
- [ ] Subscriptions, step 1: SQL for usage events, price versions, entitlements, holds and one atomic reserve function (migration 0012). Test on a throwaway Supabase branch first; a migration cannot be edited once run.
- [ ] Subscriptions, step 2: hub endpoints for reserve, settle, remaining and an admin read. Add the `hub` to `metering` dependency with the first endpoint.
- [ ] Subscriptions, step 3: the gateway (streaming proxy, model allowlist and price table, provider keys only in the server's environment).
- [ ] Subscriptions, step 4: `task_id` on reservations and per-task caps.
- [ ] Subscriptions, step 5: the in-app meter (remaining allowance, warning before the limit, a clear stop at the limit with no silent downgrade).
- [ ] Subscriptions rules: a plan change mid-period (upgrade now, downgrade next period, no clawback on refund); the meter shows zero, never negative, after an overrun.
- [ ] Subscriptions rules: check the global daily ceiling and kill switch are read on each reserve (cached a few seconds at most).
- [ ] Subscriptions: tune the high input estimate used for holds from beta data. Watch free-tier abuse only once beta data shows it.
- [ ] Subscriptions, legal: confirm each provider's terms allow resale in a paid product. Privacy notice and India data-protection review by a qualified adult before any paid launch. Nothing here takes or moves money.
- [ ] Workspaces (`docs/plans/workspace.md`, stage 2 rest): the Inbox sidebar item is a placeholder.
- [ ] Workspaces, stage 4: team chat (outline only).
- [ ] Workspaces, stage 5: shared threads (outline only).
- [ ] Source control: GitLab, Forgejo, Gitea, Azure DevOps, GitCafe, Cursor Origin, Bitbucket and Jujutsu without Git are not built; their rows have no switch.
- [ ] Source control: Install buttons are missing for Forgejo on Windows, Azure DevOps on macOS, GitCafe, Cursor Origin, Bitbucket, and on Linux. Package ids were checked; no real install was run.
- [ ] Linear issues: the query was checked without a key only; run it once with a real key.
- [ ] Phone jobs (`crates/projects/src/jobs.rs`, `cloud/hub/src/jobs.rs`, `cloud/hub/src/devices.rs`): status was "being built" in the old plan. Verify what is left against the code before building more.

## 7. Edit history and Changes page

- [ ] Edit history (`crates/runtime/src/edits`): stage 1 was being built; confirm it against the code. Stages 2 to 4 need their own designs: a git worktree per shared thread (stage 2), and the sharing and context library (stages 3 and 4).
- [ ] Changes page priority 2: list what ran after the last edit in a turn (passed or failed), next to the moment.
- [ ] Changes page priority 3: mark moments not yet committed, and offer "Commit this moment" with its message as the seed.
- [ ] Changes page order after that: 1, 3, 2, 5, 4. Ask the owner which first.
- [ ] Changes, Reviews and Issues design: check each section in `app/src/screens/developer*` and `app/src/screens/reviews` against the design before adding anything; "Left out" items stay out.

## 8. Reviews and reviewer models

- [ ] PR review (`crates/runtime/src/review`): posting the review to GitHub as a comment (an explicit button).
- [ ] PR review: re-review automatically on each push.
- [ ] PR review: let the reviewer run tests.

## 9. GPUIX app parity with the old interface (`app/`)

The old GPUI interface (`crates/shell`, `crates/ui-*`) is gone from the tree; `app/` replaces it. The gaps below are what `app/` still lacks. Ids are the old parity ids.

- [ ] Window shell: title strip with a page name, sidebar hide and show, and conversation menu (S1); sidebar banner with picture, gradient, collapse control and search (S4); thread rows with a spinner, close on hover, Up and Down movement (S6).
- [ ] Shared base: brand tiles and company logos for providers (B1); about 90 icons, not 15 (B2); Up and Down on rows and tooltips on cut-off text (B3); spinner and reduced-motion handling (B4); Pair page layout and copy button (B6).
- [ ] Chat: empty state and starting points (C1); working line (C2); message actions copy, quote and rewind (C3); secret masking and review frames (C4); passage, recommendation and chart cards (C5); plan approval frame (C6); reasoning fold with live tail (C7); tool cards with icons and per-tool bodies (C8); `@` and `/` completion at the caret (C12, needs a GPUIX or native change); desktop notifications seen live (C13).
- [ ] Home: two-column Projects layout with the General entry and "+" (H1); 24/7 agents tab (H2); Machines folding and the "This computer" row (H3).
- [ ] Side panel: dock above the message box with one-line summary, "Confirm stop", Output/Hide and Undo (P2); Changes with Files switch, "Mark resolved", Unstage on part-staged files (P3); Files tree beside preview, breadcrumb, line numbers, highlighting (P4); Trace timing strip, fold-all and inspector (P6); Performance frame graph (P7).
- [ ] Git, Reviews and Issues: Git page header, back button, "Create PR" and "Fix checks with the agent" (G1); Actions split, job folds and cancel confirmation (G3); Releases markdown and links (G4); Reviews state icons, avatars, markdown, open-on-GitHub (G5); Issues repository head, label colours, and Linear as a source choice (G6).
- [ ] Settings: Account banner and photo crop (T3); Appearance choices as chips, five scale steps, "Read replies aloud" and Companion group (T4); Characters cast grid and credit line (T5); Providers brand tiles, editor under the row, custom form key and model boxes (T7); Reliability descriptions and three file-access buttons (T8); Memory stat figures and editable pages (T9); Automations Records tab and "Create in a conversation" (T10); Computer use and Web "What it can do", search provider and "Your browsers" (T11); Source control dropdowns and Diffs group (T13); Diagnostics performance view and crash fold (T15).
- [ ] Settings pages missing: Local models, Skills, Mods and tools, Vault, Components, Updates (T2). Decisions in section 10 apply.
- [ ] Sign-in window, usage page (totals note, coding-agent cards with plan and limit bars), Explore (projects directory, categories, member actions, copy my member id) and Characters: see gap ids in the old parity list (sections for usage, explore and characters).

## 10. Settings features that need a decision first

- [ ] Mods: replace the Mods groups with a list of connected micro-apps (ADR 0011 dropped mods for micro-apps, ADR 0012).
- [ ] Skills hub: choose the source (a git repository the person names), show files before install, nothing installed by default.
- [ ] Vault: system keychain; the agent names an entry, the person approves each use; form filling and environment variables first. The value never reaches a chat, log or memory.
- [ ] Your browsers: remove the group (no browser extension exists; the agent browser works).
- [ ] Check for updates: open the GitHub release page only when asked; no self-replacing installer.
- [ ] Components: link out for Docker; drop Camoufox; Parakeet waits for voice input.
- [ ] Visual replies: build tables and charts first, Mermaid later.
- [ ] Companion: choose a character, its size and whether it moves.
- [ ] Local models: not covered by any plan; decide.

## 11. Voice

- [ ] Voice (`crates/voice`, `crates/voice-io`): never run against the real OpenAI service. Check the wire shapes marked "inferred" in `crates/voice/src/live.rs` and `dictation.rs` on a first real run (costs money).
- [ ] Composer mic and live buttons: verify on a real device.

## 12. Agent protocol server and clients

- [ ] `viv acp` server (`crates/remote/src/acp`): session list pages and cursors (one page today).
- [ ] `viv acp`: image prompts are refused and not advertised.
- [ ] `viv acp`: `$/cancel_request`; thought chunks, usage updates and configuration updates; `session/set_config_option` (model and reasoning effort).
- [ ] `viv acp`: MCP servers a session brings are accepted but not mounted.
- [ ] `viv acp`: a prompt stays open while subagents run; protocol version 2 not served.
- [ ] `viv acp`: connection ownership and multi-session isolation are untested; no third-party ACP client has connected.
- [ ] ACP client (`crates/providers/src/acp`): Claude plugin and command invocation (available commands are stored, never read); rate-limit events from the adapter are ignored; real-time usage for coding agents with cache savings and plan limits left.
- [ ] Usage: buffer flush and atomic writes are done; check the by-model view keeps its own retention (the 90-day by-source retention may still apply).
- [ ] Subagents (`crates/runtime/src/orchestration`): the thread tools (`message_thread` and the others) are written but not offered; nothing implements their hub.
- [ ] Subagents: teammates that continue, receive messages and nest are not ported; subagents cannot start subagents.
- [ ] Subagents: a coding agent can only be one from the ACP registry already on this machine; no command of the person's own.
- [ ] Subagents: teardown ladder (EOF, then terminate) not ported; the process tree ends with the connection.
- [ ] Subagents: usage is buffered and can be lost when a one-shot `viv` exits; a stop during startup is untested.
- [ ] Subagents: only `claude-acp` has been run with a real model; no other coding agent has.
- [ ] Team board (`crates/runtime/src/orchestration/team`): `maxTasks` is fixed at 256; no projection for other clients; no test for two processes writing at once.
- [ ] Session query (`crates/runtime/src/query`): no `availability` filter; trace event has no positional replacements or citations; conversations that a subagent or another thread started have no parent.
- [ ] Session package: telemetry export (OpenTelemetry) is deliberately not built; the change feed for projections is not built; upload to a provider's session API is not built (export file only). Decide to keep these out.
- [ ] Session titles: no refresh cadence service.
- [ ] Quotes: quoting part of a reply is not built.

## 13. Harness, self-improvement and research

- [ ] Harness evolution (`crates/lab`): phase 2 mechanism trait waits for the first new mechanism.
- [ ] Harness evolution: the seed suite has 12 tasks (2 search, 3 dev, 7 test); the plan needed 30 dev and 60 test. Grow `lab/`.
- [ ] Harness evolution: candidate harnesses exist but none is measured yet; run `viv lab eval` and `viv lab compare` and record the result.
- [ ] Self-improvement loop: the old plan (2026-11-21) is plan only; it is replaced in part by harness evolution. Decide whether to keep any of it.
- [ ] Intelligence layer ("the watch", `crates/runtime/src/watch`): extra checks not built: scope drift, ask-first detector, dead code left behind, dependency added for a one-liner, commit-message honesty, per-project learned rules, score per run in Usage.
- [ ] Intelligence layer: the "Beehive" section (hundreds of subagents without losing context) is not built.
- [ ] MeMo (memory as a model): parked. Prototype is outside the repository. Options: train a small model on the docs and compare with BM25; try released weights; or improve search. Ship nothing unless it beats BM25 on held-out questions.
- [ ] Memory rebuild (`crates/facts`): upkeep, search by meaning and encrypted sync are not built.
- [ ] Memory rebuild: a cloud bot cannot read a copy only the person's devices can open; decide whether bots work without memory or get a key for chosen facts.
- [ ] Advisor and the council: see section 3.
- [ ] Derived colours from three inputs: the host already has `crates/host/src/theme/derive.rs`; the GPUI shell it targeted is gone. Nothing to do unless the app needs the Appearance page's background, accent and contrast (check `app/`).

## 14. Architecture decision records (open ones)

- [ ] ADR 0003: liquid glass on macOS (later).
- [ ] ADR 0010: Mermaid and formulas in replies (later); 3D robot heads via `wgpu` (later).
- [ ] ADR 0015: macOS installer (later); signed update manifest checked at launch (verify).
- [ ] ADR 0001: the adapter list marked "Later" (check against the providers in section 1).

## 15. Git client (`docs/git` in the working copy, not on this branch)

From `docs/git/phases.md` in the working copy. Phase 1 (history core) is built. Phase 1b is next.

- [ ] Phase 1b, history: columns and what they show, resizing, the changed files as a tree, choosing text in a diff, a faster diff. Maps 01 (107 open boxes), 02 (140).
- [ ] Phase 2, commit: staging by file, block and line, the message, amend, undo. Maps 04 (60 open), 13 (61).
- [ ] Phase 3, branches, tags and remotes: create, switch, delete, fetch, pull, push; the branch sidebar. Maps 05 (94), 07 (223), 14 (136), 03 (100).
- [ ] Phase 4, stash, shelf and worktrees. Maps 09 (160), 13.
- [ ] Phase 5, merge, rebase, cherry-pick, revert, reset; conflicts; choosing several commits. Maps 02, 09, 01.
- [ ] Phase 6, files at a commit, file history and blame, comparing two versions. Maps 08 (46), 14, 02.
- [ ] Phase 7, previews: images, spreadsheets, Markdown in a diff. Map 10 (151).
- [ ] Phase 8, several repositories: groups, search across them, clone and init. Maps 02, 03, 05, 11 (0 open).
- [ ] Phase 9, preferences, keys, WSL and proxies. Maps 03, 06 (215), 12 (62).
- [ ] Phase 10, Reviews and Issues in the client's own layout; Changes folded into phase 2's page. Map ours-1.
- [ ] Shell overlay (map 06, 215 open boxes) and workspace/process platform (map 12): covered by the phases above.
- [ ] Git notes `ours-1-tools-and-host.md`: 181 open feature checks (section 3), 44 suspicions (section 7, each needs a test before a fix) and 16 unclear items (section 8). Not run.
- [ ] Git notes `ours-2-runtime.md`: 130 open feature checks. Its notes have known errors; check a claim before using it.
- [ ] Git UI inventory (map 17, 278 open boxes): one item per screen in `app/src/screens/git`.
- [ ] Git tests (maps 15 and 16, 250 open boxes): write the tests the maps name, for hostile and broken repositories.

## 16. Micro-apps (`docs/micro-apps` in the working copy)

- [ ] The kanban example and its SDK (`docs/micro-apps/kanban`, `example-app.mjs`, `sdk.mjs`) are in the working copy only. Keep them outside `docs/` if they are wanted.

## 17. Other items from the working copy (not on this branch)

- [ ] `plans/superbots.md` (draft, no code yet): Sarvam chat as a custom OpenAI-chat provider first; Sarvam voice (Saaras REST) separate from the OpenAI realtime code.
- [ ] `plans/working-motion.md`: thread row to transcript motion (spinner to shard mark); the sidebar built from the open thread's last items.

## Notes on this list

- Items were checked against the working copy's code. Not built items with a stated "verify" need a check before work.
- The plans in `docs/` that were deleted are not kept anywhere in this repository. Use git history on `main` if a design is needed.
