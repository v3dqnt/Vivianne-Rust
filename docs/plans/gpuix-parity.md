# GPUIX parity with the GPUI Kit interface

What the old interface (`crates/shell` and `crates/ui-*`) does, and where `app/` differs. Built from reading the old source. Each gap has an id, so a test or commit can name it. `[host]` marks a gap whose logic `vivianne-host` already has, so only the interface is missing.

Every ui crate has been read; its source was packed into numbered chunks while reading: shell c01-c03, ui-base c04-c05, ui-chat c06-c10, ui-home c11, ui-panels c12-c16, ui-git c17-c21, ui-settings c22-c31, ui-signin c32, ui-usage c33, ui-explore c34-c36, ui-characters c37.

## Window shell (`crates/shell`)

### Old layout
- Window 1100 x 680. The sidebar is full height (248 wide), on the side Settings chose; it can be hidden. Beside it a column: a title strip, the page, then the terminal when open.
- Title strip (canvas colour, no line under it, drags the window): a "show sidebar" button when the sidebar is hidden; a back arrow on Trace; the page name (small, semibold, muted) for Inbox, Issues, Reviews, Changes and Trace; at the right the dev server control, the terminal toggle, on a thread a `...` menu (Export as Markdown, Export with attachments (ZIP), Show trace), and the window buttons.
- Dev server control, only for a folder that has one: "Start dev server" (tip: the command), "Dev server failed" (tip: the error), "Stop dev server" (tip: Starting), or the address (opens it) and "Stop".
- Terminal under the page: a hairline above, recess ground, a "Terminal" heading with a close button. One shell per folder, kept; an exited one is replaced; closing returns focus to the chat.
- Sidebar banner, 132 high: the chosen picture (cover) or a 135 degree gradient from the name's hue (saturation .45, lightness .36 to hue+.14, lightness .16). A collapse button top left on a .45 black pad; a fade to .75 black at the bottom carrying the project name with a chevron (base, semibold, cut to one line), search, and new chat. Text on the banner is white in both modes. The top 34 px drags the window.
- Project menu: your folders (the current one ticked, " · working" on ones with a running chat), the shared projects you belong to, "Choose banner picture...", "Remove banner picture", "Explore projects". Choosing a folder shows its Home. A file that is not a picture is refused in a dialog.
- Sidebar pages, with icons: Inbox, Issues, Reviews, Changes, Pair. Home is reached by the search button; Git from a chat; shared projects from the project menu.
- Rows: at least 30 high, padding 8/4, gap 8, control radius, small text, muted; selected and hovered have surface 2 (selected is ink). Tab reaches rows, Up and Down move between them.
- "Threads" heading; open chats of this project (capped, then "N more"), with a spinner while working, else a close button seen on hover or when selected; then saved chats. Titles use the alternate typeface. Empty: "No threads in this project yet. Start one from Home."
- Foot: Settings, then Usage, as icons. Settings opens as a dialog over the window, not as a page.
- Above a chat's message box sits the dock (see ui-panels); it can ask to undo the last run.

### Old behaviour
- Starts on a new thread. Tasks cut off by the last close reopen with a resume message ready, not sent.
- Closing a thread goes to its neighbour; with none left, Home. Changing project from an empty thread drops it and starts one in the new project.
- Shortcuts act: toggle sidebar, toggle terminal, Settings, new chat, focus message (new chat if none), stop the agent, switch to project 1-9.
- Every 30 s due automations and scheduled tasks run, each in a background thread.
- Settings can ask to open a thread, send one a message, or start a chat with "Schedule a task: " typed.
- Reviews can ask the Git page to refresh, or to check out a pull request's branch (and shows Git). Git can hand the agent a job.
- Inbox is a centred "Nothing here yet" / "Chat with a shared project's members isn't built yet."

