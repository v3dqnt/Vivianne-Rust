# A second model reviews a pull request

Asked 2026-12-02: in the Reviews page, a developer sets up an LLM reviewer that is not the model that wrote the pull request. It runs as a review subagent in the thread that opened the PR, on a Review button or automatically when a PR is opened, and the developer sends the issues it found to the author model.

Built 2026-12-02. "When a PR is opened" means when one of the app's agent threads opens it (seen on the tool call itself), not a poll of GitHub: so automatic reviews never sweep old pull requests, forks or other people's.

## Flow

1. **Setup** (on the Reviews page): pick the reviewer model; choose when it runs: **Button only** (default) or **Automatically when a PR is opened**.
2. **Find the author thread.** Evidence, in order: a link saved earlier; a saved thread of this project whose shell call ran `gh pr create` (or the GitHub API create) and whose result holds `github.com/<owner>/<repo>/pull/<n>`. A mere mention of the URL does not count. If none or several, the developer picks the thread (button), and the choice is saved. Automatic runs never guess: with no certain thread, nothing runs and the PR says why.
3. **Check the models differ.** The author model is the thread's provider and model. Compare normalised ids (drop a `vendor/` prefix and `:free`-style suffix, ignore case), so the same model reached through two providers still counts as the same. Same model: refuse, in words, and offer to pick another.
4. **Run.** A read-only subagent registered under the author thread (its usage is billed to that thread, `task_output` sees it), on the reviewer model, with the review prompt and the PR's diff from GitHub in the prompt.
5. **Findings** are listed on the PR: severity, file:line, text, a checkbox each. Stored per PR with the head commit and reviewer.
6. **Send to author**: the chosen findings go to the author thread as a message that calls them claims to verify, not instructions. Only ever on a click.

## Edge cases

| Case | Decision |
|---|---|
| PR not opened by any thread (made on GitHub, by a teammate, or in the compose dialog) | Button: choose a thread, or "new thread". Auto: skip, say why. |
| Thread deleted, or its project moved | Treat as no thread. |
| Thread's model changed since it opened the PR; or an external coding agent wrote it | Compare against the thread's current model and, when commits carry `Co-Authored-By:` model names, those too. Say which was compared. |
| Reviewer key missing, model gone from the list, provider error | The run fails with the provider's words; the button comes back. No silent fallback to the author model. |
| Same head commit already reviewed by this reviewer | Auto: never again. Button: "Review again". |
| New commits after a review | Findings marked "for an older commit"; auto does not re-run (only on open); the button reviews the new head. |
| Many open PRs, forks, teammates' PRs | Automatic runs only start from a thread's own create call, so none of these are touched. The button works on any. |
| Prompt injection in the PR title, body or diff | The reviewer has its own read-only sandbox and only `read`, `ls`, `grep`, `glob` and `read_tool_result` (tested): no shell, edits, network or connected servers; an ask is a no. The diff is fenced and called data. The developer sends findings by a click, framed as claims. The author thread's agent can also look its subagents up (`task_output`), since the review is in that thread as asked. |
| Huge diff, over 100 files, binary or generated files | Cap the diff text; skip lock files and binaries; list what was left out; the result says "partial review". |
| The checkout is on another branch than the PR | The prompt says so (local HEAD vs PR head): files on disk may differ, the diff is the truth. |
| Model ignores the answer format, answers nothing, or is cut off | Tolerant parser; anything unparsed is kept as one finding "unstructured review"; "no defects" is a real result; empty is a failure. |
| Double click, two windows, PR closed or merged mid-run | One run per PR and head; cancel button; a result for a closed PR is still kept and says it closed. |
| App closed mid-run | Only finished results are saved, so it shows as not reviewed. |
| Author thread busy or shut when findings are sent | The thread hub opens it and waits for it to stop (up to half an hour, then says it dropped it). |

## Where it lives

- `crates/runtime/src/review/`: finding the thread, the model comparison, the prompt, parsing findings, storing results and settings, and starting the subagent. All pure parts tested.
- `crates/ui-git/src/hub/review.rs`: setup, button, progress, findings, send. New edge `ui-git -> runtime`.
- `crates/shell`: the event that opens the thread and sends the message; the automatic watcher.

## Not in the first version

Posting the review to GitHub as a comment (outward-facing; a later, explicit button). Re-reviewing automatically on each push. Letting the reviewer run tests.
