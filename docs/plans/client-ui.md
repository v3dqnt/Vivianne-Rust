# Building the UI of `deepseek-harness/packages/client` in the Vivianne app

Asked for: every UI element listed there. 70 packages, 63 of them `ui-*`, written in React for a web client; the app is GPUI (`crates/shell`), so each is rebuilt, not translated.

Classes below were decided from each package's summary. **Before building one, read its README and `.tsx` and diff its behaviour against what the app does.**

## A. Web-client plumbing: nothing to build in GPUI

`connection`, `hmr`, `modules`, `store`, `resources`, `web`, `ui-slots`, `ui-renderer`, `ui-session` (React adapters), `ui-settings` (settings framework), `ui-dockkit` (docking kit; the app has its own layout), `ui-primitives` (atoms; GPUI Kit is the app's set).

## B. The app has it, at least in part: diff behaviours and fill gaps

| Package | Where it is |
|---|---|
| `ui-approval` | approval cards in `chat` |
| `ui-attachment`, `file-upload`, `ui-file-drag` | `chat/composer/attachments.rs` |
| `ui-chat`, `ui-conversation`, `ui-tool` | `chat/transcript.rs`, `chat/toolcalls` |
| `ui-model-selection` | `chat/models.rs`, composer menus |
| `ui-layout`, `ui-sidebar`, `ui-sidebar-right`, `ui-workspace` | `app`, `panels`, `home` |
| `ui-sidebar-files`, `ui-sidebar-documentpreview`, `ui-file-actions`, `ui-open-in-app` | `panels` Files and Preview |
| `ui-sidebar-terminal` | `panels/terminal` |
| `ui-deliverables` | last-run card in `panels` |
| `ui-theme`, `ui-brand-official`, `locale` | `theme.rs`, appearance page (no languages) |
| `ui-settings-general`, `ui-settings-account`, `ui-settings-models`, `ui-settings-web-search`, `ui-settings-shell`, `ui-settings-agent-loop`, `ui-settings-subagent`, `ui-settings-plugins`, `ui-settings-plugin-inventory` | `settings/pages` (agent loop, subagent and plugin rows are mostly missing) |
| `ui-schedule` | Settings, Automations |

## C. The backend exists, the UI does not: build first

| Element | Package | Backend |
|---|---|---|
| Job output panels, stop | `ui-jobs` | `tools::jobs` |
| Subagent list, stop | `ui-subagent` | `runtime::orchestration` |
| Task board | `ui-agent-team` | `orchestration::team` |
| `team` switch | `ui-agent-team` | the `team` setting |
| Sandbox mode control | `ui-permission-presets` | `tools::confinement` |
| Plan-mode chip | `ui-plan` | `Mode::Plan` (composer has a mode menu) |
| Trace view | `ui-trajectory` | `runtime::query::trace` |
| Schedule management beyond pause and delete | `ui-schedule` | `runtime::schedule` |
| `@` file and session mentions, `/` menu | `ui-reference`, `ui-input-trigger`, `ui-commands`, `ui-skill` | `context` mentions, `thread_refs`, skills |
| The agent's terminals | `ui-sidebar-terminal` | `tools::terminal` |
| Secret masking in sent text | `ui-secret-mask` | none needed |
| Shortcut list and editing | `ui-shortcuts`, `shortcuts` | the app's key bindings |
| Context menus | `ui-context-menu` | none needed |

## D. No backend here: port the other half first, or leave

`ui-goal` (no goals), `ui-message-feedback` (no feedback store), `ui-user-questions` (no `ask_user_question` tool), `ui-plugin-manager`, `ui-plugin-market`, `ui-entry-customization` (`plugins` has no host), `ui-workflow-run` (no workflows), `ui-agent-preset` (profiles exist for subagents only), `ui-directory-picker-browse` and `-native` (the system picker is used), `ui-sidebar-browser` (no embedded browser view), `ui-settings-session-log`, `product-analytics` (DeepSeek's own services).

No screen is built over made-up data.

## Phases

1. **Activity in the Overview:** job output and stop, subagents and stop, task board. 
2. **Composer:** `@` files and conversations; `/` mode, thinking, attach, export, new; credentials masked in sent messages and titles, shown on request. Not built: `/model`, `/compact`, `/goal`, `/feedback` and skills (no action or backend to run), a reveal per value (it is per message), masks set in monospace.
3. **Controls:** file access (the three permission presets, per conversation in the composer and `/`, the default on Settings, Reliability), agent teamwork in the thinking menu, the plan chip. Not built: the Auto review preset (no reviewer), plan cards and review (no `submit_plan` tool).
4. **Trace view:** a Trace tab with the ledger, folding, search, a timing strip and an inspector. Not built: zoom, pan and drag on the strip, subcalls, tokens per record (only totals are kept), images in the inspector. **Schedules:** on Settings, Automations: filters, search, create and edit, records, run now, pause, delete, clear ended. Not built: RRULE, date and clock pickers, a workspace choice (delivery ignores it), the saved instruction per record, drafts kept after leaving the page, header and thread-list clock marks, the card after `schedule_create`.
5. Gap pass over class B, one area at a time.
6. Class D, with each backend, as chosen.

## Verification

The app cannot be seen from the coding session (no screenshot tool). Each element's logic is tested in `runtime`; how it looks and behaves on screen is **unverified until a person looks**.