### Gaps in `app/`
- S1 No title strip: no page name, no dev server control `[host]`, no conversation menu (export `[host]`, trace), no way to hide the sidebar.
- S2 The terminal is a tab of a right side panel; the old one is a strip under the page with a toggle in the title strip.
- S3 The right side panel (files, terminal, activity, trace, run) is not where the old interface has these; see P1.
- S4 Banner: 84 high flat colour, name below it. No gradient, overlay controls, fade, search or square-pen icon; the menu lacks shared projects, banner picture choosing `[host]` and "Explore projects", and is an inline list, not a menu.
- S5 Sidebar lists Home, Git and Shared projects, which the old one does not.
- S6 Thread rows: a dot instead of a spinner; close always shown; no alternate typeface; no pressed state; no Up/Down movement; empty text is shorter.
- S7 Foot has an extra side panel button.
- S8 Settings is a page; the old one is a dialog.
- S9 Shortcuts are saved but nothing is bound. `[host]`
- S10 Starts on Home, not a new thread. Check that resume offers `[host]`, schedules `[host]`, Settings' requests and the Reviews-to-Git hand-over are wired.
- S11 Inbox words to compare.

## Shared base (`crates/ui-base`)

### Old
- Tokens: radii 6/8/12/16; message gap 16; side padding 32; reading column 720; type 12/13/15/17/28; code in Consolas (Menlo) 13.
- A section label is capitals, 11, semibold, subtle, in the alternate typeface.
- Appearance: column 600/720/920 times the text scale; compact density halves the message gap; "match system" follows the window and redraws.
- Dark code has its own syntax colours (mauve keywords, blue functions, yellow types, green strings, peach numbers, grey comments).
- Keyboard: a 2px accent line inside a focused row plus surface 2; Up/Down move along lists; a cut-off value shows whole in a tooltip.
- Less motion (the Windows animation setting): spinners become a still icon, nothing slides or fades.
- Brand tiles: a logo from `~/.viv/brands`, else the site icon fetched once into `~/.viv/icons`, else one of 16 bundled marks, else a first-letter tile (8 tones). Models show their maker's mark.
- Change counts are `+3` and `−1` in success and danger colours, or the person's diff pair. Diffs follow the saved choices: side by side, folded, whitespace hidden.
- Errors read "Error: ..." in danger.
- Pair page (on surface 1, 40 high header with a back arrow): unpaired shows a title, what pairing is, your code in code type with Copy, three boxes and "Pair and connect". Paired shows a status dot (green, amber, red, grey) with words and Connect or Disconnect, warning notes with Dismiss, two columns "Talk" and "What the agents did" (newest first, 40), the last sync and the partner's spend.

### Gaps in `app/`
- B1 No brand tiles or company logos anywhere. `[host]` for fetching; the marks must move into `app/`.
- B2 About 15 icons; the old interface uses about 90, with no text stand-ins.
- B3 Rows: no Up/Down movement; no tooltips on cut-off text.
- B4 No spinner or reduced-motion handling.
- B5 Diff and appearance choices: check each is applied (side by side, folded, whitespace, counts colours, column width, density, system theme).
- B6 Pair: one narrow column of sections instead of the setup and two-column layouts; no copy button (no clipboard in GPUIX: needs a native call), no status dot, no back arrow, activity not merged or labelled by side.

## Chat (`crates/ui-chat`)

