# tools/src/code

Copied from the original `agent/tools/code/` (and `sandbox.rs` from the 0901 backend).

- `repo_tools.rs`: `repo_clone` and `repo_overview`.
- `semantic_index.rs`: the index behind `code_search` (embeddings with a keyword fallback), kept in memory while it is used. `word_match.rs`: its keyword ranking.
- `checkers.rs`: per-language checkers `diagnostics` falls back on.
- `sandbox.rs`: command checks and the cleaned environment child processes get.
