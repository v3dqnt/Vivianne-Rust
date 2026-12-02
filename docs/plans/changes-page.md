# The Changes page: what makes it useful to a developer

Written 2026-12-02 after an advisor review and three web searches. The page is being built to show the agent's edit moments, git commits and merges, and the working tree, with diffs and quick actions (see the commit that adds it). This plan is about what comes after, and what to leave out.

## Who it is for

A developer who lets the agent edit their code and has to decide quickly: keep this, take it back, or ask about it. The page is mostly a place to **review and control what the agent did**, and only second a git client.

## What the searches showed (not from memory)

- Per-file accept or reject is standard in tools that show agent edits; per-hunk is common but varies, and some tools default to reviewing a whole session ([Cursor](https://docs.cursor.com/agent/review), [VS Code](https://code.visualstudio.com/docs/agents/run/review-code-edits), [Stagewise](https://docs.stagewise.io/features/diff-review)).
- Rejecting an edit reverts the file on disk to its earlier state ([Stagewise](https://docs.stagewise.io/features/diff-review)); VS Code distinguishes Undo (files only) from checkpoint restore (files and conversation) ([VS Code](https://code.visualstudio.com/docs/chat/chat-checkpoints)). Claude Code offers restoring the conversation and the code separately, and notes subagent edits are not restored ([Claude Code](https://code.claude.com/docs/en/checkpointing)).
- Several sources recommend committing good work to git, because checkpoints can expire ([search summary of the checkpoint docs](https://code.claude.com/docs/en/checkpointing)).
- Research on reviewing AI-authored pull requests frames the problem as trust calibration: reviewers must not over-trust plausible output, and the usual social signals (history, familiarity) weaken once a change is known to be agent-made. Evidence quality and presentation matter ([Plausible Is Not Enough](https://arxiv.org/pdf/2610.21144), a survey of 239 practitioners; I read only the summary, not the paper).

## Priorities, in order

1. **Undo a moment, per file and per message.** The highest-value control, and cheap: the edit history already keeps the content from before each change (the page diffs against it) and the chat already has an undo path. Put it on the page behind `confirm` (Cancel is the default). Refuse, and say why, when the file changed after that moment (the file guard's freshness check is the pattern). Say in the button's words whether it restores files only. Data side done in `crates/runtime/src/edits/undo.rs` (`Recording::undo`, `undo_moment`; refusals are `UndoRefused` with readable text). The UI still has to: add the button behind `confirm`, show each refusal, and say it restores files only. The undo appears in the timeline as an "Outside" change.
2. **What ran after the edits, next to the moment.** List the commands and diagnostics the agent ran after its last edit in that turn, each marked passed or failed (the loop records failure on `Message.failed`), or "nothing was run". Do not call it "verified": the loop's check list counts any `shell` call, so a listing command would earn a false badge. Show the facts; the person judges. This gives the reviewer evidence, which is what the research says reviewers lack. Data side done in `crates/runtime/src/edits/after.rs` (`after_edits_of(&moment)`, `after_last_edit`; `AfterEdits { edited, ran }`). The UI still has to: show each `RanAfter` as passed or failed, say "nothing was run" when `edited` and `ran` is empty, show nothing when it is `None` (the turn cannot be found) or not `edited`.
3. **Which moments are not committed yet.** Compare a moment's files with the working tree, mark the moment "uncommitted", and offer "Commit this moment" with its message as the commit-message seed. It joins the two halves of the page. Data side done in `crates/runtime/src/edits/uncommitted.rs` (`uncommitted(&moment, &dirty_paths)`). The UI still has to: pass the paths of `git status`, mark the moment, and offer "Commit this moment".
4. **Risk flags in plain words.** Flag deletions, very large diffs, sensitive paths (`.env`, CI files, lockfiles, migrations) and the existing "found" case (a change no tool was seen making). Simple path rules, no model, so they work with any model.
5. **"Ask about this" from a diff.** Send the picked file or hunk to the chat as a quote (the composer already supports quotes). Discussing a change is cheaper than rejecting it and starting over.

## Done on the Timeline

- Diffs wrap long lines (`Diff::soft_wrap`) on the Changes page, in a pull request's files and in Files.
- `+N` and `−N` counts are coloured by one helper (`ui-base/src/counts.rs`); the sign and number stay in the text.
- A commit tied to a pull request has an "Open pull request #N" action that selects it on Reviews (the other tab is tried, and a missing one is said in words).
- Commits are grouped under their pull request (`history/groups.rs`); a squash commit carries a "PR #N" badge.

## Leave out for now

- AI-written summaries of each diff: a model call per moment, a delay, and quality that depends on the model.
- Blame, a branch graph, rebase, cherry-pick, per-hunk staging.
- Revert, reset and checkout on commits.

## Cheap or not

| Item | Needs | Cost |
|---|---|---|
| 1 Undo a moment | The stored before-content, the chat's undo path, a freshness check | Cheap |
| 3 Uncommitted moments, commit a moment | Working-tree status (the page already reads it), the moment's file list | Cheap |
| 5 Ask about this | The composer's quote | Cheap |
| 4 Risk flags | Path rules over the moment's files | Cheap |
| 2 What ran after the edits | The turn's tool calls and their failure flags, from the trajectory query in the runtime | Needs new data plumbing |

## Order

Build after the current Changes page work is reviewed and committed, so the two do not overlap in `ui-panels`: 1, then 3, then 2, then 5 and 4. Ask the owner which to build first.

## Open questions

- Should "undo" restore only files, or offer to rewind the conversation as well? Recommend files only, and say so in the button.
- Is a moment the right unit for "keep" (accept), or should accepting a moment also mark it reviewed so it leaves the page? Recommend a "reviewed" mark that fades the row, never hides it.
