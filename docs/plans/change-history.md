# Edit history (design, rewritten 2026-12-01)

Status: **the owner asked for it to be built.** Stage 1 below is being built; later stages get their own designs.

## Why

Git keeps commits. What changed between them, which message caused it and who did it, is lost: the app copies a file
before the agent edits it and deletes the copy when the conversation closes. Shared projects will need that record as
their context library. The whole system is drawn on the architecture page the owner was given; this file is stage 1.

## What the owner decided

- Record **every** change: agents, shell commands, and the person's own editing.
- History is read by the message that caused it ("why is this file like this, which chat did it").
- It lives in a **Changes** page that takes the place of Files.
- In a shared project every member will see threads, with read or write permission per thread; private threads are
  never uploaded; nobody ever runs on another person's usage. (Stages 3 and 4.)
- Every thread of a shared project gets its own git worktree; ignored files are copied into it. (Stage 2.)

## Stages

1. Record every change on this computer and show it. **This document.**
2. Worktrees per thread, and thread states.
3. The service holds shared threads and their changes.
4. Picking up and editing another person's thread.
5. Explore: trending and project pages.

Delta was studied through its public pages only. Nothing of its program, code, names or formats is used, and no sync
engine is reproduced.

## Stage 1

**An entry** is: a path in the repository, the content before and after, when, how sure we are of who did it, and when
a thread did it, the thread, the turn and the first line of the message.

| Source | Meaning |
|---|---|
| `tool` | A file tool of the thread's agent or its subagents changed it; observed on both sides of the call |
| `run` | Found changed after a shell command or at a run's end, while only that thread was running here |
| `unclear` | As `run`, with more than one turn working in the folder |
| `outside` | Found by the watcher, or at start, with no run |

Only `tool` and `run` carry a thread's message. Who is working is shared between processes: each turn holds a locked
file under the history's `runs/<working folder>/` while it works, so the app, `viv`, `viv acp` and the server see each
other, and a crash frees its mark. A subagent holds its own, counted with the turn that started it. Worktrees share a
history but not marks.

**One rule:** a file whose content differs from what was last recorded gets an entry. A file git reports unchanged from
the last commit gets none, unless a file tool changed it: it only updates what was last recorded, so a checkout, pull
or rebase does not look like editing. Git is asked rather than bytes compared, because line endings are converted.

**Limits.** A file git ignores is never read, and nor is one git will not answer about. Nothing is read through a link
or junction, or inside a repository nested in the project. Git is given 30 seconds. A sweep reads only files whose size or time changed since they were last read. Without git a
folder of at most 5,000 entries is walked to find what a command changed; a larger one records only file tools and
what the watcher sees. Outside a repository, `target`, `node_modules`, key folders
such as `.ssh`, and files named like secrets (`.env`, `.pem`, `.key`, `credentials`) are skipped. A drive's root, the
home folder and anything above it get no history, and nor does a repository git will not describe. The history and the
Vivianne folder are never read, wherever they are. One sweep records at most 500 changes; the next carries on.
A file over 2 MB, or binary, is listed without its content. Contents are capped at 500 MB per repository: the oldest
are dropped and their entries kept.

**Stored** under `~/.viv/agent/edit-history/<key>/`, one per repository (the key is git's common directory, so later
worktrees share it): `log.jsonl`, whose first line carries a format number (R3.5), and `blobs/` named by the SHA-256 of
their content, written whole or not at all (R3.4). A lock file serializes writers; it is held only while appending
(R3.6). A torn last line is ignored and removed before the next append. A log from a newer format is read by nothing
and rewritten by nothing.

**Size of the log** (format 2). At most 20,000 entries: past that the older half is dropped, in a rewrite that keeps
what every file last held and counts up the header's `generation`, so other readers start over. A build that does not
know `generation` must not read such a log, hence the format number.

**Without git**, every file is noted when the history is made, and `noted` beside the log says that finished. Until
then a file the history does not know is noted, not called new. This copies each text file under 2 MB into the history.

A coding agent started in the background holds a mark of its own for as long as it runs, so what it writes is its
parent's message's. Watching is set up on its own thread, and a folder that is gone has its files asked after.

**Privacy.** Local only. Nothing is uploaded. No repository setting can change any of this. Deleting a chat does not
delete its entries: the history is the project's record.

**Recording** (`crates/runtime/src/edits/`): around each file tool call, a sweep after `shell` and at the end of a
run, the same for subagents, and a watcher (the `notify` crate, already in the lock file through the UI kit) that the
app owns. `viv` records its runs and catches up on start; it does not watch.

**Page.** Changes replaces Files in the sidebar. Its left pane switches between **Timeline** (a row per message, or
"Outside"; opening it lists the files) and **Files** (today's tree). Picking a file of a row shows that edit's diff,
with "Open chat". The Git page keeps its own tab called Changes.

## Anti-goals

An ignored file's content on disk; a change shown as an agent's that it did not make; growth without bound; a run that
fails or waits because recording did.

## Tests

Reopening; a newer format; a torn line; the cap; two writers; git-clean files; ignored, binary and large files; the
sources; the watcher against a temporary folder.

## Not covered

External agents' own reports of what they changed (their edits are found by the sweep); recording while the app is
closed (found at next start, with no author).
