# Speed, memory, Superbot and parity checklist

How Vivianne gets faster, gets a new memory system, and gets a proper Superbot on the desktop. Unbuilt features
live in [TODO.md](TODO.md); this file points at its sections and does not repeat them.

Line numbers are from commit `9dcbe4e` (the head of PR 38), where the code was mapped. They drift on `main`.
**Base** says where a fix can start: `main`, or the open PR that holds the code.

## The 70x goal

70x is the goal wherever the time is ours to remove: a wait, a repeated read, or a program started again and again.
Each item below has its own number, because these limits are not ours:

- the model answering and the network between us;
- Windows starting a program (about 15 ms), and `git` itself (about 28 ms);
- a safe write reaching the disk (about 0.4 ms);
- the screen: a 144 Hz display needs a frame within 6.9 ms, and a faster one is not seen.

Where a limit applies, the work is skipped, cached, started earlier or moved out of the person's way.

### Measured today

Median times on an i7-13620H with 16 GB and Windows 11. "Floor" is the same work done by the
plainest program. A target below the floor means the work is skipped or kept ready, not done faster.

| What | Now | Floor | Target | Gain |
|---|---|---|---|---|
| Run a shell command (`echo`) | 416 ms | 0.4 ms in a kept-open shell (prototype, no sandbox) | 5 ms | 83x |
| `git --version` through the shell tool | 239 ms | 28 ms | 32 ms | 7x |
| Git summary in the app | 198 ms | 63 ms | 65 ms, then 2 ms when nothing changed | 3x, 99x cached |
| Search 2,000 files | 153 ms | 80 ms (ripgrep) | 80 ms | 2x |
| Memory to bytes for sync, 50,000 facts | 94 ms | 11 ms | 1 ms (send changes only) | 94x |
| List 500 threads | 41 ms | 21 ms | 0.5 ms (kept summaries) | 80x |
| Edit a file | 29 ms | 16 ms | no target yet; mostly disk and antivirus | |
| Explore, one frame | 23 ms | none | 6.9 ms | 3x |
| Start `viv` | 21 ms | 15 ms | no target; Windows sets most of it | |
| Newest facts, 50,000 stored | 17 ms | 1.8 ms | 0.2 ms | 85x |
| Save to a 2,000-message thread | 4.7 ms, plus a 4.4 ms re-read | 0.4 ms | 0.5 ms | 18x |
| One text turn, model excluded | 1.5 ms | none | no target; already small | |
| Look up a memory, 50,000 facts | 0.07 to 2.2 ms | none | at or below today, per kind of question | accuracy is the goal |

Not measured yet: app start, first reply, end of a turn, typing in a long thread, the Superbot page, language server
waits, checkpoints in a large repository, browser and MCP calls. Phase 0 measures them before anyone changes them.

## Rules for every item

- Measure before and after with the same benchmark. Put both numbers in the PR. No gain, no merge.
- Every normal test still passes. A bug fix brings a test that fails without it.
- Safety checks are never traded for speed: sandbox, approvals, trust, secrets.
- One kind of change per PR, titled `IMP`, `MEM`, `SYNC` or `UIUX`.
- C++ only where a timing shows our own computing is the limit. Nearly all the time above is waiting or repeating,
  which a new language does not remove. Searching files is the one measured candidate so far.

## Phase 0: be able to measure

- [ ] Bring the benchmark harness into the repository (`bench/`), with the results above as the baseline. Base: `main`.
- [ ] One command runs it in about a minute and prints now, target and floor.
- [ ] Add the missing measurements listed above, app start and typing first.
- [ ] Add a tuned `[profile.release]` (link-time optimisation, one codegen unit). Keep it only if timings improve.
- [ ] Get `clippy` and `cargo audit` passing on `main`, so a red check means something.
- [ ] Settle the base. PR 38 holds 57 commits that are not on `main` (PRs 28, 32, 33 and 38), and Superbot is among them. They conflict with `main` in `crates/projects/src/jobs.rs` and in documents.

## Phase 1: bugs that lose work or skip a check

