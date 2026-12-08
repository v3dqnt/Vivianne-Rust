# The advisor, and `/mem:` in the composer

Written 2026-12-07. A plan, not built. Step 5 and step 6 of `docs/plans/agent-loop.md` in detail, and a composer command that belongs with step 4 (memory recall). The words are those of the design skill: a **module** has an **interface**; a **seam** is where that interface lives; **depth** is how much a caller gets for what it must learn; the **deletion test** asks whether the complexity would reappear in the callers.

## 1. The advisor

### The modules, and what each hides

| Module | Interface (all a caller learns) | Hides | Seam |
|---|---|---|---|
| `advisors` (in `crates/core`) | `eligible() -> &[Advisor]`, `find(provider, model) -> Option<&Advisor>` | The list itself, written by a person and checked in a test | None: data |
| `consult` (in `crates/runtime/src/advisor/`) | `consult(Sight, Question) -> Verdict` | Building the advisor's prompt from the same prefix, the call, reading the fixed reply shape, one retry on a malformed reply | `Counsel`: "something that answers a prompt". Adapters: a provider call; a scripted answer in tests. Two adapters, so the seam is real |
| `rounds` (pure, `advisor/rounds.rs`) | `next(History) -> Step` where `Step` is `Ask(needs)`, `Done(verdict)` or `GiveUp(unresolved)` | The four-round bound, the "same needs twice is no progress" rule, the deadline arithmetic | None: a pure function |
| `gate` (`advisor/gate.rs`) | `review(plan) -> Reviewed` where `Reviewed` is `Approved`, `Open(points)` or `NotReviewed(why)` | When a plan must wait, what is shown when the advisor is down | Uses `consult` and `rounds` |
| `consult_advisor`, `present_plan` (tools) | The two tool schemas the model sees | Nothing: they only parse arguments and call `gate`/`consult` | The `Tool` trait |

The deletion test: delete `consult` and every tool that talks to the advisor would rebuild the prompt and the reply parsing, so it earns its keep. Delete the tools and nothing is lost but the model's way in, which is why they stay thin.

### Who may advise

`crates/core/src/advisors.rs` holds a fixed table of exact `provider` and `model` ids, one row each, with whether the row needs a key from the person. It is written by a person and reviewed like code. Nothing infers a model's strength from its name, and a model not in the table is never offered as an advisor. The test checks that no row repeats, that every `provider` is a provider Vivianne has, and that the table is not empty. The person turns the advisor on per thread and picks among the rows they have a key for; with none, the control says so and stays off.

**Decided here, to be confirmed:** only Vivianne's table, with no person-added rows in the first version. A person-added advisor is the one place the "any model" rule could weaken the quality gate, so it waits until the table has been used.

### Same context

The advisor gets exactly what the main agent sends: the same system text, the same messages up to the same condensing, then one more user turn that carries its own short instruction and the question. The shared prefix lets a provider's prompt cache reuse it. It gets no tools and nothing it writes runs (R4.3). Its prompt names its reply shape and nothing else.

`Sight` is the one input that lets this stay cheap to reason about: it is the agent's request as built for the step in progress, captured by the loop at the moment the tool is called. The loop already builds that request each step, so the advisor costs one capture, not a second code path that could drift from what the agent sees.

### The reply shape

`verdict`: `approve`, `revise` or `need_facts`. `points`: each a short statement tied to a fact or a risk. `needs`: for `need_facts`, the specific things to find out. The parser is pure and strict: an unknown verdict, a `need_facts` with no `needs`, or more than eight points is a malformed reply, retried once, then treated as the advisor being unavailable.

### Rounds

`consult_advisor(question, facts, draft?)` returns the verdict to the main agent as the tool result. When `needs` is not empty, the agent gathers them with its own tools and calls again. `rounds::next` decides: at most four rounds for one question; the same `needs` twice running ends it as no progress; each consult has a 2-minute deadline in all, a malformed-reply retry included; a model that fails twice in a row is not asked again in that conversation (the agent is told to carry on without it); a coding agent on a council is stopped when its deadline passes (R2.3, R2.4).

