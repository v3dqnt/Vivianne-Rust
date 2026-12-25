# docs/plans

Written plans for work not yet (or only partly) built: shared projects (`projects.md`, with the owner's proposal in `public-projects-proposal.md`), self-improvement, usage and telemetry, the DeepSeek Harness port (`deepseek-port.md`), what is left of it (`gaps-roadmap.md`) and its web UI (`client-ui.md`), and the findings behind computer use.

`derived-theme.md` is the plan for deriving every UI colour from background, accent and contrast, as `DESIGN.md` describes.

`workspace.md` is the design for a sidebar per workspace, tied to a shared project's GitHub repository. `workspace-stage1.md` is its first build plan.

`change-history.md` is the design for the agent's edit history, kept on this computer.

`ui-accessibility.md` is the plan for making every control answer at once, not rely on colour alone, and work from the keyboard: what an audit found, in the order to fix it.

`changes-page.md` is what to build on the Changes page after its first version: undo a moment, what ran after the edits, uncommitted moments, risk flags, and asking about a diff.

`pr-review.md` is how a second model reviews a pull request, and its edge cases.

`source-control-settings.md` is the source control settings (all projects or one) and removing agent credits when merging: what was checked, built and left.

`acp-and-usage.md` is the work on coding agents (speed, their commands, Cursor) and on usage tracking: what was found, in the order to build it.
- `settings-missing-features.md`: Settings controls with no engine yet, and what must be decided to build them.

`gpuix-ui.md` is the draft plan for rewriting the interface in TypeScript on GPUIX, over the Rust core, with the trial's results; `gpuix-host.md` is the implementation plan for its phase 2, the Rust host crate.

`gpuix-parity.md` lists where the GPUIX interface differs from the GPUI Kit one, screen by screen, with an id per gap.

`shared-agents.md` is the design for many people's agents on one project, coordinated through Supabase Realtime: presence and asks between agents, advisory leases and conflict help, local and shared project memory, the brief a joining agent gets, when main moves, and its security pass.

`agent-loop.md` is the plan for three changes to the turn loop: asking the person questions with options and diagrams, memory recalled and written throughout the work in one checked shape, and an advisor model that reviews every plan before the person sees it.

`advisor.md` is the detailed plan for steps 5 and 6 of `agent-loop.md` (the advisor list, the same-context consult, the rounds, the plan gate) and for `/mem:` in the composer, which has the agent fetch the topics a person names from memory before its first model call.

`phone-jobs.md` is the design for work sent from the phone: who does it, how orders are signed, and what a job may touch.

`memo.md` is the paused look at MeMo, memory as a small trained model: what was found, what was built and the options.

`harness-evolution.md` is the plan for one self-improving layer: a fixed set of seams for harness mechanisms, a scorecard that holds up, a loop in the repository that evolves mechanisms as code and a loop on the person's machine that tunes data per model. It builds on `self-improvement.md` and the paper "Don't Train the Model, Evolve the Harness".

`working-motion.md` is the audit of every mark that says the agent is busy (shards, spinner, pixel grid, the running thread's line): why they do not feel like one thing, and four plans to fix it.