- [ ] A damaged `projects.json` is read as empty, and the next save overwrites it. Keep the damaged file aside and say so. The review, source control and repository list stores do the same. `crates/runtime/src/projects.rs:40`, `review/store.rs:60`, `source_control/settings.rs:157`, `crates/host/src/source/logs.rs:19`. Base: `main`.
- [ ] `store::exists` and the Trace page look for `<id>.json`, but threads are `<id>.jsonl`. Scheduled tasks on a closed thread start a new one, the tasks page shows its thread as gone, and Trace is empty. `crates/runtime/src/threads/store.rs:82`, `crates/host/src/panels/trace.rs:42`, `crates/host/src/settings/tasks/mod.rs:116`. Base: `main`.
- [ ] The end of a turn. Today the reply is shown before it is saved, and the turn then stays busy for a snapshot, partner sync and the memory note. Save the reply first, report done, and do the rest after. The rest must finish before the next turn in that thread starts. `crates/runtime/src/agent/run_loop.rs:267`, `crates/host/src/chat/session.rs:409-421`. Base: PR 38.
- [ ] Shrinking an old thread removes its log before the smaller one is written. Write first, then replace. `crates/runtime/src/dormant/mod.rs:134`. Base: `main`.
- [ ] Publishing a project can add the same picture, video or change twice after a crash, a lost reply or a second press, and can overwrite newer text with an older draft. Save after each step, give each step an id the service checks, and compare revisions. `crates/host/src/explore/showcase.rs:340-364`. Base: `main`.
- [ ] When more than five files change at once, an automation never hears of the rest. `crates/runtime/src/automation/mod.rs:92`. Base: `main`.
- [ ] A failed check of a pull request's tests reads as "no tests", and only the first page of reviews counts. `crates/host/src/source/status.rs:128`, `pulls.rs:297`. Base: `main`.
- [ ] Downloading an update first deletes the installer already checked. Delete it after the new one passes. `crates/host/src/settings/updates.rs:408`. Base: `main`.
- [ ] Forgetting a memory also removes older lines that only contain the same words. `crates/memory/src/old.rs:116`. Base: PR 38.
- [ ] Notes past 2,000 are dropped even if never read. `crates/facts/src/facts/notes.rs:82`. Base: `main`.
- [ ] Computer control on Windows: the agent's clicks are always refused, because the item under the pointer is never found. `crates/pointer-win/src/win.rs:197`. Base: `main`.
- [ ] Computer control: tighten and test the key-press checks. Base: `main`.
- [ ] PDF conversion can leave a half-written file. `crates/tools/src/files/office_pdf/tool.rs:164`. Base: `main`.
- [ ] Worktrees: tighten and test the folder check. `crates/tools/src/git/worktree.rs`. Base: `main`.
- [ ] Debugger: breakpoints are remembered before they are checked, and a failed resume still shows as running. `crates/tools/src/dap/session.rs`. Base: `main`.
- [ ] The oldest waiting approval is dropped silently when the list is full. `crates/bots/src/needs_you.rs:37`. Base: PR 38.
- [ ] `@` file completion never notices new files within a thread. `crates/context/src/file_ref/search.rs:167`. Base: `main`.
- [ ] Work the remaining confirmed bugs in the code map, highest severity first.

## Phase 2: waits