### The plan gate

With an advisor on, a plan is presented only through `present_plan`. The loop holds the plan until `gate::review` returns:

- `Approved`: shown as it is, marked reviewed.
- `Open(points)`: the rounds ran out or the advisor and the agent disagree; shown with the open points beside it, so the person sees where the two differ.
- `NotReviewed(why)`: the advisor was down, had no key or ran out of time; shown marked *not reviewed*. The advisor is a quality step, never a permission check, so it never blocks the person and the loop never claims a review that did not happen.

Only plans and `ask` cards that carry a recommendation go through the gate. Replies and edits do not wait on an advisor.

### What the person sees, and what it costs

A collapsible *Advisor* row per consultation: the question, the facts sent, the verdict, the points. `AgentEvent::Usage` gains a `role` (`main` or `advisor`) so the advisor's use is its own line; the settings page shows what it used. It runs only at the gate and when the agent consults it, never on every turn.

### Tests (the interface is the test surface)

- `advisors`: the table's own checks.
- `rounds`: every step by pure input: four rounds, repeated needs, deadline.
- the reply parser: each malformed shape, hostile text in `points`.
- `gate` over a scripted `Counsel`: approved, open points, advisor down, cancel mid-round.
- the loop: with the advisor on, a plan not sent through `present_plan` is refused with the reason; with it off, the tool is not offered.

### Order

1. `advisors` table and test. 2. `rounds` and the reply parser, pure. 3. `consult` over `Counsel` with the provider adapter. 4. `consult_advisor`. 5. the Advisor row and usage `role`. 6. `gate` and `present_plan`, last.

## 2. `/mem:` in the composer

### What the person gets

Typing `/mem:` in the message box, anywhere in the message, opens a list of what memory holds about what they type after it (`/mem:release process`). Picking one puts a chip into the message, `/mem:release process`, that reads like an `@file` mention. At send, the agent is told to fetch those topics from memory first.

### Why it is not a command

Commands (`/plan`, `/auto`) are a `/` that is the whole message (`mentions::token`), because they do something the app already has a control for. `/mem:` is a mention: it can sit in the middle of a sentence, and there can be several. So it is a second kind of token beside `@`, handled where `@` is, in `mentions::token` and the host's `suggest`, not in the command list. The deletion test on a separate "memory mention" module says no: the token, the completer and the chip share the mention machinery, so this is one more kind in it.

### What happens at send

The runtime, not the model, does the fetching. For each `/mem:` mention in the message, before the first model call, the loop runs one `recall` for it (bounded by the existing `max_tokens`), and puts the result in as a visible tool row, the same row the pre-turn recall of step 4 uses. The model sees the memory already in its context and is not asked to remember to look. A topic that finds nothing says so in its row, so the person knows nothing was found rather than assuming it was used. The message text keeps the chip as the person wrote it.

This is the same step as the pre-turn recall in `agent-loop.md`, section 2: that one recalls on the whole message, this one on the topics the person named. They share one function, `recall_step`, with the topics as input; with no mentions it recalls on the message.

### Where it goes

| Change | Place |
|---|---|
| The `/mem:` token and its parse | `crates/runtime/src/mentions.rs` (pure) |
| What the list offers | host `suggest`, over memory's recall with a small `max_tokens` |
| Chips in the box | `app/src/screens/chat/Composer.tsx`, as `@` chips are |
| Fetching at send | `crates/runtime/src/recall_step.rs`, called by the loop |
| The row | the thread's tool rows, labelled *Memory* |

### Open

- Whether the list shows the memory's text or only its first line. Text is useful for choosing and costs a recall per keystroke, so the list waits for a pause in typing.
- `/mem:` with no memory (off or empty): the list says memory is off, and send drops the mention with a note rather than failing.