### Old
- Empty thread: centred, "What are we working on?" (title size), "Ask about <project>, or have the agent change something in it.", the dock, the message box right under, and three starting points that fill the box ("Summarise this project", "Find and fix a bug", "Write tests for a module").
- Transcript: a column of the chosen width, 32 side padding, 16 between rows, following the newest. Below it: the dock, a working line (spinner; "Waiting for your approval", "The model didn't answer, trying again (n of m)", "Running <tool>", "Thinking", "Writing" or "Waiting for the model"; the time taken), the message box, and a figures line (agent plan limits left, the thread's usage right).
- Person's message: right, at most 78% wide, surface 2, radius 16; quoted replies inside with an accent edge. Under each message: Copy; on replies "Reply with this quoted"; on own messages "Go back to before this message" (asks first, then restores files, saves a copy, puts the message on the clipboard).
- A message holding a secret is masked, with "Show secret" / "Hide secret".
- A review from another model, and a bracketed app note, are framed with a coloured edge, icon and heading instead of a bubble.
- Reply: markdown at 15 with 1.65 leading, headings 1.45/1.25/1.1, code on recess (scrolls past 420), wide tables scroll, inline code as a chip. It can hold cards: passages used, a recommendation (confidence bars, Alternatives, Accept), and bar, line or pie charts with every value listed under.
- Plan waiting: framed in warning, "Plan, waiting for your approval", "Approve and carry it out", "Keep planning", "Nothing has been changed yet."
- Reasoning: a "Thinking" / "Reasoning" fold; the last four lines while live.
- Tool call: a card with an icon per kind (spinner while running), muted verb, target in code type, a pill (Running..., good or bad), a chevron. A failure starts open. Bodies of at most 260 that scroll, shaped per tool: read (numbers), ls (tree), grep (by file), glob, code search, repo clone and overview, diagnostics, edit (removed and added lines). Opening and closing take 220 ms.
- Approval: warning border, "Needs your approval", the command in code type, Allow and Deny, then "Allowed." / "Denied."
- Notices: a short one is centred between hairlines; longer ones and problems are boxed with an icon and "Error: " / "Warning: ".
- Message box: radius 16 on surface 1, a 2px border that turns accent on focus; files can be dropped on it; quotes and attachment chips (name, size) above the text; 1 to 8 rows; placeholder "Message Vivianne..." or what is wrong with the setup.
  - Left: "+" attach; one access menu (modes with hints, file access); a plan chip; the project menu (projects, "Add a folder..."); the branch (opens Git).
  - Right: thinking menu (with "Enable agent teamwork"); searchable model menu with "Manage models in Settings"; a coding agent's own model menu; a disabled microphone; a square send button that becomes stop.
- Sending while it works steers the run. `@` and `/` complete at the cursor, under headings; Up, Down, Enter, Tab, Escape.
- Desktop notifications when the window is not in front: an approval (Approve, Reject) and, if enabled, a finished reply (reply from it).
- A coding agent that needs signing in gets a terminal window or the browser, with notices.

### Gaps in `app/`
- C1 No empty state or starting points.
- C2 No working line.
- C3 No message actions: copy (needs a native clipboard call), quote and quote cards, rewind `[host]`.
- C4 No secret masking, and no review or app-note frames.
- C5 No cards: passages, recommendation, charts `[host]` parser.
- C6 No plan approval frame `[host]`.
- C7 Reasoning is plain text with no fold or live tail.
- C8 Tool card: no icons, pill, per-tool bodies; failures do not start open.
- C9 Approval and notice looks differ.
- C10 Composer: done, measured against the old app. Left as differences: the setup problem is not shown in the box (a thread whose setup fails does not open here, which needs a `[host]` change); the placeholder's grey is the library's, a little dimmer.
- C11 Steering while running: done. Enter says the words to the run; files and quotes wait for the next message; words a coding agent cannot take stay in the box.
- C12 `@` and `/` only complete at the end of the text (GPUIX gives no caret position: needs a native or GPUIX change).
- C13 Desktop notifications: done on Windows, as before. The app looks which window is in front when it would notify, and a clicked notification brings its thread forward. Not yet seen live.
- C14 Done: the figures line, and `vivianne-host` already wakes an idle thread when a background job ends.

## Home (`crates/ui-home`)

### Old
- A column up to 1040, centred, with a segmented control: Projects, 24/7 agents, Machines.
- Projects: a 240 list on the left ("Projects" with a disabled "+": "Creating a project from here is not available yet"; "General" first, then each project) and the picked one on the right: name large (title minus 2), path small under it (General: "Questions not tied to a project"), a primary "New thread", "Search threads", and 40 high rows with "Saved", "Working" or "Idle" (100, then "N more"). Choosing a project shows its threads without starting one. Empty: "No threads yet. New thread starts one." / "No thread matches that search."
- 24/7 agents: "Agents that keep working on a goal while you are away.", a disabled "New agent", and a bordered "No 24/7 agents yet" with a bot icon.
- Machines: "Other computers you reach over SSH. Add one in Settings, Machines.", "This computer" with its open thread count, then each machine folding open and shut, dimmed when cached, with its status; when online: a folder box, a prompt box with Run, a program box with "New terminal"; threads as "machine · state"; runs in code type with Allow and Deny; terminal panes ("Terminal <id> <agent> <state>", screen, a line with Send, Close). "No other machines saved."

### Gaps in `app/`
- H1 No two-column Projects layout, General entry, heading and path, "+"; projects are rows above the threads.
- H2 No 24/7 agents tab.
- H3 Machines: no intro line or "This computer", no folding; folder and prompt share one box with "::"; no program box.
- H4 Statuses and empty texts differ.

## What the side panel became (`crates/ui-panels`)

The old interface has no side panel. Its parts are: the dock above the message box, the Changes page (Timeline and Files), the terminal under the page, the Trace page, and Performance inside Settings, Diagnostics.

### Old: the dock
- Nothing while there is nothing. Otherwise a bordered card the width of the reading column with one line to open it (what is running and how many files changed), then at most 260 of: Background jobs (Output / Hide, Stop then "Confirm stop"), Subagents (Stop while running), Task board, and the newest run's files (12, "and N more") with Undo and its tooltip. Read every second.

### Old: Changes
- A switch "Timeline" / "Files" above the page.
- Timeline list 340 wide: working tree, then moments and commits by time. Row actions appear on hover or keyboard focus. Working tree head: files and counts; Stage all, Unstage all, Discard all (all shown, disabled with a tooltip saying why), "Commit staged (N)" / "Commit all (N)". A file row: Stage or "Mark resolved", Unstage, Discard.
- A commit row: short hash, subject, "Merge" and "PR #n" badges, author and when, files, counts; actions Copy hash, open the pull request, Open on GitHub. Opened: its files with counts, "Reading...", "No file changes.". A pull request merge is one group.
- Detail: a head with the file's path and "Open chat" for a moment that came from a thread; the diff without its own head, wrapped.
- Commit dialog: heading by what is staged, what will be committed, summary (warns past 72), details, "Write it from the changes", Cancel and Commit (disabled with no summary), "Committing...".
- Files: an Explorer tree 272 wide ("Close every folder", "Read the folder and git again"), 26 high rows with indent guides, folder icons, language marks and git letters. Preview: "Pick a file to read it here."; a 36 high head with mark, breadcrumb, standing chip, "File" / "Changes +N -N" / "Branch +N -N", language, lines and size, "Open in", Copy path; a highlighted read-only editor with line numbers, or markdown, a picture, why it is unavailable, or the diff. A file with uncommitted changes opens on Changes.

### Old: terminal, trace, performance
- Terminal: a 260 high strip under the page, as wide as the window allows (columns follow the width), recess ground, wheel scrolls, "The shell has ended. Hide and show the terminal to start another."
- Trace (a page): Fold turns / Open turns, Hide calls / Show calls, "Follow newest" once scrolled up, "Search the trace", "Timing of turn N" with a strip of spans (click picks, tooltip with name and time), 24 high rows (name tinted by kind, summary, outcome), a 240 high inspector under the list (facts, Input and Output with Copy, Close). Read every second. "Nothing to trace yet. Send a message and it appears here." / "Nothing matches."
- Performance: frames per second large, average, 99% and worst, share on time for 60/120/144 Hz, a bar graph with the 8.3 ms line, "Redraw continuously", Reset, Log with Clear.
- A debugger view exists in the source and is marked "Not shown anywhere". It is not part of parity.

### Gaps in `app/`
- P1 The side panel must go: files to Changes, activity to a dock, terminal to a strip, trace to a page, dev server to the title strip, performance to Settings.
- P2 Dock: not above the message box; no one-line summary; no "Confirm stop"; no Output/Hide toggle; no Undo for the newest run `[host]`.
- P3 Changes: no Files switch; list is 420; actions always shown; buttons hidden rather than disabled with a reason; no "Mark resolved"; no Unstage on a part-staged file; no commit row actions (copy, GitHub); no "Reading..."/"No file changes."; detail has no head or "Open chat"; commit box lacks the explanation, the length warning and a disabled Commit.
- P4 Files: no head buttons, guides, folder icons or language marks; preview replaces the tree instead of sitting beside it; no breadcrumb, chip, branch view, line numbers, highlighting, Copy path or "Open in" menu.
- P5 Terminal: 60 x 32 fixed; must follow the width; words differ.
- P6 Trace: no timing strip, fold-all, follow newest, tinting or inspector under the list; "Tool calls only" differs from "Hide calls".
- P7 Performance view: no frame numbers or graph (check what GPUIX can measure).

## Git, Reviews and Issues (`crates/ui-git`)

### Old: the Git page
- A 40 high header: back to chat, folder, branch (or "detached"), branch count, a chip for the branch's pull request (state dot, number, checks mark), what the last move said (3 lines, all of it in a tooltip), "Sync" / "Pull" / "Push" with arrows and a tooltip, "Create PR", "Fix checks with the agent" (hands the agent a written job), the repository's name (opens GitHub) or the remote, Refresh with a spinner.
- Tabs: Pull requests, Actions, Issues, Releases; counts, a red "N failing" on Actions; Left and Right move between them. Local state is read every 5 s, GitHub every ninth time. "Reading the repository...", "This folder isn't a git repository."
- Pull request box: "branch into [base]", title, a template placeholder, "Write it from the commits", a Draft tick, "Push and open" or "Open pull request", Cancel.
- Releases: name, tag chip, "Pre-release" / "Draft", when, "Open", notes as markdown, asset links with size and downloads.
- Actions: pills for this repository and watched ones (each with a remove cross, "+ owner/repo" box), pills per workflow; a split with the run list (status mark) and the picked run: title, facts, Cancel (asks twice) / "Re-run failed jobs" / "Re-run all", "Open on GitHub"; jobs as bordered folds with steps and the log tail ("Last N of M lines. The whole log is on GitHub."); a failed job starts open; running ones are read again every 5 s.

### Old: Reviews and Issues
- A 340 list beside a reading column up to 880. List head: label, repository (or the error), refresh icon, Open / Closed. Rows: state icon in its colour, title, number, person and age, branch in code type (issues: comment count and three coloured labels). A note when the list is cut.
- A pull request: title and number with an open-on-GitHub icon; a state pill, "who wants to merge N commits", branch chips, counts; "Check out", "Squash and merge...", "Auto-merge...", Close (asks twice) or Reopen; the merge panel in the page; "Explain this change"; the second model's review above the tabs (button, spinner and "Stop the review", findings with [x], "Send N to the thread", "Select all"); tabs Conversation, "Files changed N", "Checks N". Comments are cards with an initial avatar and markdown. Files are folding cards with a diff up to 440. Checks are cards with a mark, time and "Details". Asked-for numbers look in the other tab, else "Pull request #N is not in this list."
- An issue: state pill, "who opened this", labels, Close / Reopen, comments, a reply box. The list has "New issue title" and Create. With a Linear key: a GitHub / Linear choice at the top; Linear rows open in Linear.
- Empty sides: an inbox picture and a line.

### Gaps in `app/`
- G1 Git page: no header bar, back button, PR chip, "Create PR", "Fix checks with the agent", repository link; tabs are Overview/Actions/Releases, with no Pull requests or Issues tab and no counts.
- G2 Pull request form sits in the page; old is a box with a base field, template and Draft tick.
- G3 Actions: no split, workflow pills, status marks, cross on watched pills, "Open on GitHub", job folds, failed job opening by itself, repeat reads, second click to cancel.
- G4 Releases: no chips, markdown, links.
- G5 Reviews: no head with repository name, state icons, avatars, markdown (new shows plain text on purpose: old renders GitHub markdown), state pill and branch chips, open-on-GitHub, check "Details", "Select all", missing-number line, second click to close; review is a fourth tab instead of above the tabs; merge is a dialog instead of a panel.
- G6 Issues: no repository head, icons, label colours, state pill; Linear is a section under the list instead of a source choice, and its rows do not open.
- G7 Opening links needs `openAddress` wherever the old page used one.

## Settings (`crates/ui-settings`)

### Old: the dialog
- A modal over the window with no title bar: width is the window less 96, kept to 980..1400; height less 96, kept to 560..960. Sidebar 220 on surface 1, groups outlined. Opens on Account. The Memory page is the open project's.
- Sidebar: Account, Appearance, Characters, Layout & shortcuts; "Agents": Providers, Local models, Reliability, Memory, Skills, Automations; "Tools": Computer use, Web & browser, Connections, Source control, Mods & tools, Vault, Machines; "App": Diagnostics, Components, Updates. Each page has an icon, a title and one line under it.
- Defaults: robot size 1.0 moving "busy", search "auto", remember / tidy / extract / refuse secrets on, cloud preference "local", retry on. The only built-in list is Components: "Browser engine (Camoufox)" about 300 MB, "Docker Desktop" about 500 MB, "Parakeet TDT 0.6B" about 628 MB.

### Old: pages
- Account: "You. Usage, plans and spend are on the Usage page, beside Settings in the sidebar." A banner 136 high with a round 92 photo over its left edge (initials on accent without one); hover shows a pencil, a click picks a file and crops it. The name, large, with "Edit name" (box "Your name", Save, Cancel) and "Remove pictures" (asks "Remove your pictures?"). The crop box: "Crop your photo" / "Crop your banner", 560 x 340, circle or strip frame with the outside dimmed, drag, wheel and -/+ (x1.2), the zoom, "Drag the frame, scroll to zoom", Cancel, "Use this" / "Saving...".
- Appearance: Theme: Mode (Dark, Light, Match the system), "Interface size" 0.8-1.4 step .05. Chat: Density, Width (Narrow/Normal/Wide), "Visual replies" (When it helps/Always/Never), "Read replies aloud". Companion: Size 0.5-2.0 step .1, Moves (While the agent works/Always/Never), Face (Round/Square/Sleepy/Spark).
- Characters: animation chips (idle first) and "Cast": 120 cards of 3D characters; "Characters by Kenney (kenney.nl), public domain (CC0)."
- Layout & shortcuts: "Sidebar" Left/Right, then one group per kind of shortcut; the Chat group explains "Mod+Shift+N". A row is name (200), box (200), Set, Reset; a refused key keeps the old one with the reason under it. Keys are bound at once.
- Providers: a status line ("Reading your keys and settings...", the error, or that keys are in the OS keychain). "API keys": every cloud provider with its brand tile, a dot and source word, "Add key" / "Edit key" / "Close"; the editor opens right under the row (saved key behind dots with a show toggle, Save, Remove) with "Extra keys": rows with a state pill and Remove, "Order" buttons, label and key boxes, "Add key", "Clear cooldowns" when one is resting. "Add a custom provider": rows (dot, name, format, Edit), "Add provider"; the form has name, base URL, key, four format buttons (fixed once made), Models (id, "NK context", Remove), model id and context boxes, "Add model", Save/Add, Remove. "Cost-aware routing (beta)": switch, "Quick model" dropdown, "Match the model to the task", and when on the Easy / Medium / Hard dropdowns. "Coding agents": cards (brand tile, name, 2-line description, status pill, "Set up" / "Setting up...", "Check sign-in", "Test"), install progress with MB, sign-in methods ("Sign in here" opens a terminal window, "Copy", "Check again"), test steps with ticks, "It said: ...", "Show log" (box 220 high), "Stop running agents"; a red note when Node or uv is missing.
- Local models: "This computer", "Servers" (name, state pill, "file - port - context", Start/Stop, Remove), "Get models" search, "Ollama" (Use / Stop using), "Image models". Nothing fills these lists and nothing is saved: the app shows only the empty states.
- Reliability: "Retry temporary failures" switch; "Fallback models" numbered with Remove, a "provider/model" box and Add (refusal under it); "Limits" as number fields with "In unit. Default N."; "File access" as three buttons side by side with the hint under them, a line when VIV_SANDBOX is set, and a warning before Full access ("Make Full access the default?").
- Memory: four switches with descriptions; three figures (Entries, Tokens, Text size); "Memory pages" as editable name and question boxes with a remove cross, "Add a page" (up to 12), "Save pages" only when changed; "Search memory" (hits with dates, "No matches"); "Search engine" (Prefer dropdown, Cloud provider, Cloud model, "Save engine", "Test it"); "Hindsight" (Use, Address, Bank, key box with "A key is saved", "Send new memories", "Save connection", "Test it"); "Upkeep" (note, "Tidy up now", "Erase memory" asks first). No project: one line asking to open one.
- Skills: "Installed" with a filter, "Find more" with a search. Nothing fills them.
- Automations: "Scheduled" (name, "cron X - next ..." or "when a file is new in F (glob)", prompt, last run; Turn on/off; Delete asks) and "Tasks": filter buttons (Enabled first, then others and All), "Clear ended...", "Create in a conversation", "New task", search; rows (title, prompt, next run); the form opens under the list with Rules and Records tabs, repeat buttons, weekday buttons, destination buttons (current conversation only when linked), Save disabled until valid, "Review with my edits" after a conflict, Pause/Resume, "Run now" / "Queued", "Delete..." asks, a note saying why not. Records list deliveries with "Open conversation" / "Conversation gone".
- Computer use and Web & browser: status lines, buttons for on/off, "Auto mode" / "Ask before acting", "Show/Hide the window", "Find latest release" (size and SHA-256 prefix), "Install v", "Check"; "Allowed sites"; "What it can do". Web adds "Search" (provider dropdown, "Searching with X.", "Test search" which answers not available), "Keys" for Tavily, Brave, Exa, and "Your browsers" (empty). Search keys and the test are not saved or run.
- Connections: "Apps" with a search, category headings and a 3-column card grid (brand tile, name, how it signs in, 3-line description, error, "Connected as X", Connect/Disconnect/"Connecting..."); token apps open secret boxes with help. "MCP servers" (address or program box, Add, "N tools" pill, kind and detail, Remove).
- Source control: "Applies to" (project dropdown, what it inherits, "Make it the same as all projects"); "Version control" and "Source control providers" as cards (version, standing, GitHub switch, "How to set it up", Install which shows the command and asks "Run this command"; "Refresh"; Bitbucket "Not supported yet."); "Issue trackers" (Linear key with a show toggle, Connect, Disconnect); "Commits and pull requests" (writing, templates, writer model dropdown, review guides, remove agent credits); "Pull request review" (reviewer dropdown of tool-calling models, when, thread); "Diffs" (layout, hide whitespace, folded, colours).
- Mods & tools, Vault: switches and lists nothing fills; Vault says "Nothing saved yet."
- Machines: "Add a machine" (address box that scolds on leaving, label, Add) above "Saved machines" (label, badge, target and session, status, Reconnect, Turn off/on, Remove at once).
- Diagnostics: the performance view (420 high), "Share bug reports" and "Send to", "Recorded here" (counts, "Clear recorded data" asks), "Crashes" with Show/Hide trace, "Report a problem".
- Components: rows with size and "Installed"; Install and Remove answer that it is not available yet.
- Updates: "Vivianne <version>", "Check for updates" which answers "Checking for updates is not available yet."; "What's new" is empty.

### Gaps in `app/settings`
- T1 Not a dialog; sidebar 200 with 13 pages in another order, no section labels, icons or descriptions; "Profile" and "Web & computer" should be "Account", "Computer use" and "Web & browser".
- T2 Missing pages: Local models, Skills, Mods & tools, Vault, Components, Updates. In the old app these save nothing (see above).
- T3 Account: no banner, overlay photo, pencil, or crop box (new keeps the middle of the picture) `[host]`.
- T4 Appearance: choices as chips with other words; scale has five steps; no "Read replies aloud" or Companion group.
- T5 Characters: one character shown at a time instead of the cast grid; no credit line.
- T6 Layout: no groups or Mod+Shift+N note; refusals show for the page, not the row.
- T7 Providers: no brand tiles, dots, or editor under the row; "More keys" is a dialog; routing uses a picker box and always shows tiers; custom form lacks key and model boxes, edit, and format-fixed note; agents lack cards, pills, "Copy".
- T8 Reliability: no descriptions in the old words; limits need Save; file access is a list instead of three buttons.
- T9 Memory: no stat figures; pages are not editable boxes (new uses "Name :: question"); search engine and Hindsight use other words; no "open a project" state.
- T10 Automations: tasks come first, in a box; no Records tab, "Create in a conversation" or notes on why a button is off; starts on All.
- T11 Computer use and Web: switches instead of buttons; no "What it can do", search provider, keys or "Your browsers".
- T12 Connections: a list capped at 40 instead of a grouped card grid; MCP above apps.
- T13 Source control: chips instead of dropdowns and cards; no inheritance line, setup text, Refresh, Bitbucket or Diffs group.
- T14 Machines: order differs; Remove asks first (old does not).
- T15 Diagnostics: no performance view, crash fold or old words.

## Sign-in window (`crates/ui-signin`)

### Old
- A window of its own, 780 x 520, with a terminal of 104 x 26: "Sign in to X. Follow what it asks in the terminal below.", a status line ("Waiting for you to sign in. This window checks by itself.", "Checking whether it is signed in...", "X is signed in. Closing..." in green, or the problem in red), "Check now" and "Close". It checks after 6 s and every 6 s, and closes 1.4 s after signing in.

### Gaps
- Q1 A box with a "I have signed in" button: it does not check by itself, say its status or close on success. A second window is only worth it if GPUIX can open one; a box is otherwise close enough.

## Usage (`crates/ui-usage`)

### Old
- A column up to 1040, padding 24, gap 20, cards on surface 1 (padding 18, surface radius). "Usage" with "7 days" / "30 days" / "All time" at its right. "Reading your usage..."; it reads again within 2 s of something new.
- Totals card with a note. "Coding agents": cards at least 340 wide with a brand tile, "Signed in as", "Plan", "Organization", "Reported", "In this range", a bar per limit with its state, "Session limits: none reported by this agent.", "Limit resets left: this agent does not report them to Vivianne."
- Nothing in range: "Nothing recorded in this range. Graphs and tables fill in as you chat." Otherwise three 180 high graphs with value axes and tooltips: "Tokens by day" (bars), "Cached against processed" (two areas with a key), "Cost by day" (bars); then "By model" and "By day" tables.
- "Activity over a year": Daily / Weekly / Cumulative in the card's head, the streak figures, a heatmap (11 px cells, 3 apart, a tooltip per day) with month names.

### Gaps
- U1 900 wide; both rows of choices at the top; sections instead of cards.
- U2 Agents: no tiles or limit bars, and no account, plan or organization. The host plan keeps those from the interface on purpose, which a 1:1 copy would have to lift.
- U3 One stacked graph instead of three; no cost graph, axes or tooltips.
- U4 Heatmap has no month names or tooltips.

## Explore (`crates/ui-explore`)

### Old
- A centred column. "Shared projects", then "New project" (signed in only), "Refresh", a gear "Which service"; "Using <address>". Signed in: an avatar row, "Signed in as X", "Copy my member id", "Sign out". Signed out: a card saying which host opens, "Sign in", "Open the page again", "Cancel". Problems and successes are alerts.
- The gear shows "Where shared projects live": what is used now, address and token boxes, "Connect", "Use the default service".
- "Discover" / "Yours (N)". Discover: a search box with its button, one sideways row of categories starting "all", "Looking..." with a spinner, "No projects here yet", cards with title, one line of summary and chips, "Show more". Yours: rows with "not published", the role or "invited as", "Accept"; requests "waiting for approval" with "Withdraw"; "Nothing yet".
- A project: "All projects" with an arrow, title, chips (state in warning, public or private, category, tags), tabs only when there is more than one. Overview: publish and ownership cards, membership card (note box with "Join" / "Ask to join"), repository, "Summary", "About", "How to contribute". People: avatar rows with chips and a "Manage" menu (roles, Suspend / Reinstate, Remove, Remove and block, Hand over ownership), "N more", an invite card. Requests: cards with "Approve as contributor" / "Decline", "Nobody is waiting". Activity: time, action, who. Settings: a card per thing with its button.
- The form: Name, Summary, About, How to contribute, Category buttons, Tags, "Who can join" (only when making), "Create" or "Save", "Cancel".

### Gaps
- E1 Header: no gear, address line, avatar, "Copy my member id" (needs a clipboard call in the add-on) or "Open the page again"; "New project" sits by the tabs and shows signed out.
- E2 Directory: categories wrap, chips are joined text, no count on "Yours", other empty words, no spinner.
- E3 Project: tabs always shown; member actions are loose buttons instead of a menu; no avatars; other labels.
- E4 Form: "Who can join" shows when editing, where nothing can change it; the button always says "Save".

## Characters (`crates/ui-characters`)

### Old
- A character plays its loop once and rests on the first picture, stops when nobody draws it, and holds still with reduced motion. Failure is small red text in its place.

### Gaps
- K1 The new one loops for ever and ignores reduced motion.