- [ ] **Shell.** Keep a shell ready instead of starting PowerShell per call. Target 5 ms. Each call keeps its own sandbox policy, clean environment and folder; nothing carries over between calls or threads; stopping a call ends its whole process tree and no other. `crates/tools/src/simple.rs:367`. Base: `main`.
- [ ] **Terminal.** Sending waits 3 s of quiet, or 10 s with no output. Detect that the command ended. Never report partial output as finished. Target: under 40 ms after the command ends. `crates/tools/src/terminal/session.rs:26`. Base: `main`.
- [ ] **Edits.** Each edit waits up to 0.5 s for the language server, about 6 s while it starts. Return at once; a late report already arrives as a note. `crates/tools/src/lsp/manager.rs:302,346`. Base: `main`.
- [ ] **Thread summaries.** Keep one summary per thread, refreshed when its file changes. It serves the sidebar, Home, Superbot, search and sync, which each read every thread today. Target 0.5 ms for 500 threads. `crates/runtime/src/threads/store.rs`. Base: PR 38.
- [ ] **Saving a turn.** Do not re-read the whole thread before each save; append only what is new. Target 0.5 ms at 2,000 messages. `crates/runtime/src/threads/store.rs:441`. Base: PR 38.
- [ ] **Before the model starts.** Take one shared snapshot for checkpoints, the change recorder and edit history. Start it from a copy of the repository's own index, so unchanged files are not read again. Open the connection and read settings while the person types. `crates/runtime/src/checkpoints.rs:96`, `crates/host/src/chat/session.rs:375`. Base: PR 38.
- [ ] **Sync.** Skip threads that did not change, and send memory changes instead of the whole store. `crates/hub-client/src/sync.rs:236`. Base: PR 38.
- [ ] **Newest facts.** Add the missing index on the date they were learned. Worth doing now; the new memory system comes later. `crates/facts/src/facts/recall.rs:336`. Base: `main`.
- [ ] **Account calls.** Reuse one HTTP client. `crates/host/src/sync.rs:323`. Base: PR 38.
- [ ] **GitHub pages.** Git, Reviews and Issues start a `git` process per request to learn the repository. Remember it. `crates/tools/src/git/github.rs:331`. Base: `main`.
- [ ] **Git summary.** Run its commands together and keep the answer until the repository changes. Base: `main`.
- [ ] **Search.** Do not copy every line of every file; build the ignore rules once; use every core. Target ripgrep. `crates/tools/src/grep.rs:214`, `crates/tools/src/builtin.rs:507`. Base: `main`. Rust or C++ is still to be decided.
- [ ] **Documents.** Keep one headless browser and one LibreOffice ready while documents are being made. `crates/tools/src/files/documents.rs:1436`. Base: `main`.
- [ ] **Typing on screen.** Send a whole string at once instead of 15 ms per character. `crates/pointer-win/src/win.rs:268`. Base: `main`.
- [ ] **Service.** Queries wait for each other behind one database connection. Use a small pool. `cloud/hub/src/postgres.rs:343`. Base: `main`. Deploying it needs the owner's yes.

## Phase 3: the app feels instant

Target: every frame within 6.9 ms, and a typed letter on screen in the next frame, at 2,000 messages.
Base: PR 38, except the items marked `main`.

- [ ] Typing redraws the whole conversation. Let the message box hold its own state. `app/src/screens/chat/Chat.tsx:52`.
- [ ] Streaming formats every message again about 25 times a second. Format each message once and keep it. `Said.tsx:26`, `Cards.tsx:18`. Base: `main`.
- [ ] Send only the new part of a reply to the window, not all of it each time. `crates/host/src/chat/controller.rs:411`.
- [ ] Sending a message, opening a long thread and switching projects block the window. Move them off its thread. `crates/addon/src/chat.rs:199,269`, `crates/addon/src/app.rs:62`.
- [ ] Explore draws all its cards every frame, because the page is one block to the scrolling list. Make the heading and each row of cards its own block. A test copy went from 28 to 31 ms down to 2.4 to 2.8 ms (slowest tenth of frames). Inside Home it sits in a second wrapper, which also has to go and is not measured yet. `app/src/screens/explore/Front.tsx:46`, `Explore.tsx:139`.
- [ ] The Files panel has the same shape and needs the same fix. `app/src/screens/panels/FilesPanel.tsx:27`. Base: `main`.
- [ ] `@` loads every saved thread on each key. Use the thread summaries. `crates/runtime/src/thread_refs.rs:29`. Base: `main`.
- [ ] Exporting Hivemind, hovering a thread on Home and searching skills block the window. `app/src/bridge/settings.ts:31`, `app/src/screens/home/Library.tsx:27`, `crates/tools/src/skill_index.rs:172`.
- [ ] Draw only the visible rows of the thread list. `app/src/screens/shell/Threads.tsx:118`.
- [ ] Stop decorative motion when nobody can see it. `app/src/ui/shards.tsx:155`.
- [ ] Opening the model picker reads every provider's settings again. Keep them. `crates/host/src/settings/providers/routing.rs:219`. Base: `main`.

Controls that look real and are not. Build each or take it out:

- [ ] Upkeep's Install buttons; the "Search the hub" field; Read replies aloud, and the Companion's face, size and moves, which are not saved.
- [ ] The Inbox page; Messages in People; Links, other accounts, Contributions and Achievements on the Account page.
- [ ] Pages that show "nothing here" when a read failed: Apps, the onboarding lists, the sign-in gate.

## Phase 4: Superbot on the desktop

Needs the thread summaries from phase 2. Base: PR 38. Code: `app/src/screens/superbot`, `crates/host/src/superbot`.

### Bugs

