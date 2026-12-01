# Edit history (design, written 2026-12-01)

Status: **waiting for the owner's approval. Nothing here is built.**

## Why

Git keeps commits. Between them, what the agent changed, in what order and in which conversation, is lost: the app
copies a file before the agent edits it and deletes the copy when the conversation closes. The owner asked to study
Zed's Delta and build our own.

## What was studied, and the line we keep

Delta's public pages and documentation only, as a visitor sees them. Not its program, its code or its plugin's code,
and none of its names or formats are used here. In short, as its documentation describes it: every edit and message is
saved as it happens, each with its author; each conversation works in its own copy of the project; a point in a
conversation can be compared with now or gone back to; comments stay on the code; teammates share it through Zed's
servers, which receive the files. Formats and the way comments stay anchored are not documented.

Connecting to Delta was considered and left out: it uploads conversations and the project, uncommitted and untracked
files included. `public-projects-proposal.md` (§14.3) asks us not to depend on Delta or reproduce its sync engine, and
puts this kind of history late; building stage 1 now is ahead of workspace stages 2, 4 and 5.

## Approaches

- **A. Our own per-edit log, on this computer (chosen).** Small, private, ties each edit to its chat.
- **B. Extend the run checkpoints** (`checkpoints.rs`, hidden git refs). Already survives, but one snapshot per run,
  only inside a repository, and it cannot say which edit or chat changed a line.
- **C. Connect to Delta.** See above.

## Stages

1. Record each agent edit, and show a file's history on the Files page. **Only this is designed here.**
2. Compare a file with how it stood at any edit, and put it back.
3. Comments that stay on code.
4. Sharing history with a shared project's members.

## Stage 1

**Recorded**, for each file an agent's file tool changes: the path within the workspace, the conversation, the tool
call, the tool, the time, and the content before and after, stored once per distinct content. A tool call's id is the
link, not a message's position, which changes when a conversation is condensed or rewound.

**Gaps are said, not guessed.** If a file's content before an edit differs from what was recorded after the last one,
something else changed it (you, a shell command, another program). The history shows "changed outside" there and never
gives it to the agent.

**Covered:** the built-in agent wherever it already records changes: the app, `viv`, `viv acp` and the remote server.
**Not covered in stage 1:** edits made by shell commands, and by external coding agents run through ACP, which do not
pass the file tools. They show as "changed outside". Whether subagents' edits pass through is to be confirmed in the
plan; if not, covering them is part of this stage.

**Stored** under `~/.viv/agent/edit-history/`, one folder per conversation: an append-only log with a format number on
its first line (R3.5) and the file contents beside it, written whole or not at all (R3.4). A conversation is the only
writer of its own folder (R3.6). The folder is readable by its owner only.

- Git-ignored files are never copied (secrets and build output).
- A file over the existing change-size limit, or binary, is listed without its content.
- A conversation keeps at most 100 MB of contents; past that, edits are still listed, without content.
- Deleting a conversation deletes its history.
- Nothing leaves the computer. No setting in a repository can change any of this.

**On screen:** the Files page's switch gains **History** when the open file has any: its edits, newest first, each with
the chat's name, when, and lines added and removed. Picking one shows that edit's diff; "Open chat" goes to the chat.

**Where the code goes:** `crates/runtime/src/edits/` (new; recording and reading), called beside the existing capture
in `agent.rs` and again after the tool returns. The app only reads it. No new crate and no new dependency expected.
New files: `changes/recorder.rs` is already at the 600-line limit.

## Goals

- For any file the agent edited, answer which chat changed it, when, and how, after the app has been restarted.
- Recording never fails or noticeably slows a run.

## Not goals

Recording your own typing; a copy of the project per conversation; syncing between machines; replacing git.

## Anti-goals

- A secret from an ignored file kept on disk.
- A change shown as the agent's that it did not make.
- History growing without bound.

## Tests

Recording an edit and reading it back after reopening; a change from outside appearing as a gap; ignored, oversized and
binary files; the size cap; deletion with the conversation; a damaged last line; two conversations editing one file.

## Before building

Everything since the layout pull request is uncommitted: commit it first. Another session has uncommitted changes in
`crates/runtime`, including `changes/` and `store.rs`; this is built on a branch in its own worktree so they are not
touched, and merging the two may need care.
