# Changes, Reviews and Issues: pages a developer works from

Each page answers one question, and one press hands the problem to Vivianne.

- Changes: is this ready to commit?
- Reviews: what needs me, and what is wrong with it?
- Issues: what do I do next, and can the agent start it?

The ideas come from the public docs of CodeRabbit, Linear, Graphite and GitHub (December 2026). Names, words and looks
are our own.

## Shared

- S1. **Send to Vivianne.** A finding, a comment, a failed check or an issue becomes a message in a thread. The person
  sees the text and chooses: the current thread or a new one. Nothing is sent without a press.
- S2. **Findings on the diff.** A finding with a file and line shows under that line, with severity, Fix with Vivianne
  and Dismiss. One component serves Changes and Reviews.
- S3. **Viewed.** A tick per file and a count ("4 of 11 viewed"). The tick clears when that file's diff changes.
- S4. **Diff controls.** A file filter, next and previous file, and a remembered choice of unified or split.
  Lock files and generated files start folded.
- S5. **Keys.** `j`/`k` move, `Enter` opens, `v` viewed, `/` search, `?` lists the page's keys. Keys do nothing while
  a text field has the focus.

## Changes

- C1. **Review before commit.** Review the uncommitted files, all or the ticked ones, with the reviewer model already
  chosen in Settings. Findings are grouped by severity. Editing a file marks its findings as out of date.
- C2. **Fix with Vivianne** for one finding, the ticked ones, or all.
- C3. **Ready to commit.** A short strip: conflicts, open serious findings, unviewed files, leftover debug lines and
  things shaped like secrets in added lines (say where, never print the secret). It warns and never blocks.
- C4. **Ask about a line.** Pick a line of the diff, write a note, send it to Vivianne with the file and line.

## Reviews

- R1. **The list by what it needs:** needs your review, yours to fix (changes requested or checks failing), ready to
  merge, waiting on others, drafts. Each row shows checks, the review decision and its size.
- R2. **One "can this merge?" line** at the top of a pull request: checks, reviews, conflicts, open findings, and the
  next step as a button.
- R3. **The reviewer's findings on the diff,** not at the bottom of the summary; a new commit marks them as older.
- R4. **A pending review.** Comments on lines are held in the app until the person submits them as Comment, Approve or
  Request changes. A box shows what will be posted first.
- R5. **Failed check to Vivianne,** with the end of its log.
- R6. **Walkthrough.** The existing "Explain this change" near the top, with files grouped by area, and the linked
  issue shown when the description names one.
- R7. **Open in the browser** for a pull request and a check.

## Issues

- I1. **Find.** Search, and filters for label, assignee ("mine"), author and state. Group by label, assignee or
  priority. Sort by updated, created or comments.
- I2. **List or board.** The board's columns are To do, In progress (a linked branch or open pull request) and Done,
  worked out from GitHub, not a second status of our own.
- I3. **A real new-issue box:** title, body, labels, assignee, with a draft kept when it is closed.
- I4. **Edit in place:** labels, assignee, title and body. Priority is a `priority: high` style label, so it lives in
  GitHub; a missing label is offered, never made silently.
- I5. **Start work.** Make a branch from the issue (or copy its name), and Start with Vivianne: a new thread with the
  issue as quoted text.
- I6. **Plan with Vivianne.** The same, in plan mode.
- I7. **Pick several** and close, label or assign them, after a box that says how many.
- I8. **Linked pull requests** on the issue, opening in Reviews. Linear issues get the same row, search and Start work;
  they stay read-only in Linear.

## Left out, and why

Cycles, initiatives, SLAs, insights charts, scheduled reports, org dashboards, team triage rotation: for managing
teams, or they need storage GitHub does not give. Auto-fix loops that push by themselves: a person decides what is
pushed. Poems.

## Rules that decide arguments

- What GitHub, Linear or a model wrote is data (R4.4): shown as written, quoted as untrusted in any message to the
  agent, and never a reason to act.
- Anything that writes to GitHub happens on a press; more than one item, a merge, or a submitted review shows its
  contents first.
- An interface asks for named operations only; it never passes a GitHub path.
- Our own state (viewed ticks, dismissed findings, pending comments, drafts) is under `~/.viv`, capped and written
  atomically, never in the repository.
- An offline or signed-out GitHub leaves what was read before on screen, with a plain sentence.
