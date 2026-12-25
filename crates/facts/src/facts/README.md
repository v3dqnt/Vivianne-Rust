# facts

The memory itself (docs/plans/memory-rebuild.md): facts, who they are about, and finding them.

- `mod.rs`: what a fact is and the rules for keeping one.
- `slots.rs`: the fixed list of what can be known, and how many values each holds.
- `people.rs`: who a name belongs to, and joining two who turn out to be one.
- `gaps.rs`: what is unclear or missing, as questions, and what each answer does.
- `recall.rs`: finding what a request needs, without the network.
- `notes.rs`: what was talked about, as text, for what fits no fact. `import.rs`: taking in an older memory, once, or a device's into the account's.
- `device.rs`: a device's memory kept the same as the account's. `ids.rs`: ids both sides make alike.
- `store.rs`: the SQLite file.

Links between facts:

- `whose.rs`: whose a fact is, and for "Rahul is Priya's husband", whose at both ends.
- `ties.rs`: words for how two people are tied, read from either end, and ties made of two ("uncle").
- `reading.rs`: what a request asks for, followed step by step: "my sister's husband's company".
- `asked.rs`: a request as understood, and which facts may answer it.
- `links.rs`: who is whose, what lies in what, and how two are connected.
- `seek.rs`: finding someone by several things known of them.

A link is a fact whose value names someone or something (`object`). What follows from links is never stored.
- `when.rs`: what time it is for the person, also when the service works on their memory.
- `unsaid.rs`: that something was forgotten (hashes only), so an old copy cannot bring it back.
