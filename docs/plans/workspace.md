# Workspaces (design, written 2026-11-30)

Status: **approved by the owner on 2026-11-30.** Stage 1 is built. The layout (no header bar, the full-height
sidebar with Inbox as a placeholder, Issues and Reviews from the folder's own repository) and stage 3 (the right
panel is gone) were built the same day at the owner's asking. Differences from section 3: the last run is on the
card above the message box rather than in the conversation, and the debug session view is not shown anywhere.
The rest of stage 2 and stages 4 and 5 are not built.

## Why

The app becomes a place to work on a shared project, not only a folder of chats: a left sidebar for one workspace at a
time, with that project's inbox, issues, pull requests and agent threads, all tied to the project's GitHub repository.
The shape follows Linear's layout (a workspace switcher over a short list), not its branding.

## What the owner decided

- A left sidebar per workspace: Inbox, Issues, Reviews and pull requests, then the open threads.
- For a shared project, the Inbox fills the right side with a chat.
- It is all connected to the shared project's GitHub repository.
- The thread list shows your own threads, plus any a teammate chooses to share.
- A joined project works before you have cloned it (the project is the workspace).

## Stages

The order is the writer's call. Each stage gets its own plan; this document designs 1 to 3 and only outlines 4 and 5.

1. A shared project can name its repository.
2. The workspace sidebar, with Issues and Reviews.
3. The right panel goes.
4. Team chat (the Inbox).
5. Shared threads.

Inbox does not appear in the sidebar until stage 4: an entry that does nothing is worse than none.

## Approaches

- **A. The project is the workspace (chosen).** A joined project is usable at once; Issues and Reviews are read from
  GitHub by name; a clone is needed only to run threads on the code. Costs changing the GitHub screens to work without
  a folder.
- **B. The folder is the workspace.** Less work, but a joined project shows nothing until cloned.
- **C. The service reads GitHub for members through a GitHub App.** Members would need no GitHub access of their own.
  It needs an app registered and deployed (`projects.md`, P9) and widens what the service can see. Not now.

## What a workspace is

One of:

- **A shared project** you are an *active* member of. It may have a repository, and may have folders on this computer.
- **A folder** on this computer that belongs to no shared project of yours.

A folder belongs to a project when its `origin` names the project's repository (compared without case). Nothing new
is saved for this: it is worked out from `runtime::projects::list()` and `git remote get-url origin`, off the UI
thread (R2.1). Several folders (worktrees, a second clone) may match; their threads are listed together and a new chat
starts in the one last used in this run of the app, else the first. If two of your projects name the same
repository, its folders are listed under both.

The app opens on the workspace of the folder it was started in, with a new chat, as now. The app reads each
project's record to learn its repository; until that arrives a matching folder is listed on its own. Signed out, or with the service unreachable, only
folder workspaces are listed and nothing else changes.

## 1. The project's repository

- `projects::model::Project` gains `repository: Option<String>`, as `owner/name`. `FORMAT` becomes 3.
- The value is checked by `projects`, on the way in **and again by the app before it is used**: owner is 1 to 39 of
  `A-Z a-z 0-9 -`; name is 1 to 100 of `A-Z a-z 0-9 . _ -` and is not `.` or `..`. It goes into a GitHub API path that
  is called with the member's token, so anything else is refused. A URL pasted by the owner is reduced to `owner/name`
  and any credentials in it are dropped.
- Only the owner may set or clear it (`Permission::ConnectRepository`, which exists). It follows `revision` like a
  listing edit and is audited as `project.repository`.
- `PUT /v1/projects/{id}/repository` with `revision` and `repository` (string or null). Add it to `docs/cli-shape.md`
  (R5.1).
- It is on the record, which only members get, **not on the public listing**: visibility says nothing about the
  repository (`model.rs`).
- Storage: the record is JSON, so neither SQLite nor Postgres needs a schema change. The rules in `projects` refuse
  to rewrite a record whose `format` is above their own (R3.5; the gap `projects.md` section 7 names), which covers both
  stores. A `viv-hub` built before this check would drop the field on a rewrite; none is deployed.
- `repository` also stays out of `about::searchable`, so a directory search cannot reveal it.
- Stages 1 and 2 are tried against a local `viv-hub`. Reaching the hosted service means moving the `vivianne-hub`
  revision the website pins and pushing it, which needs the owner's go-ahead.
- Deploy the service before an app that expects the route.
- In the app: the project's Settings section gets a repository field.

## 2. Sidebar, Issues and Reviews

```
┌ Atlas ⌄    ⌕ ✎ ┐
│ Issues         │
│ Reviews        │
│ Project        │
│ Pair           │
│                │
│ THREADS        │
│  Fix login     │
│  Add export    │
│                │
│ Settings       │
└────────────────┘
```

