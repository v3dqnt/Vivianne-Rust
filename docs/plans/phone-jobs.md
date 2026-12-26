# Jobs from the phone

Status: being built. Written 2026-12-24, reviewed the same day.

The person writes to the superbot on the phone, picks a model, attaches files. A computer of theirs does the work in a
folder made for that job and sends the finished files back. With no computer on, a cloud machine does it.

```
phone ──signed job, files──► service ◄──claims, asks, answers, files── worker (this PC, or a cloud machine)
```

The worker calls out; nothing listens on the PC.

## Pieces

- **Worker:** `host::work`, a loop the desktop app runs while somebody is signed in, unless they turned it off (`viv work off`). `viv work` is the same
  loop with no window, for the cloud. A lock file keeps two from running on one computer.
- **Seen:** every 15 seconds while idle, 3 while it works. The list of models (names only) goes when it changed.
- **Job:** `uploading → queued → running → done | failed | cancelled`. The phone chooses the id and submits once every
  file part is there. The worker marks it done once every finished file is there.
- **Events:** each job has a numbered list (said, step, question, answered). The phone reads what is after the last one it has.
- **Files:** parts of at most 1 MiB. 10 files and 20 MiB each way per job, 60 MiB per person. What was sent is deleted
  when the job ends; everything goes after 7 days.
- The service runs nothing in the background, so a lost worker and old jobs are dealt with when somebody next calls.

## Choosing where, what and how hard

An order may also say `project`, `thinking`, `title`, `place` and `switch_model` (`crates/projects/src/jobs.rs`). All
are left out unless the person, or their Superbot for them, chose.

- `project`: the opaque id of a project of the computer named by `worker`, from the list that computer sends (ids and
  names, never paths). The job is a conversation of that project. A computer that no longer has it fails the job; it is
  never done in another folder. The cloud has none of them, so a cloud job that names one is refused.
- `thinking`: `off`, `low`, `medium` or `high`, used where the model lists it (`Model.thinking`).
- `place`: `cloud` is done by the cloud although a computer that is on could; `pc` never by the cloud. Without it, as
  before. A cloud job runs only Sarvam's models and goes on with no conversation of a computer's. When no cloud machine
  can be made, `POST /v1/cloud/wake` says why.
- `switch_model`: the person chose `seat` and `model` for `thread`. Without it a conversation keeps its own.
- `title`: what to call it. A worker may ignore it.

**Old and new together.** An older worker or service ignores a part it does not know, which would put the work in the
wrong folder or place. So a service says what it passes on (`takes`, on `GET /v1/workers` and every `next` reply), and a
worker says what it knows (`supports`). The phone sends `place` only to a service that takes it, and `project`,
`thinking` and `switch_model` only for a computer that supports them; otherwise it says to update Vivianne there. The
service refuses an order naming a computer that does not, and gives such a job to no worker that does not. An older
service refuses a `next` with a field it does not know, so a worker sends `supports` and `projects` only after a reply
carried `takes`, and drops them again when a call that has them is refused.

## Trust

Being signed in to the same account pairs a phone with a computer; there is no code. Each phone makes an Ed25519 key of its
own, keeps the secret half in its secure store and puts the public half in the account (`PUT /v1/devices/{id}`). The
service gives a worker those public halves (`devices`) with each job and with each answer.

- A job is sent as the exact text of the order plus `mac`: `<device id>.<signature of "viv-job\n" + order>`. The order
  names the job, the words, the model, and each file's size and SHA-256. The worker acts on the order alone, does each id
  once, and refuses one more than 7 days old. An order that names a `worker` is done by that one only, and the worker
  checks that itself. (Each computer remembers what it did itself, so within that week the service could give any other
  order to a second one.)
- An answer is signed too, together with what the person was shown:
  `"viv-answer\n<job>\n<question>\n<allow|always|refuse>\n<title>\n<detail>\n<always>"`. So the service cannot show one
  question and get a yes to another.
- A device id keeps its first key, and a removed one never comes back. `viv work status` lists the phones and
  `viv work forget <id>` removes one; a phone's first job is written to the log.
- **What this does not stop:** the service says which phones are the person's. So whoever runs it, or gets into the
  account, can add a phone and give the person's computers work. Until 2026-12-25 a code typed by hand prevented that; it
  was given up so that signing in is all there is to do. What remains is Ask mode and its questions (which the added phone
  would also answer), the folder the commands are held to, and `viv work off`.
- `project`, `thinking`, `title`, `place` and `switch_model` are inside the signed order, so the service cannot change
  them. What a worker supports and which projects it has are unsigned: a service that lied could make a phone send a part
  to a computer that ignores it, as it could already misreport a job. A project id names no path, and a computer looks it
  up in its own list; nothing from the service is used as a folder. Project names now pass through the service.
