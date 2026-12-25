# Memory, rebuilt

Status: built and used by the app, the CLI, the server and the add-on (steps 1 to 5 of the order below, extraction included). Not built: upkeep, search by meaning, encrypted sync. The sections up to "Order" are the design; what differs is under "Where it stands".

## What it is for

Remember the person well enough to act for them, tell similar things apart, know what it does not know, and ask.

## What is wrong today (crates/memory, 12,012 lines with its tests)

1. Memory and fact extraction are both off by default, so most people have none.
2. A remembered `preference`, `decision`, `convention` or `correction` never reaches the standing prompt (it loads only `fact` and `instruction`), and an inferred fact may overwrite it.
3. Contradictions are stored as an edge that nothing shows to the model or the person.
4. Duplicates are judged in four places with four thresholds (0.93, 0.95, 0.97, 0.90) by likeness alone. "Priya is my sister" and "Priya is my manager" are alike, and nothing knows they may be two people. A saved memory can be deleted in favour of an automatic note.
5. The person's own store gets no upkeep: its scheduled pass has no model.
6. A fact lives in up to three places (`entries.jsonl`, SQLite, a Hindsight server), summarised three ways (persona, observations, pages).
7. Recall asks the network for an embedding first and starts its own search only after the answer. Before a turn that wait is capped; in the `recall` tool it is not, and a model may re-rank after it.
8. Nothing ever asks.

## The shape

One table is the truth. Everything else is an index that can be rebuilt from it.

**Fact**: `id`, `scope` (the person, or a project), `subject` (an entity), `slot` (what about them: `works_at`, `prefers.editor`, or empty), `text`, `source` (`said`, `seen`, `inferred`), `from` and `to` (when it was true), `replaced_by`, `private`, `evidence`, `rev`.

**Entity**: `id`, `kind`, `name`, other names, and one line that sets it apart ("Priya, your sister"). Two entities may share a name.

**Gap**: something worth asking: a name that fits two entities, two `said` facts that disagree, or a slot a task needed and did not have.

### Telling things apart

- A fact is about an entity and a slot, not a sentence. Slot names come from a fixed list, and common variants are folded into it in code (`employer` to `works_at`), so two models file the same fact in the same place. What fits no slot is kept as plain text.
- Slots hold many values unless listed otherwise: a second child, language or editor adds.
- A short fixed list holds one value (employer, home city, date of birth). There a new value closes the old one without deleting it, so "where did I work before?" still answers.
- Who someone is (their relationship or role) never closes. "Priya is my sister" then "Priya is my manager" opens a gap: the same Priya?
- Order of trust: `said` over `seen` over `inferred`. A lower source never closes a higher one; it opens a gap.
- A name that fits two entities is never guessed, on reading or on writing. "Priya's birthday is May 3" with two Priyas is held until the person says which. Recall returns both with what sets them apart, and opens a gap.
- Likeness only proposes a duplicate. It is one only if the entity and slot match too.

### Asking

- During a task, a missing or ambiguous fact the task needs is asked at once with the `ask` tool, and the answer is saved as `said`.
- Otherwise gaps wait, ranked by how often they got in the way, and the bot asks one at a time under its pacing rules.
- "Don't ask about this" closes a gap for good. Health, religion, politics, sex and money are never asked about or inferred; they are kept only if the person says them, and marked private.

### Recall

1. No network: names in the request to entities to their live facts; full-text search; vectors already stored. Merged by rank.
2. The query's own embedding joins only if it arrives within a short budget.
3. No model re-ranks. The agent reads the results; that is the re-ranking.
4. Standing facts (what the person said about themselves and how they like to work) are kept rendered and rebuilt on write, not each turn.

### Writing

- What the person says outright is saved during the turn, by the `remember` tool.
- One small model call when a conversation goes quiet pulls out the rest as `seen` or `inferred`, with the words it came from.
- One upkeep job replaces observations, pages, persona, evolve and sleep.

## Safety

