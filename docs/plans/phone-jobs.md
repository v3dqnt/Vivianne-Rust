# Jobs from the phone

Status: being built. Written 2026-12-24, reviewed the same day.

The person writes to the superbot on the phone, picks a model, attaches files. A computer of theirs does the work in a
folder made for that job and sends the finished files back. With no computer on, a cloud machine does it.

```
phone ──signed job, files──► service ◄──claims, asks, answers, files── worker (this PC, or a cloud machine)
```

The worker calls out; nothing listens on the PC.

## Pieces

- **Worker:** `host::work`, a loop the desktop app runs while its switch is on (off by default). `viv work` is the same
  loop with no window, for the cloud. A lock file keeps two from running on one computer.
- **Seen:** every 15 seconds while idle, 3 while it works. The list of models (names only) goes when it changed.
- **Job:** `uploading → queued → running → done | failed | cancelled`. The phone chooses the id and submits once every
  file part is there. The worker marks it done once every finished file is there.
- **Events:** each job has a numbered list (said, step, question, answered). The phone reads what is after the last one it has.
- **Files:** parts of at most 1 MiB. 10 files and 20 MiB each way per job, 60 MiB per person. What was sent is deleted
  when the job ends; everything goes after 7 days.
- The service runs nothing in the background, so a lost worker and old jobs are dealt with when somebody next calls.

## Choosing where, what and how hard

An order may also say `project`, `thinking`, `title`, `place`, `switch_model`, `mode` and `kind`
(`crates/projects/src/jobs.rs`). All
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
- `mode`: `auto`, `ask` or `plan`. It only narrows: `auto` is the closed list a delegated job runs unasked, never the
  app's Auto; `ask` also asks before edits; `plan` only looks, held by the tools, and replies with the plan. Each seat
  lists the `modes` it can be held to, and a model its own where they differ; an order is refused, or given to nobody, where it lists another.
- `kind`: `code` (also an order without one) or `superbot`: other work the Superbot hands over. It is done in a folder
  of its own, shown in the computer's Superbot section and never in a project, without the connected apps; reading or
  writing outside that folder asks. It may name no `project` or `thread`.
- `find`: the computer is to find the project and the conversation. Its first step says "In <project>, <thread>". When
  it is not sure it starts nothing and ends the job with a `place` event naming two or three; the phone asks, and sends
  the same order as a new job with `project` and `thread` and the same picks. The `place` event is
  `{ "spots": [{ "project": id, "name": …, "thread": id or null, "title": … or null }] }` and the job ends `done`, with
  nothing changed. When nothing fits, the first spot may be a project still to be made (`project` is `new-<name>`,
  `thread` null): sent back, the computer makes that folder beside the others, never over one. The person's own words are in `earlier` when `text` rewords them. A `coding` event,
  `{ "why": … }`, says that work for the Superbot's
  section turned out to belong to a project.
- Coding work is started only after the person picked the model, mode and thinking on the phone and pressed Start;
  the Superbot picks only the project and the conversation.

**Old and new together.** An older worker or service ignores a part it does not know, which would put the work in the
wrong folder or place. So a service says what it passes on (`takes`, on `GET /v1/workers` and every `next` reply), and a
worker says what it knows (`supports`). The phone sends `place` only to a service that takes it, and `project`,
`thinking`, `switch_model`, `mode` and `kind` only for a computer that supports them; otherwise it says to update Vivianne there. The
service refuses an order naming a computer that does not, and gives such a job to no worker that does not. An older
service refuses a `next` with a field it does not know, so a worker sends `supports` and `projects` only after a reply
carried `takes`, and drops them again when a call that has them is refused.

## Trust

The service carries jobs but may not start one. `viv work pair` makes a 128-bit code, kept in the keychain and typed
into the phone once.

- A job is sent as the exact text of the order plus `HMAC-SHA256(code, "viv-job\n" + order)`. The order names the job,
  the words, the model, and each file's size and SHA-256. The worker acts on the order alone, does each id once, and refuses one more than 7 days old. (Each computer remembers what it did
  itself, so within that week the service could give the same order to a second one.)
- An answer is signed too, together with what the person was shown:
  `HMAC-SHA256(code, "viv-answer\n<job>\n<question>\n<allow|always|refuse>\n<title>\n<detail>\n<always>")`. So the service
  cannot show one question and get a yes to another.
- `project`, `thinking`, `title`, `place`, `switch_model`, `mode` and `kind` are inside the signed order, so the service cannot change
  them. What a worker supports and which projects it has are unsigned: a service that lied could make a phone send a part
  to a computer that ignores it, as it could already misreport a job. A project id names no path, and a computer looks it
  up in its own list; nothing from the service is used as a folder. Project names now pass through the service.
- A question shows everything it is about, or is not asked: a command over 4,000 characters, or a request that does not
  say what it is for, is refused and the person is told. Only a file's own words may be cut, after everything else, and
  never for a file that decides what runs next. A coding agent's question carries the call it asked about; when the
  agent sent only a description, the phone says so. "Always" covers what follows without showing it, and for a coding
  agent that is everything it asks for in that job.
- Unsigned: stopping a job, and what comes back. So the service could stop or misreport a job, never start one. It can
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
- Our own agent runs in Ask mode, commands held to that folder where the computer can do so. Questions go to the phone,
  wait 10 minutes, then are refused. "Allow for this job" is held by the worker.
- A coding agent runs its own tools, so the folder does not hold it. Its questions reach the phone the same way.
- A person started each job and can stop it, so this is not a bot running alone; `core::unattended` still governs those.
- "Allow for this job" covers one tool, and never a command that leaves the folder or a file that decides what runs next:
  those are asked for each time.
- It never becomes a project on the desktop, and never changes the desktop's chosen model or an agent's preferred one.

## Keys in the cloud

The service never holds a readable key. A cloud worker makes a key pair and prints two 80-bit halves on its own console:
the fingerprint of its public key, and a secret the service never sees. `viv work share-keys <both>` on the PC refuses
any other key, then seals the provider keys and the pairing code to it (X25519, HKDF-SHA256 with the secret as salt,
AES-256-GCM). Without the secret nobody can seal one the worker opens, so the service cannot plant a pairing code of its
own. Subscriptions and coding-agent sign-ins are never shared.

## Needs the person

Migration 15 on the live database, a deploy of the service, and a cloud machine with an account and a cost.