- [ ] The page reads every thread every 3 s, once more per project. A read over 3 s is thrown away, so the page stops updating. Use the thread summaries from phase 2 and never start a read while one is running. `page.rs:246,340`, `app/src/ui/resource.ts:49`.
- [ ] The first open shows a blank page, and a failed first read says "Reading..." for ever. `Superbot.tsx:63-69`.
- [ ] Answering a question that has already changed reports success and does nothing. `page.rs:413`.
- [ ] A second button press is ignored without a word while the first one runs. `resource.ts:78`.
- [ ] Choosing a conversation marks it before it opens, over the old one's messages. `Talks.tsx:31`.
- [ ] Memory shows 200 facts and does not say there are more; it does not refresh while open. `Known.tsx:16,29`.
- [ ] Memory shows notes taken from conversations as the person's own words. `known.rs:39`.
- [ ] Connecting an app still shows "Connect" after signing in. `BotApps.tsx:32`.
- [ ] Choices of place, project and thread are lost on restart. `page.rs:133`.
- [ ] There is no "start a new thread" choice. `HandBar.tsx:80`.
- [ ] Cloud is offered but always refused. Wire it, or show it only when it works. `hand.rs:153,501`.
- [ ] Stop and Settle act at once. Ask first, or offer an undo. `Works.tsx:62,86`.
- [ ] The Chat tab does not say when the page could not be refreshed. `Superbot.tsx:83`.
- [ ] Turning on sync does not say what will be sent. `Superbot.tsx:72`.
- [ ] "Allow for this job" is drawn in code but never offered. Build it or delete it. `Works.tsx:157`.
- [ ] Work from the phone or another computer cannot be opened from its row.

### Its own interface

Today it is five tabs of lists inside Vivianne. It becomes a place of its own, following [DESIGN.md](DESIGN.md).

- [ ] Design first: drawings of every screen and state, agreed before it is built.
- [ ] One home: the conversation in the middle, what it is doing now beside it, and what needs an answer always in sight.
- [ ] Work: one timeline per job, with its steps, files and result, whichever device runs it. Results open in place.
- [ ] Needs you: what will happen, where and why, with the answer buttons on the card. Also as a Windows notification.
- [ ] Memory: grouped by person, project and topic, with where each fact came from. Correct or forget one in place.
- [ ] Apps, schedules and devices, each showing whether it works right now.
- [ ] Every screen has loading, empty, offline, signed-out and failed states, works by keyboard, and holds 6.9 ms a frame.

## Phase 5: a new memory system

Can be built alongside phase 4: it shares no files with it until the switch. Written from the start, not patched. It must beat today's on the same tests before it replaces it.

**To beat:** today's system answers 17 of 17 questions it was tuned on, and **9 of 15 it had not seen**. Look-ups take
0.07 to 2.2 ms at 50,000 facts, and saving one takes 0.58 ms.

**Shape.** Everything needed to answer is held in memory: people, projects and things as linked nodes, each fact with
its dates, its source and its links, plus a word index. One pass answers a question; looking something up never writes.
On disk there is one append-only log, and the in-memory index is rebuilt from it at start.

- [ ] Write tests for the safety rules against **today's** system first. Seven of fifteen have no full test: off keeps nothing; private facts stay out of app search; an app's note stays in its project; model addresses are never stored; debug lines hide private text; one change is one durable step; background reading needs its switch and a sign-in.
- [ ] Write a larger quiz of questions neither system has seen, at least 150: names, dates, changed facts, links two steps away, and questions whose right answer is "I don't know". 15 questions are too few to steer by. Score today's system on it.
- [ ] Build the log and the in-memory index. At 50,000 facts it must be no slower than today on every kind of question (0.07 to 2.2 ms), save in 0.5 ms or less (today 0.58), and open with the newest fact in under 17 ms (today 17.4). If rebuilding the index at start misses that, keep a saved copy of the index and replay only what came after it.
- [ ] Build finding: words, names, dates and links scored together. Climb on a practice set; the unseen set is run only to confirm.
- [ ] Changed facts: the new one replaces the old, the old stays as history, and a weaker source never replaces what the person said.
- [ ] Forgetting removes a fact everywhere it was kept, and only that fact.
- [ ] Import what is stored today after a backup, and compare the two.
- [ ] Switch over only when the new system wins on the unseen questions and passes every safety test. Then delete the old one.

## Phase 6: work sent from the phone