- A question shows everything it is about, or is not asked: a command over 4,000 characters, or a request that does not
  say what it is for, is refused and the person is told. Only a file's own words may be cut, after everything else, and
  never for a file that decides what runs next. A coding agent's question carries the call it asked about; when the
  agent sent only a description, the phone says so. "Always" covers what follows without showing it, and for a coding
  agent that is everything it asks for in that job.
- Unsigned: stopping a job, and what comes back. So the service could stop or misreport a job. It can
  read what passes through it; nothing here is end-to-end encrypted.

## Who does a job

- The PC while it was seen in the last 45 seconds; else a cloud worker that offers the chosen model. A cloud worker is
  refused a job that a live PC could do, unless the order says `cloud`.
- A coding agent is offered only by a worker that has it, so only while the PC is on.
- Claimed in one database update with a 60 second lease, renewed by a task of its own. Losing the lease stops the run.
  A job whose worker went away is marked failed and never run again by itself: half of it may already have happened.
- Not available anywhere: the job waits and the phone says for what. The model is never changed for the person.
- A later message names the job before it. A worker that has that conversation goes on in it; another starts a new
  folder and is told what was said before.

## What a job may touch

- Its own folder, `~/.viv/superbot/jobs/<chat>/`, with `in/` and `out/`. Only plain files directly in `out/` go back.
- Our own agent runs in Ask mode, commands held to that folder where the computer can do so. A closed list
  (`core::delegated`) runs unasked: edits in the folder while it is held there, and a few commands that only look, each
  alone, with no pipe, redirection, substitution or path outside. Everything else asks. Questions go to the phone, wait
  10 minutes, then are refused. "Allow for this job" is held by the worker, and is never offered for leaving the folder,
  a file that decides what runs next, what the second opinion flags, what speaks to people, or a command recognised as
  outward or impossible to undo.
- **What this does not promise:** that nothing outward runs unasked after the person allowed a command for the job. A
  test or build runner runs the project's own code, and Windows does not cut the network, so those ask.
- A coding agent runs its own tools, so the folder does not hold it. Its questions reach the phone the same way.
- A person started each job and can stop it, so this is not a bot running alone; `core::unattended` still governs those.
- "Allow for this job" covers one tool, and never a command that leaves the folder or a file that decides what runs next:
  those are asked for each time.
- A job that names a project is a conversation of that project, in its sidebar, and marked as Superbot's. Without one
  it stays in its own folder and is no project. A job never changes the desktop's chosen model or an agent's preferred
  one.
- A phone that has not given this computer work before waits for one yes given on the computer, for that phone's key
  on that computer; another key asks again. What it sent is held and starts when the yes is given, after being checked
  again (still signed in, its own signature, not older than a day); older work lapses. Removing the phone drops it. The
  worker must stay open meanwhile: a held job is not kept across a restart. The yes is given at the computer only, in
  the app or with `viv work allow` typed at a terminal; an agent's command that names it asks first. A cloud machine
  asks nothing: nobody is at it.

## Keys in the cloud

A cloud worker makes a key pair and prints two 80-bit halves on its own console: the fingerprint of its public key, and a
secret the service never sees. `viv work share-keys <both>` on the PC refuses any other key, then seals the provider keys
to it (X25519, HKDF-SHA256 with the secret as salt, AES-256-GCM). Without the secret nobody can seal one the worker opens.
Subscriptions and coding-agent sign-ins are never shared.

## The Sarvam key on every device

Typed once, on the phone, it is kept by the service for the person's other devices: sealed with `HUB_KEYS_SECRET`, which is
in the service's environment and not in its database. So a copy of the database gives no key away, but whoever runs the
service can open them. A worker looks every few minutes (`GET /v1/keys/sarvam?have=N`) and puts it where the app keeps
keys, or takes it away once it was removed. A key typed on the computer itself is never replaced or removed.

## Going on with a computer's own conversation

A synced conversation says where it lives (`home`: the computer's id and name, and the name of its folder; never the
path). A message the phone sends in it is an order with `thread` and `worker`. The computer uses the folder and the model
its own copy has, whatever the order says, adds the turn to that conversation in Ask mode, and the next sync takes it to
the phone. It is refused when the conversation, or its folder, is gone, or when it is at work there. Its files stay in the
project: nothing is sent back but words. A cloud worker is never given one.

## Needs the person

Migration 15 on the live database, a deploy of the service, and a cloud machine with an account and a cost.
