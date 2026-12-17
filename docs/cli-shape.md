# The shape of `viv` (R5.1)

Every command, flag, setting, environment variable, file and exit code `viv` exposes. A change to any of them is listed here in the same PR.

## Commands
- `viv [--plan|--ask|--auto] [prompt]`: chat here (reads lines from standard input when there is no prompt). `--auto` (the default) lets changes run; `--ask` asks `allow? [y/N]` at the terminal before each one; `--plan` only looks, and the line `/approve` then leaves plan mode and tells the agent to carry the plan out.
- `viv status [--json]`: version, home, workspace, number of saved threads and machines.
- `viv doctor [--json]`: checks (home writable, machines file, saved conversations readable, `.viv.json`, model and key, profiles, ssh). Exit 1 if one fails.
- `viv config list [--show-origin] [--json]`: the settings with where each came from.
- `viv sessions [--limit N] [--json]`: saved threads, newest first.
- `viv session <id> [--tail N] [--json]`: one saved thread.
- `viv profiles [--json]`: agent profiles (user, repository, built-in).
- `viv thread list [--json]`: this project's saved conversations.
- `viv thread events <id> [--from N] [--to M] [--json]`: one conversation as numbered, typed events (user, context, assistant, tool-result, checkpoint) with their turns.
- `viv thread stats <id> [--json]`: turns, steps, tool calls, failures, context messages, model and tool time of one conversation.
- `viv thread outline <id> [--json]`: every turn with a one-line prompt and a short preview of its answer.
- `viv thread fork <id> --before <turn> [--json]`: a new conversation made of the earlier turns of `<id>` (the original is untouched); prints the new id.
- `viv thread export <id> [--format jsonl|markdown|zip] [--out FILE] [--after N] [--raw]`: the conversation as a session log (`jsonl`: a `session` header, then each message with its position), a Markdown transcript, or a ZIP with both, the conversations branched from it, its attachments and a `manifest.json`. Secrets and the home folder's name are taken out of the log and transcript unless `--raw` (attachment bytes are never scanned); `--after N` skips the messages before position N (jsonl). Writes to standard output without `--out`, except `zip`, which needs `--out`. Nothing is sent anywhere.
- `viv thread search <words> [--thread ID] [--kind K] [--limit N] [--cursor C] [--all-projects] [--json]`: ranked full-text search of this project's conversations (or of one, with `--thread`); words and "quoted phrases", all required. Prints each hit's position, kind and a snippet with the matched words in `[brackets]`, and `--cursor` for the next page. `--all-projects` searches every project.
- `viv thread trace <id> [--seq N] [--json]`: which conversations this one was branched from and which came from it; with `--seq`, the events that event answers or was answered by, and the earlier state a checkpoint condensed.
- `viv thread event <id> <position> [--before N] [--after N] [--json]`: one message with up to 50 either side.
- `viv thread generations <id> [--json]`: the earlier states of a conversation that were kept when it was condensed or rewound.
- `viv thread mention <id>`: the text that mentions a conversation in a message (`@[title](viv-session:...)`).
- `viv trust [<folder>] [--remove] [--check]`: trusts a project folder (the current one by default) and the folders inside it. Until then nothing the project ships runs on its own: no language server, no `node_modules/.bin` or `.venv` program, no project checker, and its old `.viv/memory` is not read. The list is `~/.viv/agent/trusted_projects.json`; a repository cannot add itself. `--check` says whether it is (exit 1 when not); `--remove` stops trusting it.
- `viv machine add <target> [--label L] [--remote-session S]`, `list`, `status`, `reconnect <m>`, `rename <m> <label>`, `enable <m>`, `disable <m>`, `remove <m>`, `install <m> [--yes]` (all take `--json` where they print).
- `viv --machine <m> --workspace <dir> [--auto|--plan] <prompt>`: run a prompt on a machine.
- `viv [--session S] server run|start|stop|status|sessions|delete <name>`: this machine's server.
- `viv [--session S] remote-client-bridge [--check] [--idle-timeout-v1]`: run by `ssh` on the machine.

## Global flags
- `--session S`: the server session (default `default`, or `$VIV_SESSION`).

## Exit codes
0 success; 1 failure (a failed check, a failed run); 2 usage error.