Base: PR 38. Target: work appears on the computer within 1 s of being sent, and never waits for a 15 s look.

- [ ] Land the signal that wakes the computer (PRs 39 and 40; migration 0018 is run by the owner).
- [ ] Send progress in batches, not one request per event. `crates/host/src/work/pulse.rs:62`.
- [ ] Send the parts of a large file several at a time. `crates/host/src/work/carry.rs:16`.
- [ ] Do not hash the whole output folder before and after each job. `crates/host/src/work/folder.rs:107`.
- [ ] Keep the thread search index up to date instead of rebuilding it for each job. `crates/host/src/work/find.rs:177`.

## Phase 7: as good as Grok Bot, T3 Code and Codex

Each line is done when its demo passes on a real computer without help. "Has" is from our code, not from a side by
side test; the first job of this phase is to run every demo and correct this table.

### Superbot against Grok Bot

| They have | We have | Passes when |
|---|---|---|
| Several bots, each with its own memory, handing work to each other ([overview](https://docs.grok.com/grok-bot/overview)) | Partly: bots exist, hand-off between them is not wired | One bot drafts, a second reviews, one result arrives |
| A computer in the cloud that keeps working ([overview](https://docs.grok.com/grok-bot/overview)) | Partly: PRs 36 to 38 | Work goes on with the laptop closed, and the file comes back |
| Routines on a schedule or after an event ([FAQ](https://docs.grok.com/grok-bot/faq)) | Partly: schedules run only while the app is open (TODO section 4) | A new email starts a task with the app closed |
| Learns a task from being shown it once ([FAQ](https://docs.grok.com/grok-bot/faq)) | No | A recorded browser task runs again with new input |
| "Ask first" rules for sending, deleting and buying ([FAQ](https://docs.grok.com/grok-bot/faq)) | Partly: approvals exist, rules per kind do not | Each kind asks, and a refusal stops it |
| Connected apps and custom MCP ([overview](https://docs.grok.com/grok-bot/overview)) | Yes, not compared | One task uses mail, calendar and files together |
| Windows, macOS, Linux, iOS and Android ([FAQ](https://docs.grok.com/grok-bot/faq)) | Partly: Windows and Android | The same conversation continues on each |

### Vivianne against T3 Code and Codex

| They have | We have | Passes when |
|---|---|---|
| A worktree per thread ([T3](https://t3.codes/docs), [Codex](https://learn.chatgpt.com/codex/environments/git-worktrees)) | Partly: worktree tools exist | Three threads edit one repository and none sees another's files |
| Move a thread between local and worktree, and restore a removed one ([Codex](https://learn.chatgpt.com/codex/environments/git-worktrees)) | No | A thread moves both ways with its changes |
| Review by unstaged, staged, commit, branch or last turn ([Codex](https://learn.chatgpt.com/docs/code-review)) | Partly (TODO sections 7 and 15) | Each view matches `git diff` |
| Comment on a line and have the agent fix it ([Codex](https://learn.chatgpt.com/docs/code-review)) | To check | Three comments become three fixes in one go |
| Stage or revert one file or one hunk ([Codex](https://learn.chatgpt.com/docs/code-review)) | To check | One hunk is reverted and the rest stay |
| Rewind a thread ([T3](https://t3.codes/docs)) | Yes: checkpoints, not compared | Files and thread return to any turn |
| Scheduled work that reports back ([Codex](https://learn.chatgpt.com/docs/features.md), [T3](https://t3.codes/docs)) | Partly (TODO section 4) | A nightly task runs with the app closed |
| Browser inside the app ([Codex](https://learn.chatgpt.com/docs/features.md), [T3](https://t3.codes/docs)) | To check | The agent opens the dev server, finds a fault and fixes it |
| Many coding agents under one window ([T3](https://t3.codes/docs)) | Yes: ACP agents | Each listed agent finishes the same task |
| Start and approve from the phone ([Codex](https://learn.chatgpt.com/docs/features.md), [T3](https://github.com/pingdotgg/t3code)) | Partly | Started on the phone, approved there, finished here |

None of them publishes speed figures. "Faster" is therefore measured by us, same computer and same task: start the app,
open a long thread, type, run a command, and show a diff.

## Who does what

Opus 5.6 plans, designs and checks. Sonnet 5.5 builds and audits, two at most at once. Haiku 5.5 maps, searches and
makes repeated edits, five at most at once. Nothing merges without the owner.
