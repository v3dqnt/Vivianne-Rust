# The agent loop: asking, memory and an advisor

> Built 2026-12-07: restart-safe `ask` (a late answer is sent as a message), the visible memory row, undo on `remember`, and the plan gate with its plan card. Not built: recall run by `ask` itself, and recall before a plan.

Written 2026-12-07. A plan, not built. It covers three changes to the turn loop (`crates/runtime/src/agent.rs`) that belong together, because each one adds a step the loop takes between the model's turns:

1. **Ask**: the agent asks the person more questions, with options, and with diagrams in the question and in the options.
2. **Memory**: the agent recalls all through its work and writes memory as it goes, in one enforced shape.
3. **Advisor**: a second model, from a fixed list, that sees what the main agent sees, is consulted at length, and reviews every plan before the person sees it.

Constraints that shape all of it (from `RULES.md` and the owner's standing notes): the prompt stays small, so new guidance replaces old lines and a test holds the budget; every change must suit any model a person plugs in, so nothing here guesses a model's strength from its name; every new file stays under 600 lines, and `agent.rs` is already 3318, so all of this goes in new modules the loop calls (R1.7); and a setting or field is listed in `docs/cli-shape.md` in the same change (R5.1).

## What exists today

| Piece | Where | What it does now |
|---|---|---|
| The loop | `crates/runtime/src/agent.rs` | One turn loop: model call, tool calls (up to 10 at once), repeat to a step ceiling (100). Steering, cancel, checkpoints, condensing. |
| Fallback models | `resilience/chain.rs`, `Agent::with_fallbacks` | A fixed list of targets, tried in order; one that rescued the run is kept for 30 minutes. The list is chosen up front. |
| Asking the person | `AgentEvent::Approval` only | A yes or no on one action. There is no tool for a question with options. |
| Memory tools | `crates/memory/src/agent.rs` | `remember` (a sentence, who it is `about`, a `slot`, a `value`), `recall`, `answer`, `forget`. A write is checked, and an unclear one comes back as a question to ask. |
| Thinking | `vivianne_core::Thinking` | `Off`, `Low`, `Medium`, `High`, set by the person. |
| Advisor | nothing in the loop | The word appears only in plans. |

## 1. Asking the person

**The tool: `ask`.** One call carries one to four questions. A question has an `id`, a short `prompt`, `options` (two to six, each with a `label` and a one-line `detail`), whether more than one may be picked, and whether the person may answer in their own words. The answer comes back as the chosen option ids and any text.

**When to ask.** One line of guidance, replacing an older line rather than adding to the prompt: *ask when the choice changes what gets built and you cannot find the answer yourself; look in memory and the project first.* To make that hold without relying on the model's judgement, the tool itself looks first: `ask` runs a `recall` on the question and, if memory already answers it, returns that answer to the model instead of asking, saying so. A question is therefore never put to the person that they have already answered.

**Diagrams.** A question and each option may carry a `diagram`. It is a small declared structure, not an image and not Mermaid, SVG or HTML:

- `nodes`: up to 12, each with an `id`, a `label` (80 characters at most) and a `kind` (`box`, `service`, `store`, `person`, `note`).
- `edges`: up to 20, each `from`, `to`, an optional `label`, and a `style` (`solid`, `dashed`).
- an optional `layout` hint (`left_to_right`, `top_to_bottom`).

The app lays it out and draws it with its own drawing code, so a diagram is text that is made safe before it is drawn (R4.6), cannot run anything, and costs the same on every model. A diagram that breaks a limit is refused with the reason, and the model fixes it. Unknown fields are refused. This is the one place that touches the interface, so the card and the diagram are designed in the app's own style, with a keyboard path through the options (`docs/plans/ui-accessibility.md`).

**Waiting.** The turn pauses on the answer. It is a job the person can cancel (R2.3, R2.4), has no deadline of its own because a person is the one thing it waits on, and is saved with the thread, so closing the app with a question open loses nothing and it is asked again on return (R3.4). In a thread run by an automation, nobody is there: `ask` refuses at once and says to decide and note the assumption.

**Limits.** At most three `ask` calls in a turn, so the loop cannot turn into an interview. The per-turn limit is one constant in `crates/core`.

## 2. Memory all through the work

**Recall that keeps happening.** Two things, both in the loop and not left to the prompt:

- *Before the first model call of a turn*, the loop runs one bounded recall on the person's message and puts the result in as a visible tool row, so it is there before the model has to think to ask. It has a token cap (the existing `max_tokens` of `recall`) and is skipped when memory is off or empty.
- *At the moments that matter*: before `ask` (above), before a plan is presented, and when the topic shifts (a new file area or a new user instruction after steering). Each is one cheap recall, not a prompt telling the model to remember to.

**Writes as the work goes on.** `remember` stays one tool, called whenever the agent learns something lasting, not only at condensing. The change is that the write has a shape and the shape is checked in one place, `crates/memory` (R1.6):

| Field | Rule |
|---|---|
| `kind` | One of `preference`, `decision`, `convention`, `fact`, `correction`. Required. |
| `scope` | `user` (travels with the person) or `project` (stays with this repository). Required. |
| `text` | One fact, at most 300 characters, stands on its own. Required. Two facts in one write are refused. |
| `why` | Optional, at most 200 characters: the reason, so a later reader can tell when it stops being true. |
| `key` | Optional short name; the same key replaces the older memory. |
| `evidence` | Optional: a file path or thread message the fact came from. |

A refusal says which rule failed and what to change, so the model corrects itself in one more call. Further checks, all in the memory crate: a near-duplicate of an existing memory becomes an update, not a second entry; text that looks like a credential is refused and never stored (R4.8); text from a web page or a tool result is not saved as an instruction (R4.4), only as a `fact` with its `evidence`; at most five writes in a turn. Each write shows as a row in the thread, with an undo, so the person sees what was kept. Writes made while condensing use the same checks.

The prompt change is small and replaces the present memory paragraph: *recall before asking; remember one lasting thing at a time, as the tool's fields say.* The tool's own schema now carries the detail.

## 3. The advisor

**Who may advise.** Vivianne decides which models are eligible. That is a list of exact provider and model ids kept in `crates/core` (R1.6), written by a person, reviewed like any other change, and checked in a test. A model not on the list is never offered as an advisor, and nothing infers a model's strength from how its name looks. Each entry says, in the same table, whether it needs a key from the person. The person turns an advisor on for a thread and picks from the entries they have a key for; with no key for any entry, the control says so and stays off.

**What it sees.** The same thing the main agent sees: the same system text and the same messages, up to the same condensing, followed by the advisor's own short instruction and the question. Sending it the same prefix lets a provider's prompt cache reuse it. It gets no tools: it reads, and it answers. It has no authority of its own, and nothing it writes runs (R4.3).

**How they talk.** A tool, `consult_advisor`, which the main agent calls with a `question`, the `facts` it has gathered (each a short statement with its source), and optionally a `draft`. The advisor answers in a fixed shape:

- `verdict`: `approve`, `revise` or `need_facts`;
- `points`: what to change or what is wrong, each tied to a fact or a risk;
- `needs`: for `need_facts`, the specific things it wants found out.

When `needs` is not empty, the main agent goes and gathers them with its own tools and calls again. That is the discussion. Each round is bounded: at most four rounds for one question, each with a deadline and cancel (R2.3, R2.4). The guidance to the main agent is one line that replaces an older one: *bring the advisor every relevant fact, and fetch what it asks for.*

**The plan gate.** With an advisor on, a plan is presented through one tool, `present_plan`, and the loop will not show a plan any other way. The loop holds the plan until the advisor has reviewed it in this thread: `approve`, or the rounds are used up. If rounds run out, the plan is shown with the unresolved points beside it, so the person sees where the two disagree. If the advisor cannot be reached (down, no key, out of time), the plan is shown marked *not reviewed*: an advisor is a quality step, not a permission check, so it never blocks the person, and the loop does not pretend it ran. Plans, `ask` cards with a recommendation, and nothing else go through the gate; ordinary replies and edits do not wait on an advisor.

**What the person sees.** A collapsible *Advisor* row in the thread for each consultation: the question, the facts sent, the verdict and the points. The advisor's use is recorded as its own line in usage (`AgentEvent::Usage` gets a `role` of `main` or `advisor`), so cost is never hidden inside the main model's.

**Cost.** The advisor reads the whole context, so it is the dearest step. It runs only at the gate and when the main agent consults it, never on every turn, and the settings page shows what it has used.

## How the pieces use each other

`ask` calls `recall`. `present_plan` calls `recall`, then the advisor. The advisor's `needs` are met with the same tools, including `recall`. A decision the person makes in an `ask` is offered for `remember` as a `decision`. A plan the advisor approves, with its reasons, can be kept as a `decision` the same way. Nothing here needs a second loop: the loop gains three tools and one pre-turn step, and each lives in its own module.

## Where it goes

| Change | Place | Note |
|---|---|---|
| `ask` tool, diagram checks | `crates/tools/src/ask/` | The checks are pure (R1.5): count and size limits, no I/O. |
| Pending question saved with the thread | `crates/runtime/src/store.rs` and a new `ask_state.rs` | Same atomic write as the thread. |
| Pre-turn recall, the recall moments | `crates/runtime/src/recall_step.rs` | Called by the loop; the loop itself only gains the call. |
| Memory write schema and its checks | `crates/memory/src/write.rs` | One place; condensing uses it too. |
| Advisor list | `crates/core/src/advisors.rs` | The single list and its test. |
| `consult_advisor`, `present_plan`, the gate | `crates/runtime/src/advisor/` | Rounds, shape and deadlines are pure where they can be. |
| Question card, diagram, Advisor row | `app/src/screens/chat/` | Drawn only; no logic (R1.3). |
| Settings: advisor on and its model | `crates/host/src/settings/` | Listed in `docs/cli-shape.md`. |

The `viv` command line gets the same three: a question is asked in the terminal with the options numbered and a diagram printed as its edge list; `--json` output carries the question and the answer as fields only ever added (R5.2, R1.4).

## Order to build

1. **Memory write schema.** *Built 2026-12-07: `crates/memory/src/shape.rs`, wired into the `remember` tool; not yet built: near-duplicate as update beyond the existing background merge, five writes a turn, the thread row with undo.* Smallest, stands alone, and the others lean on it. Tests: every rule, hostile text, the duplicate becomes an update.
2. **`ask` without diagrams**, *built 2026-12-07 with diagrams included: `crates/interaction` (checks, broker, tool, terminal), the loop's `AgentEvent::Question` and `Agent::answer_questions`, the app's question card, the `viv` prompt. Not built: the recall-first check, saving an open question with the thread, the `--json`/ACP surfaces.* with the recall-first check, saved state, cancel, and the app card. Tests: a question survives a restart; an automation refuses.
3. **Diagrams** in questions and options: the checker first, with oversize, cyclic, duplicate-id and unknown-field input (R3.2), then drawing.
4. **Pre-turn recall and the recall moments** *(the pre-turn recall already existed as invisible context in `capture::recall_context`; `/mem:` built 2026-12-07: token, topics, fetch, list. Not built: a visible row, recall before `ask` and before a plan.)*, with the token cap and the prompt-budget test.
5. **Advisor** *(built 2026-12-07: `crates/core/src/advisors.rs`, `crates/runtime/src/advisor/` (reply, rounds, consult over `Counsel`, `consult_advisor`, `present_plan`), the `advisorModel` setting. Not built: the Advisor row in the app, usage by role, a settings control, a person-added model.)*: the list and its test, `consult_advisor`, the rounds and deadlines, the Advisor row, usage by role.
6. **The plan gate** and `present_plan` *(a council of three or more providers, `councilModels`, built 2026-12-07 on the same two tools)* *(the tool and its three marks are built; not built: the loop holding a plan that did not go through it)*, last, because it depends on all of the above.

Each step ships on its own, behind the setting where it costs anything, and each ends with the repository's checks (`cargo fmt`, clippy with warnings denied, the tests, `scripts/check-boundaries.sh`). The loop is judged in a release build, not a debug one.

## To decide before step 5

- **Which models are on the advisor list**, and whether a person may add their own entry (a model of their choosing as advisor, marked as not on Vivianne's list), or only use Vivianne's.
- **Whether `ask` may carry a recommended option**, shown first and marked; it helps the person, and it is what the advisor's review of an `ask` would check.
- **The diagram kinds**: the five above are a start; a person's first real diagrams will say what is missing.
- **Whether the pre-turn recall shows as a row** or stays out of sight; showing it is honest and costs one line a turn.
