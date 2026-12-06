# runtime/hivemind

Turns finished sessions into clean training records, on this machine, while the app is idle and only when the person turned it on.

- `scrub.rs`: removes what must not leave a session: keys and tokens, emails, phone numbers, card numbers (checked with the Luhn sum), IBANs (checked with their own sum), IP addresses, home folder names, git authors, credentials in addresses, the project's own path. It runs before the model sees anything and again on what comes back; a record in which the second pass still finds something is dropped, not repaired.
- `record.rs`: the shape of a record (chat messages with tool calls, an outcome, and, labelled as inferred, a reconstruction of how the work went) and how it is built from a saved thread, leaving out what the app added, web and desktop content, and failed or empty runs.
- `store.rs`: what has been processed (a small SQLite index, so a session is never done twice and a duplicate is not kept) and the zstd shards the records are written to; `export` joins them into one file the person can train on or send.

Nothing here sends anything anywhere.