- Every write is screened for secrets, keys and card numbers, which are refused and never stored.
- Text from a page, email or message can only be `seen`, never `said`, and never becomes an instruction.
- Each fact shows where it came from. The person can read, correct, delete and export all of it; a delete removes it from every index and device.
- On the hub it is ciphertext. The key is made on the device, kept in the OS keychain, and wrapped by a passphrase to reach another device. The hub sees sizes and times, not words. API keys use the same vault.

## Sync

SQLite stays on each device as the working copy, because recall runs every turn. The hub's Postgres (Supabase) holds the encrypted copy every device follows. Rows carry `rev`; deletes sync as tombstones; vectors are rebuilt locally.

## Speed

Measured before and after, on the same machine, stores (1k, 10k, 100k facts) and queries: recall without network, recall as a person waits for it, write, and building the standing block. Reported as measured, including anything that gets slower.

## Quality

A fixed set of conversations with questions: recall of single facts, changed facts, two people with one name, questions with no answer (it must say so or ask), and planted instructions. Old and new are run on the same set.

## On or off

Memory is off today unless switched on. The new one is a visible choice at first run, with what it keeps said in plain words. Until it is made, nothing is saved.

## What is deleted, and what that costs

| Goes | Cost |
|---|---|
| `evolve`, `observations`, `reflect`, `rerank`, `graph`, `follow`, persona, the `entries.jsonl` copy | The `reflect` tool. The agent answers from recall instead. |
| `hindsight` and its settings page | Anyone connected to a Hindsight server loses the link. Nothing on that server is touched. |
| `pages` | People wrote these. Not carried over: their text was written by a model. They stay in the old file, and the settings editor goes. |
| Kept and rewritten | `/mem:` topics, app notes, the memory row and its Forget button, the app-api `memory.write` and `memory.search`, and the host, remote and add-on callers. |

`defense` (screening for secrets), `temporal` (reading "last spring") and `paths` are sound and stay.

## Not decided

A bot in the cloud cannot read a copy only the person's devices can open. Either it works without memory, or the person hands that bot a key for chosen facts. This blocks sync for bots, not the rebuild.

## Order

1. Benchmark and question set against the old code.
2. New store, entities, slots, recall.
3. Gaps and asking.
4. Extraction and upkeep.
5. Switch callers over, import old memories, then delete the old code. The old database is kept as a backup.
6. Encrypted sync, then key sync.

## Where it stands (24 December 2026)

The old modules are deleted. Their last scores, on the same questions, words only:

| | Old | New |
|---|---|---|
| Questions the code was written against | 5 of 17 | 17 |
| Held out, run again after later fixes | 4 of 15 | 9 |
| Connections, written against | 3 of 20 | 20 |
| Connections, held out | 3 of 16 | 6 |
| Easily mixed up, written against (`examples/apart.rs`) | not run | 13, then 18 of 19 |
| Easily mixed up, not tuned on | not run | 11 of 15 |
| Recall, median, 1,000 / 10,000 / 100,000 facts | 4.4 / 4.6 / 17.1 ms | 0.5 / 0.9 / 1.5 ms |
| One write | 15 to 19 ms | 0.7 to 2.3 ms |

The new store was given each fact's person, slot and value by hand; the old one only the sentence. So these figures say what the store can do, not what a model makes of it.

What differs from the design:

- Only words the person typed make a fact `said` (`typed.rs`). A schedule, another thread or an attached file never does.
- The model has `remember`, `recall`, `answer` and `forget`. An unclear save comes back as a question to ask; `answer` settles it, once the person has replied.
- Conversations are kept as notes beside the facts, and a small model reads facts out of them when the person allows it.
- An older `memory.db` is taken in once, and stays as a backup that forgets with the new one.
- Micro-app sessions have no memory. An app's own notes are as before.

Known misses: "what does he do for a living" finds the wrong fact first; "her son's mother"; the city a workplace is in; two people of one name, one known by employer and one by relation, become one; "pet" does not find "beagle" (nothing searches by meaning).
