# store

Parts of `store.rs` split out to keep it under the 600-line limit.

- `init.rs`: opening the database, its schema and the vector index.
- `entries.rs`: adding, finding, changing and removing memory entries.