## Environment
`VIV_TEAM` (on by default: an agent and its subagents share a task board; `0` turns it off; also the `team` key of `settings.json`, never of a repository), `VIV_SANDBOX` (the standing file sandbox mode: `read-only`, `workspace-write` or `danger-full-access`, the default; also the `sandbox` key of `settings.json`, never of a repository; an unknown value means `read-only`), `VIV_RUN_CODE_STATE` (`persistent` keeps a REPL environment for `run_code` programs within a conversation; anything else, or unset, gives each program a fresh one), `VIV_SOFFICE` (the LibreOffice executable used to convert Office files to PDF; otherwise `PATH` and the usual install places are searched), `VIV_AGENTS_HOME` (replaces `~/.agents`, the shared agents folder whose `AGENTS.md` is read as the user's instructions), `VIV_HOME` (replaces `~/.viv`; must be an absolute folder that is not a root or the home folder), `VIV_SESSION`, `VIV_SSH` (the ssh program), `VIV_MODEL`, `VIV_PROVIDER`, `VIV_MAX_AGENT_STEPS`, `VIV_MAX_TOOL_RESULT_BYTES`, `VIV_REMOTE_BINARY` (a file to install on a machine), `VIV_WORST_CASE` (`1` makes a debug build of the app show the longest and oddest values in place of the real ones; a release build ignores it), `VIV_RELEASE_BASE` (an https folder with `viv-<os>-<arch>` and its `.sha256`).

## Files
`~/.viv/AGENTS.md` and `~/.agents/AGENTS.md` (the user's own instructions; `AGENTS.local.md` and `CLAUDE.md` / `CLAUDE.local.md` beside any `AGENTS.md` in the project or here are read too), `~/.viv/agent/settings.json`, `~/.viv/agent/viv-ui-state.json` (what the app remembers; its `appearance` key holds `mode`: `dark`, `light` or `system`; `scale`: 0.8 to 1.4; `density`: `comfortable` or `compact`; `width`: `narrow`, `normal` or `wide`; `visuals`: `helps` (the default), `always` or `never`, whether the chat draws charts), `~/.viv/agent/viv-layout.json` (what Settings, Layout & shortcuts saved: `sidebar_side`: `left` or `right`; `shortcuts`: by shortcut id, the keys as written, such as `"chat.new": "Mod+Shift+N"`, listed only where they differ from the default; `Mod` is Ctrl on Windows and Linux and Cmd on a Mac; a value this build cannot read, or one another row already has, falls back to that row's default), `~/.viv/agent/threads/<id>.jsonl` (the conversation as an append-only log: a header line with `"version"`, then one line per message and per settings change; a log from a newer Vivianne is left untouched and reported by `viv doctor`; a half line at the end is ignored), `~/.viv/agent/threads/<id>.g<N>.jsonl.gz` (an earlier state of the conversation, kept when it was condensed or rewound), `~/.viv/agent/schedules.json` (scheduled tasks, also listed under Settings, Automations; the model manages them with the `schedule_create`, `schedule_list`, `schedule_view` and `schedule_edit` tools, and the open app delivers them), `~/.viv/agent/search.db` (the full-text index of saved conversations, rebuilt from them when missing, damaged or from another version), `~/.viv/agent/threads/<id>.proj.json` (saved figures and outline, rebuilt when they do not match the conversation), `~/.viv/agent/threads/<id>.v<N>.bak` (the original of a thread an older Vivianne saved as one `<id>.json`, kept when it was carried forward from format N), `~/.viv/agent/threads/<id>.lock` (held by whoever is writing that conversation), `~/.viv/agent/tool-results/<id>.txt`, `~/.viv/client/machines.json`, `~/.viv/client/machine-metadata.json`, `~/.viv/client/ssh/`, `~/.viv/server/sessions/<name>/` (`session.json`, `session-snapshots/`, `session-backups/`), `~/.viv/agents/<name>/` and `<repo>/.viv/agents/<name>/` (`profile.json`, `prompt.md`), `<repo>/.viv.json` (repo-safe settings only), `~/.viv/agent-detection/<agent>.toml`.

Coding agents: `~/.viv/acp-registry.json` (the last list of agents fetched), `~/.viv/acp-ready.json` (agents that have started once here), `~/.viv/acp-sessions.json` (the session each thread has with each agent), `~/.viv/acp-models.json` (per agent: `preferred` model, the `known` models and `commands` it offered last, whether it is `signed_in`, and whether it was last `refused` for want of a sign-in), `~/.viv/acp-limits.json` (per agent, what it last said of the plan's limits: `kind`, `status`, `resets_at`, `used`), `~/.viv/agents/<id>/` (an installed agent; a downloaded one's program is under `program/`, as in `~/.viv/agents/cursor/program`). In the saved usage totals, `saved` is what prompt caching saved over the requests whose model has known prices.

Source control: `~/.viv/agent/source-control.json` (`all`, and `projects` by project id or folder, each holding only what it sets: `remove_agent_credits`, `writing` (`conventions` or `plain`), `follow_templates`, `writer` (`provider` and `model`, or null for the app's default), `reviewer`, `automatic_review`, `review_thread` (`author` or `new`), `github`, `review_guides`; never read from a repository), `~/.viv/agent/reviews/` (the chosen reviewer, which thread opened which pull request, and finished reviews).

## Settings
`max_agent_steps` (default 100), `max_tool_result_bytes` (default 65536, at least 1024); layers: flag, environment, `settings.json` (workspace then top level), `.viv.json`, default.

Reliability settings, in `settings.json` only (a repository's `.viv.json` cannot set them, R4.4; the Settings page writes them):
- `shellTimeoutSecs` (default 120, kept within 5 to 600): the `shell` tool's timeout when a call gives no `timeout_secs`; a call's own value is still capped at 600.
- `maxActiveSubagents` (default 6, kept within 1 to 16): how many subagents may work at once.
- `autoRetryEnabled` (on unless `false`): retry temporary failures.
- `fallbackModels` (a list of `{"provider": ..., "id": ...}`, tried in order after the selected model): the Settings page writes it and drops the older single `fallbackModel` entry, which is still read.
- `advisorModel` (`{"provider": ..., "id": ...}`; off when absent): the second model that reviews plans. Only an exact entry of the fixed list in `crates/core/src/advisors.rs` with a key for its provider is used; any other value means no advisor. Settings only, never a repository's `.viv.json`. With one set, the agent is offered `consult_advisor` and `present_plan`.
- `councilMembers` (a list of `{"kind": "api", "provider": ..., "id": ...}` and `{"kind": "acp", "agent": "<registry id>"}`; off when absent): an LLM council, separate from the advisor. 3 to 7 distinct members, API models and coding agents in any mix; every api member needs a key for its provider (otherwise the council is off and the reason goes to the debug log). Settings only, never a repository's `.viv.json`. With one set (it wins over `advisorModel`), the agent is offered `council_review`.
- `councilModels` (a list of `{"provider": ..., "id": ...}`; off when absent or when it breaks a rule): a council in place of one advisor. It needs at least 3 entries, each an exact entry of the list in `crates/core/src/advisors.rs`, each from a different provider, and a key for every provider; otherwise there is no council (and `advisorModel`, if set, is used). Settings only, never a repository's `.viv.json`. Each question goes to every member at once, with the same system text and messages; a strict majority of those who answer decides, a dissenter's points are shown with its name, and a council where fewer than 2 answer counts as unavailable.
- `toolTuningEnabled` (off unless `true`) and `toolTuningModel` (`{"provider", "model"}`; nothing is tuned without one): while the app is idle, that model may rewrite a tool's description and argument names from its recorded mistakes, inside a fence (see `crates/tools/src/tuning`). A person's revert in Settings is final for that wording.
- `watchEnabled` (on unless `false`) and `watchLedger` (off unless `true`): the watch, which nudges the agent to prove claims, stop repeating a failing step, put back weakened tests and keep to the request (see `crates/runtime/src/watch`); and whether its judgements are kept in `~/.viv/agent/watch/` as training data.
- `archiveOldThreads` (on unless `false`): a conversation untouched for 90 days, not in use and not the source of a fork, shrinks to its name, a summary and a context file, at most 5 a day while idle; the whole conversation is kept compressed for 30 days and can be restored in Settings (`crates/runtime/src/dormant`). The summary is written by the current chat model from a masked excerpt.
- `updateFeedUrl` (default `https://github.com/v3dqnt/vivianne-releases/releases/latest/download/latest-rs.json`): where Settings → Updates looks for a newer build. The feed is `{version, notes, pub_date, platforms: {"windows-x86_64"|"darwin-aarch64"|…: {url, signature}}}`, the Tauri shape; `signature` is the base64 of the minisign `.sig`, checked against the release key built into the app. It must be https (http only to localhost), and a build's `url` must be on the project's own downloads or the feed's own host. Nothing is downloaded until Download is pressed, and the installer is opened, not run in place, only after the signature matched. The default is `latest-rs.json`, not the old app's `latest.json`, which lists the old app's installers.
- `reflectOnUse` (on unless `false`): notes of how the computer and browser tools were used (tool, worked or not, a failure class, a site's host) are read by the current chat model into short do's and don'ts, kept apart from the vendor's guide; failed desktop calls also keep a whole-screen picture on this machine for 14 days. The browser's skill file `~/.viv/skills/agent-browser/SKILL.md` is the vendor's text for the installed version plus those notes.
- `hivemindEnabled` (off unless `true`) and `hivemindModel` (`{"provider", "model"}`): after 10 minutes idle, that model turns recent finished sessions into scrubbed training records, kept compressed under `~/.viv/agent/hivemind`; Settings can export them to one file. Nothing is sent anywhere.
- `sandbox`, `team` and `projects_hub_url` are also user settings only.

`~/.viv/agent/settings.json` is not rewritten when it cannot be read: a file that is not a JSON object is left unchanged and the change is refused.

## Saved message fields
A saved message may carry `context` (`{"kind": "agent-instructions" | "time-context" | "tmux-context" | "session-reference", ...}`: the app added it for the model, so it is not shown in the transcript or counted as something the person typed) and `at` (milliseconds since the epoch when it was added). Both are optional; an unknown `kind` reads as absent, so an older build still opens the thread.

## Message syntax
Sending a message while the agent is working steers the run: the agent reads it before its next model call, and a reply that was about to end goes on to answer it. A coding agent that runs its own loop cannot be steered, and says so.
`@path` and `@"path with spaces"` name a file or folder in the prompt; `@[label](viv-session:<id>)` names another saved conversation (at most 3 per message), whose typed messages and replies are quoted to the model as an untrusted snapshot.
`/mem:"two words"` or `/mem:word`, anywhere in a message (at most 5, each up to 200 characters), names a topic to fetch from memory: before the first model call the app puts what memory holds on it (saved facts included, up to 8 lines) in front of the model, or says that memory holds nothing on it; nothing is fetched while memory is off. In the app's message box, `/mem:` opens a list of what memory holds on the words typed, and picking one writes the quoted topic.

## Build profiles
`dev` (line tables only, no debug info for dependencies), `debugging` (`dev` with full debug info: `cargo build --profile debugging`), `release` (thin LTO, one codegen unit, debug info stripped).

## Tools
`run_code` (runs a JavaScript program that can call only the read-only tools: `read`, `ls`, `grep`, `code_search`, `glob`, as async functions; argument `code`; limits 60 s, 64 MiB, 50 calls, 64 KiB of output; look-only, so it needs no approval and works in Plan mode). With `VIV_RUN_CODE_STATE=persistent` its programs are REPL programs and top-level variables survive from one call to the next within a conversation.

While a sandbox mode is standing, `write` and `edit` refuse under `read-only`, `shell` runs confined (and is refused where the mode cannot be enforced). On Windows `viv` and the app restart themselves with the hidden first argument `--viv-sandbox-run` to run it; `workspace-write` there permanently changes the project folder's access list and integrity label (`crates/sandbox/src/windows/README.md`) and takes `sandbox_permissions` with `justification` to ask for one strictly wider mode, which asks the user in every approval mode.

`search_threads` (words and "quoted phrases" in this project's conversations; look-only), `list_threads`, `read_thread`, and `schedule_create`, `schedule_list`, `schedule_view`, `schedule_edit` are offered by the app, `viv` and the remote server alike; scheduled tasks are delivered only by the open app.

`shell` takes `run_in_background`, and a command that outlasts `timeout_secs` moves to a background job instead of being killed. `job_output` and `job_list` (look-only) and `job_kill` (asks) manage jobs; the agent is told when one ends. Jobs end with the agent that started them: choosing another model, closing the app, the end of a one-shot `viv` run or of a remote request.

`terminal_open`, `terminal_send`, `terminal_signal`, `terminal_close` (ask) and `terminal_read`, `terminal_list` (look-only) keep shells whose state survives between calls; they end with the agent that opened them.

`viv acp` (no arguments) serves the Agent Client Protocol, version 1, on standard input and output: other programs create sessions in a folder, prompt them and answer permission requests. Standard output carries only protocol messages. The model is chosen as for `viv` itself.

`task`, `task_output`, `wait_tasks`, `kill_task` (asks) and `list_subagent_profiles` run subagents on every surface. A subagent is read-only unless the thread is in Auto mode. `task` takes `agent`, an Agent Client Protocol registry id, to have that coding agent do the work; this is refused outside Auto mode and while a sandbox mode is set. A subagent is held to the sandbox mode of the thread that started it, not to the `sandbox` setting. The app can set that mode per thread and remembers it in its own state; `viv` resuming the thread uses the setting.

With the `team` setting on, `team_task_create`, `team_task_list`, `team_task_get` and `team_task_update` (none ask) keep a task board the conversation's agent and its subagents share, in `~/.viv/agent/teams/<thread>.json`.

`working_directory` (reads the directory relative paths and commands start from, or moves it with `path`, to an existing directory inside the project; it can never leave the project, and a move is replayed from the saved conversation when it is resumed; look-only, so it needs no approval and works in Plan mode).

`convert_to_pdf` (converts a .doc/.docx/.xls/.xlsx/.ppt/.pptx in the project to a PDF with an installed LibreOffice; arguments `path`, `output?`, `overwrite?`; writes a file, so it asks in Ask mode and is refused in Plan mode; offered only when LibreOffice is found).

`present` (declares up to 8 existing files as final deliverables; arguments `files: [{path, description?}]`; result lines `Presented <absolute path>`; look-only, so it needs no approval and works in Plan mode).

`ask` (argument `questions`: one to four, each with `id`, `question`, optional `header`, `detail`, `options` (two to six, each with `label`, optional `description` and `diagram`), `multiSelect` and `diagram`; a diagram is `nodes` (at most 12: `id`, `label` of at most 80 characters, `kind` of `box`, `service`, `store`, `person` or `note`), `edges` (at most 20: `from`, `to`, optional `label`, `style` of `solid` or `dashed`) and `layout` of `left_to_right` or `top_to_bottom`; any other field is refused). The call waits for the person, with no limit of its own beyond seven days, and returns each question with what was chosen, written, or skipped. At most three calls to `ask` in a turn. Look-only, so it needs no approval and works in Plan mode. It is offered only where a person is there to answer: in the app, and in `viv` when its input is a terminal; a piped run, a subagent and an automation are not offered it. In `viv` a question is written with its options numbered and a diagram as lines of text; a number picks an option, other words are the person's own answer, and an empty line skips. The `--json` and ACP surfaces do not carry questions yet.

`consult_advisor` (arguments `question`, `facts` (each a short statement with its source) and optional `draft`; look-only) asks the advisor, a model with no tools that is sent the same system text and messages as the agent followed by its own turn, to answer `approve`, `revise` (with `points`, at most 8) or `need_facts` (with `needs`, which the agent finds out and sends back). A discussion ends after four rounds, or when the same needs come twice running; a round that takes over 180 seconds, or a reply that is malformed twice, counts as the advisor being unavailable. `present_plan` (argument `plan`, optional `facts`; look-only) reviews a plan once and answers REVIEWED, OPEN POINTS, NOT FULLY REVIEWED or NOT REVIEWED; the advisor is a quality step and never blocks the person. Both are offered only when `advisorModel` is set. In Plan mode with an advisor on, a plan written as a plain reply is sent back once with a reminder to go through `present_plan` (never twice: the advisor does not block); the app shows a plan sent that way as a plan card of its own, with the review and the approval on it.

`council_review` (arguments `question`, `facts`, optional `draft`; look-only) puts finished work to the council: every member is sent the same system text and messages followed by the review instruction, at once. API members answer as models; ACP members are run read-only as coding agents in the project folder. A strict majority of those who answer decides (`approve`; a tie is never an approve), a dissenter's points are shown tagged with its name, and fewer than 2 answering counts as the council being unavailable. The same four-round and repeated-needs limits as the advisor apply. In the thread the row reads "Council reviewing…" while it runs, then "Council reviewed" with the verdict; the advisor's rows read "Consulting the advisor…" and "Advisor reviewing the plan…".


`generate_media` (asks; arguments `kind`: `image`, `video` or `audio`, `prompt` (at most 4000 characters), optional `input`) makes media with the model the person picked for that kind in `settings.json` `media.<kind>` = `{service: "fal" | "higgsfield", model}` (Settings, Providers, Media). There are no defaults: a kind with no pick is off, and with no pick that has a key the tool is not offered at all. Files go under `~/.viv/agent/media/<day>/`, never in the project; it answers `Saved <kind> to <path>` per file. Keys: the system keychain under `fal` and `higgsfield`, else `FAL_KEY`, or `HF_API_KEY_ID` and `HF_API_KEY_SECRET`; a Higgsfield key is saved as `id:secret`. The key goes only to `queue.fal.run` or `api.higgsfield.ai`. Safeguards: 60 s per call; a submit retried only when the connection never opened, with an `Idempotency-Key`; up to 5 failed status checks in a row; a deadline of 4 minutes (image, audio) or 12 (video), after which the job is cancelled; downloads without the key, at most 300 MiB, retried, written to `.part` first.
## Change-recording settings
`max_changed_files` (500), `max_changed_file_bytes` (2097152), `change_diff_timeout_ms` (100), `change_git_timeout_ms` (30000), `change_git_output_max_bytes` (8388608). Environment: `VIV_MAX_CHANGED_FILES`, `VIV_MAX_CHANGED_FILE_BYTES`, `VIV_CHANGE_DIFF_TIMEOUT_MS`, `VIV_CHANGE_GIT_TIMEOUT_MS`, `VIV_CHANGE_GIT_OUTPUT_MAX_BYTES`. Layers: environment, `settings.json` (workspace then top level), default; `.viv.json` cannot set them (R4.4). A value of 0 is raised to 1. Listed by `viv config list --show-origin`.

## Memory settings
`memoryEmbedder` in `settings.json` (a user setting only; a repository's `.viv.json` cannot set it, R4.4): the cloud search engine the Memory page writes. An object `{"provider", "model", "prefer"}`: `provider` is one of `openai`, `nebius`, `nvidia-nim` or `nvidia`; `model` is the embedding model's id; `prefer` is `cloud` to search with it first, anything else keeps the local engine first. A missing or unsupported value means no cloud engine (the local one). Written by the Memory page, which checks that the provider is one of those four before saving.

## Routing settings
`routing` in `settings.json` (a user setting only; a repository's `.viv.json` cannot set it, R4.4), written by Settings, Providers, Routing: `enabled` and `auto` (booleans); `quick` and `tiers.easy` / `tiers.medium` / `tiers.hard` (a model `{"id", "api", "provider", "contextWindow", …}` or null); `sorter`: `rules` (the default, and the meaning of any other value), `laya` (the local model, when installed and on) or `jev` (the hosted model, when a key is saved; the request's text is sent to it); `custom`: at most 20 of `{"when", "model", "thinking"}` (`thinking`: `off`, `low`, `medium`, `high`, or null to leave it to automatic reasoning), the person's own conditions, `when` being at most 300 characters of phrases separated by commas, semicolons, new lines or "or". With `enabled` on, a sent message meeting a condition goes to its model; otherwise, with `auto` on, to the tier for how hard it is. Only that turn changes model, and never on a coding agent. `autoThinking` (boolean): with routing on, each message's thinking is set by the rules: high for critical work (production, security, payments, migrations), low for prototyping and quick tries, otherwise by how hard it is. `layaEnabled` (boolean) turns Laya on. The Jev key is kept in the system keychain under `jev`; an older `jevApiKey` in `settings.json` and `TYPESAFE_API_KEY` are still read after it.


A routing target (a tier, the quick model or a condition) and the advisor (`advisorModel`) may be a coding agent: provider `harness`, id the agent's. A routed turn is handed to that agent and the next one comes back; as the advisor it runs read-only in the project folder, like a council seat. Routing is switched on and off from the composer's model picker as well as here.
## viv-hub (the shared-projects service)

Commands (a usage error exits 2, a failure 1):

Fewer turns, smaller results (`crates/tools/src/economy/`), an experiment that is off unless turned on: the `economyTools` key of `settings.json` (or of a workspace's settings; never of a repository's `.viv.json`) or `VIV_ECONOMY_TOOLS=1` (`0` turns it off; the environment wins); `viv config list --show-origin` shows it as `economy_tools`. While it is off the tools, what the model is told of them and what they do, are the conventional ones and none of the following exists. While it is on: `edit` takes `verify` (a shell command run right after the edit, in the same sandbox mode as `shell`; the approval card says `edit <path>, then runs: <command>`) and `verify_timeout_secs` (default 60, max 100), and returns the check as `PASS` with one line, or `FAIL (exit N)` with the error lines, the tail, and the few source lines each named `file:line` shows (files inside the project only; private-looking files never). A `not found` says where the same text is with other spacing, or the closest line, and what is written there; a text that matches more than once names the lines. `read` takes `paths` (up to 30, each optionally `path:first-last`; one size limit of 50,000 bytes shared, short files whole), `outline` (symbols with line ranges, for Rust, TypeScript/JavaScript, Python, Go, Java, Kotlin, C#, Swift and Markdown) and `symbol` (comma-separated, `Class.method` works); `path` is only required when `paths` is not given. `shell` takes `compact` (a pass as one line, a failure as its error lines and source), for builds, tests and lint only. `edit`'s time limit is the file tools' 60 s plus 100 s for a check.

- `viv-hub serve [--db FILE] [--addr HOST:PORT] [--tls-in-front]`: serves until Ctrl+C. Defaults: `viv-hub.db` here, `127.0.0.1:8787`. It speaks plain HTTP and refuses a non-loopback address without `--tls-in-front`. `--sign-in-issuer https://HOST` with `--sign-in-client-id ID` (both or neither) turns on browser sign-in through an OpenID Connect provider such as Clerk (register `http://127.0.0.1:47831/callback` as the redirect URI there): a public client with PKCE, so no secret is configured, and a value starting `sk_` is refused.
- `viv-hub token issue <user> [--db FILE] [--days N]`: prints a new token once (30 days by default, at most 365). `<user>` is letters, digits, `-`, `_`, `.`, at most 64. This is the operator's bootstrap and still works with sign-in on.
- `viv-hub token revoke <user> [--db FILE]`: removes all of a person's tokens.

With nothing saved the app uses `https://www.ninesi.xyz/vivianne`. It keeps another service's address as `projects_hub_url` in `settings.json` (a user setting only; a repository cannot set it) and the person's token in the system keychain under that address. `https://` is required except for a service on this machine.

State: one SQLite file (`user_version` 3, upgraded in place from 1 or 2; a newer one is refused and left as it is), with its `-wal` and `-shm` files. No environment variables or settings.

HTTP, JSON in and out. Every call but the directory and sign-in needs `Authorization: Bearer <token>`. `Idempotency-Key` (1 to 64 letters, digits, hyphens) makes a repeated create or join request return the first result. Bodies are at most 64 KiB, must be `application/json` (otherwise 415), and may hold only the fields a call takes: an extra field is a 400, never merged. `OPTIONS` is 405: the service is for the app, not for browsers, so there are no CORS headers. Errors are `{"error": text, "request_id": id}` with 400, 401, 403, 404, 405, 408, 409, 413, 415, 429, 500 or 503; the id is also in the log line, and nothing else of the request is. A project the caller may not see answers like a missing one. Replies carry `cache-control: no-store`, `x-content-type-options: nosniff` and `referrer-policy: no-referrer`.

Limits (counted in memory by each running instance, so a host's own firewall is still the real defence against a flood), each answering 429 with `retry_after` seconds in the body and `Retry-After` in the header: 240 calls a minute from one address; 10 sign-ins a minute and 30 channel tokens a minute from one address; 300 calls a minute with one session; 20 new things (a project, an invitation, a join request, an ownership offer) an hour with one session; 30 changes to your own page (`PUT /v1/me`) an hour with one session; and an address that sent 20 unknown tokens or refused sign-ins in five minutes is slowed for every call that sends credentials. Pages are at most 50. Every call to the database and to the provider has a timeout (10 and 15 seconds). A line of JSON goes to stderr for each sign-in, 401, 403, 429 and 5xx: event, request id, status, method, the route with ids taken out, and a short hash of the address.

| Call | Body |
|---|---|
| `GET /v1/health` | (no token; `{"ok": true}`, nothing else) |
| `GET /v1/directory?q=TEXT&category=NAME&after=SLUG` | |
| `GET /v1/mine` | (your projects, invitations and waiting requests) |
| `GET /v1/projects/{id}/me` | (your role, status, waiting request and `offered_ownership`) |
| `PUT /v1/projects/{id}/listing` | `revision`, `name`, `summary?`, `about?`. On a listed project, words the check would hold are refused (422) |
| `GET /v1/sign-in` | (no token: the provider's sign-in page, client id and scope; 404 when not set up) |
| `POST /v1/sign-in` | `code`, `code_verifier`, `redirect_uri` (a loopback callback); returns a 30-day `token`, `user`, `name?` (the handle stands in when the account has no display name), `username?` and `avatar?` (an `https` picture address; no email is asked for) |
| `POST /v1/sign-in/session` | the bearer is the website's Clerk session token (RS256, checked against the issuer's published keys; `iss`, `exp`, and `azp` one of `HUB_SESSION_ORIGINS`) and there is no body; returns `{token, user}` with a hub token good one hour; 401 for a token that is wrong in any way, 404 when the service has no `HUB_SESSION_ORIGINS` |
| `POST /v1/realtime-token` | (no body; the session token asks) returns `token`, a JWT signed ES256 by the hub with `role` and `aud` `authenticated`, `sub` the caller, good 15 minutes, and `expires_at` in seconds, plus `url` (`https://<ref>.supabase.co`) and `key` (the publishable key) when the host gives them (`SignIns::with_channel`); 401 without a session, 404 when the service has no `HUB_REALTIME_KEY` |
| `POST /v1/sign-out` | (ends the token that asks) |
| `GET /v1/me` | returns `user`, `name?`, `bio` (plain text, at most 500 characters), `avatar?` and `banner?` (paths in file storage, not web addresses) |
| `PUT /v1/me` | `name?`, `bio?`, `avatar?`, `banner?` (a field left out is left alone; a picture is a path of the form `<user>/avatar-<number>.<ext>` (or `banner-`) in the caller's own folder, `""` takes it away; any other field or path is a 400; the caller is always the token's user); returns the page as `GET /v1/me`. A later sign-in does not replace a name set here |
| `PUT /v1/me/handle` | `handle` (3 to 30 of `a-z`, `0-9`, `-`; stored lowercase; 409 when taken), `hiddenFromSearch?`; returns as `GET /v1/me/projects` |
| `GET /v1/me/projects` | returns `handle?`, `hiddenFromSearch`, `projects` (each `id`, `name`, `description`, `language?`, `github?`, `shown`) |
| `PUT /v1/me/projects` | `projects` (at most 200; each `id`, `name`, `language?`, `github?` as `https://github.com/<owner>/<repo>`): adds or updates, never removes, never changes `shown` or `description` |
| `PUT /v1/me/projects/<id>/shown` | `shown` |
| `PUT /v1/me/projects/<id>/description` | `description` (plain text, at most 300 characters) |
| `DELETE /v1/me/projects/<id>` | removes one |
| `GET /v1/friends` | returns `handle?`, `friends`, `asked_me`, `i_asked` (each `handle`, `name?`, `avatar?`, `since`) |
| `POST /v1/friends` | `handle`: asks them, or accepts if they asked first (409 without a handle of your own, 400 for yourself, 429 at 50 waiting, 409 at 1000 friends); returns as `GET` |
| `POST /v1/friends/<handle>/accept` | accepts their request; returns as `GET` |
| `DELETE /v1/friends/<handle>` | declines, withdraws or unfriends; returns as `GET` |
| `GET /v1/people/<handle>` | no sign-in; `handle`, `name?`, `bio`, `avatar?`, `banner?`, `projects` (shown ones: `id`, `name`, `description`, `language?`, `github?`); 404 when no one has it |
| `GET /v1/people?q=` | no sign-in; `people` (at most 20: `handle`, `name?`, `avatar?`), matching handle or name as typed |
| `POST /v1/me/picture` | `kind` (`avatar` or `banner`), `ext` (`png`, `jpg`, `webp`, `gif`); returns `path` and `url`: `PUT` the file's bytes to `url` (a one-use address in the `profiles` file bucket, which the hub asks for with the storage's service key; the file is checked by its bytes and at most 2 MB), then name `path` in `PUT /v1/me`. 401 without a session, 404 when the service has no `SUPABASE_URL` and `SUPABASE_SERVICE_ROLE_KEY` |
| `POST /v1/projects` | `slug`, `name`, `summary?`, `visibility?`, `join_policy?`, `about?` |
| `GET /v1/projects/{id}` | |
| `PUT /v1/projects/{id}/visibility` | `visibility`. A project becomes listed (active and public) only through a passed check: otherwise 409 |
| `PUT /v1/projects/{id}/lifecycle` | `lifecycle`, with the same rule as `visibility` |
| `POST /v1/projects/{id}/publish` | `sha?` (a full commit id on the linked repository; empty reads its default branch), `findings?` (what the app found there: `severity` `block`/`review`, `path`, `what`; at most 50; they can only add to the service's own). The service checks the listing's words and, with a linked repository, its files, install scripts and the `.vivianne` file naming the project at that commit. Returns `review` (`state` `checked`, `held`, `approved` or `refused`, `sha`, `findings`, `note`) and `project`; `checked`, or `approved` for the same commit, listing and repository, lists it. Owners only |
| `GET /v1/projects/{id}/review` | the latest `review`, or null. Owners only |
| `GET /v1/reviews` | `held`: projects waiting for a reviewer, with `project`, `repository` and `review`. Only the ids in `HUB_REVIEWERS`; 403 for anyone else |
| `POST /v1/reviews/{id}` | `approve`, `note?` (at most 500). Decides a held project; 409 when it is not held. Reviewers only |
| `PUT /v1/projects/{id}/repository` | `revision`, `repository?` (`owner/name` or a github.com address; absent or null clears it; the owner only) |
| `GET /v1/projects/{id}/page` | Anyone who sees the project. Returns `media` (`id`, `kind` `icon`/`screenshot`/`video`, `position`, `file` or `url`, `caption`), `changes` (`id`, `version`, `released_on` `YYYY-MM-DD`, `notes`), `contributors` (`login`, `avatar`, `commits`, read from the linked GitHub repository at most every 6 hours), `releases` (`tag`, `name`, `published_on`, `notes`, `url`, read from GitHub on each call; up to 20), `can_edit`, and `storage` (where `file` paths are read from) |
| `POST /v1/projects/{id}/page/upload` | `kind` (`icon` or `screenshot`), `ext`; returns `path` and `url` as `POST /v1/me/picture` does, in the `project-media` bucket. Owners and maintainers |
| `POST /v1/projects/{id}/page/media` | `kind`, then `file` (an uploaded `path`) for a picture or `url` (https) for a video, `caption?` (one line, at most 200). At most 1 icon (a new one replaces it), 12 screenshots, 4 videos. Owners and maintainers |
| `DELETE /v1/projects/{id}/page/media/{media}` | Owners and maintainers |
| `POST /v1/projects/{id}/page/changes`, `PUT …/changes/{change}` | `version` (1 to 40 characters), `released_on` (`YYYY-MM-DD`), `notes` (at most 20000). At most 200 entries. Owners and maintainers |
| `DELETE /v1/projects/{id}/page/changes/{change}` | Owners and maintainers |
| `GET /v1/projects/{id}/members?after=USER` | |
| `PUT /v1/projects/{id}/members/{user}/role` | `role` |
| `PUT /v1/projects/{id}/members/{user}/status` | `status`, `block?` |
| `POST /v1/projects/{id}/invitations` | `user`, `role` |
| `POST /v1/projects/{id}/invitations/accept` | |
| `POST /v1/projects/{id}/join-requests` | `note?` |
| `GET /v1/projects/{id}/join-requests` | |
| `POST /v1/join-requests/{id}/decide` | `revision`, `approve_as?` (absent rejects) |
| `POST /v1/join-requests/{id}/withdraw` | |
| `POST /v1/projects/{id}/owner/offer` | `user`, `confirmed` |
| `POST /v1/projects/{id}/owner/accept` | |
| `GET /v1/projects/{id}/audit` | |

`about` is `description?`, `category?` (`app`, `library`, `tool`, `game`, `infrastructure`, `data`, `ai`, `docs`, `other`), `tags?` (up to 8), `guidance?`. Names and texts may hold no control or text-direction characters.

Values are snake case: visibility `public`, `private`; join policy `open`, `approval`, `invite_only`, `closed`; lifecycle `draft`, `active`, `archived`, `deletion_pending`; role `viewer`, `contributor`, `maintainer`, `admin`, `owner`; status `active`, `suspended`, `removed`.


## Questions, memory rows and taking a memory back

- A question the agent asked (`ask`) that was still open when the app closed comes back open when the thread is opened, as a question item with an id starting `late-`. Answering it sends the answers as the person's next message, with the questions, and the agent carries on. A question is only open again if nothing was said after it.
- What memory had on a request is shown in the transcript as a `memory_recall` row ("Recalled from memory"), live and after reopening the thread; its text is what the model was given.
- `remember` reports the full id of what it wrote (`details.memory`); its row has a "Forget it" button, which calls `forgetMemory(id)` on the conversation (`forget_id` in `crates/memory`).

## A reason on every call (`why`)

- Every tool of the agent's own box (not an MCP server's) takes one more optional string argument, `why`: a few words on why the call is made. It is added to each tool's parameters where the box gives the model its definitions (`Toolbox::definitions`), is never required, and a tool that already declares an argument of that name keeps its own.
- No tool reads it. The self-tuning layer does not see it either: `note_call`, `tuning_hint` and `tuned_arguments` take it out before they compare the arguments with the schema, so it is never recorded as an unknown argument.
- It stays in the call's `args` in the saved thread and in the `tool` item an interface is sent. The app shows it under the call's row (`tool-why-<id>`); an interface that does not know it ignores it.


## Multiplayer invitations

The Multiplayer page (was Pair) makes invitation links `vivianne://join?v=1&kind=pair&code=…&token=…&name=…&project=…[&remote=…]`. A link works once, for 24 hours, and can be revoked; `~/.viv/client/invites.json` keeps only SHA-256 hashes. A link's `remote` must be a plain `https://`, `ssh://` or `user@host:path` address with no password. The hello frame gains an optional `invite` field, ignored by the old app. Pairing by code stays, under "Pair with a code instead". Links are shared in their web form, `https://invite.ninesi.xyz/#…` (the secret after `#` never reaches a server); the website asks for a Vivianne sign-in, then opens `vivianne://join?…`, or offers the download. Both forms, and `https://www.ninesi.xyz/vivianne/invite#…`, are accepted when pasted. `bun src/main.tsx <link>` opens the Multiplayer page with the link. `app/scripts/register-links.ts` registers the scheme on Windows for a development checkout; a packaged app's installer does that.