| Part | What it does | Shown when |
|---|---|---|
| Name with a menu | Switch workspace: your projects, then your folders; Explore projects; Add folder | always |
| ⌕ | The Home page for this workspace (thread search) | there is a folder |
| ✎ | New chat | there is a folder |
| Issues | The repository's issues | the workspace has a repository |
| Reviews | Pull requests, with their checks, files and reviews | the workspace has a repository |
| Project | The project's page: overview, requests, people, settings, activity | shared project |
| Pair | The Pair page | there is a folder |
| Threads | This workspace's chats: open ones, then saved | there is a folder |
| Settings | Settings | always |

This **replaces** the combined list of every project's chats with their project names. Other chats are reached by
switching workspace. The switcher marks each workspace that has a chat running, so work elsewhere is not hidden.

- Switching to a workspace shows Issues if it has a repository, otherwise Home.
- Issues and Reviews reuse `git::hub`'s `Issues` and `Prs`. Today they take a folder and let the GitHub call fill
  `{repo}` from its `origin`. They take instead a source, either a folder or an `owner/name`; for a name the app fills
  `{repo}` itself, so `tools` does not change. Check out needs a folder, and says so.
- The repository's name heads both pages, so it is plain which one a button acts on.
- No clone: Threads is replaced by "Clone the repository to work on it", with **Clone** (the person picks the parent
  folder; `https://github.com/owner/name`, run off the UI thread) and **Use a folder I have**, which accepts only a
  folder whose `origin` matches.
- No repository linked: Issues and Reviews are absent; the owner sees "Link a repository" on the Project page.
- No GitHub token, or no access to the repository: the page shows GitHub's refusal and where to sign in. Joining a
  project grants no GitHub access.
- The rest of the Git page (Changes, Actions, Releases, History) opens from a title bar button when there is a folder.

## 3. The right panel goes

**These placements are the writer's proposal; approving this document approves them.**

| In the right panel today | New home |
|---|---|
| Background jobs, subagents, task board | A chip above the message box while something runs, opening the list with stop buttons |
| Last run, Undo | A card in the conversation under that run |
| Branch, last commit, changed files | The branch under the message box opens the Git page |
| Dev server | A title bar button, showing the address once running |
| Pair | The sidebar |
| Terminal | A bottom panel, shown and hidden from the title bar or Ctrl+J (Cmd+J, in `key_bindings()` so its test covers it); hiding it keeps the session |
| Files, Preview | A Files page: tree left, file right, opened from the title bar or by clicking a changed file |
| Trace | A full page, opened from the conversation's title bar next to Export |
| Debug (frame times, log) | Settings, Diagnostics |

The cost: a file can no longer be read beside the conversation.

Today switching to another folder drops its panel, and the terminal with it. From this stage each folder keeps its
own terminal until the app closes.

## 4. Team chat (outline)

The writer's reading of Inbox, to be confirmed: it is a chat between people. Messages between a project's active
members, stored by the service and fetched by polling (the service runs on Vercel,
so no held connections). Plain text, written by strangers, never put in front of a model (R4.4). Needs its own design:
limits, retention, removal of a member, unread counts. Teammates cannot be reached until the service is deployed.

## 5. Shared threads (outline)

A person chooses to share one thread; teammates read a copy. Threads stay private by default. `projects.md` places this
at P11, after the sandbox work. Needs its own design: what is copied (tool results may hold secrets), size, and
withdrawing a share.

## Goals

- A new member can read a project's issues and pull requests without cloning it.
- Everything a person does in the right panel today can still be done.

## Not goals

Linear's issue tracking (issues stay GitHub's); creating or managing GitHub collaborators; webhooks or live updates;
`viv` command-line equivalents.

## Anti-goals

- A repository name, project name or message from a stranger reaching a model, a shell or an unchecked URL.
- A button acting on a repository whose name is not on screen.
- The UI waiting on GitHub, git or the service (R2.1).
- Losing a running terminal or a thread by switching workspace or hiding the bottom panel.

## Constraints

- R1.1: `projects` depends only on `core`; the shell does the folder matching.
- R1.7: a README in each new folder, files at most 600 lines. `git/hub.rs` (about 1900 lines) is split by tab before
  it is changed; `rail/mod.rs` is split as its parts move; `app/mod.rs` (about 540) gains a `workspace.rs` instead of
  growing.
- R0.2: existing tests are kept; sidebar tests change only where the combined list is replaced, and this document is
  the reason.

## Tests

- `projects`: name checking (including traversal, query strings, credentials in a URL), owner only, revision
  conflict, the audit event, a format 2 record still reads, a newer record is not rewritten; the store scenarios.
- `hub`: the route.
- Shell, as pure functions: which folders match a project; which sidebar entries each kind of workspace shows; filling
  `{repo}`; only active memberships become workspaces (`ExploreView::memberships` returns every entry today).
- By a person, in the app: the sidebar, switching, cloning, and each moved panel. None of this can be called done on
  tests alone.

## Left to the builder

Row spacing and icons within `DESIGN.md`; module names; how GitHub answers are kept between visits.
