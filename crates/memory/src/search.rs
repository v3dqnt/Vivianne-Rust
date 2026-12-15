//! Part of `lib.rs`.

use super::{
    GATE_REL_FLOOR, GATE_REL_FLOOR_BM25_ONLY, MemoryEntry, USER_ROOT, budget,
    category_half_life_days, dynamic_gate_select_with, effective_confidence, entities, graph,
    hindsight, rerank, rrf, store, temporal, trace, user_store_exists,
};

/// Minimum cumulative weight for a BFS cascade result to be surfaced in
/// recall output. Lower values surface more distantly-related memories.
pub(super) const CASCADE_WEIGHT_FLOOR: f32 = 0.3;

/// Load the edge slice reachable from `seeds` within `max_depth` hops — the
/// input `graph::bfs_cascade` walks. Instead of loading the store's whole
/// edge table per recall, one query per hop fetches only the edges that
/// touch the IDs discovered by the previous round. The over-fetch (incoming
/// edges included) is harmless: `bfs_cascade` decides what to walk from the
/// slice, and duplicate rows are deduplicated by its visited set.
pub(super) async fn cascade_edges(
    root: &str,
    seeds: &[String],
    max_depth: usize,
) -> Vec<self::graph::Edge> {
    if seeds.is_empty() || max_depth == 0 {
        return Vec::new();
    }
    let mut frontier: Vec<String> = seeds.to_vec();
    let mut seen: std::collections::HashSet<String> = seeds.iter().cloned().collect();
    let mut edges: Vec<self::graph::Edge> = Vec::new();
    for _ in 0..max_depth {
        if frontier.is_empty() {
            break;
        }
        if let Ok(batch) = self::store::edges_touching(root, &frontier).await {
            frontier = batch
                .iter()
                .flat_map(|e| [e.source.clone(), e.target.clone()])
                .filter(|id| seen.insert(id.clone()) && !seeds.contains(id))
                .collect();
            edges.extend(batch);
        } else {
            break;
        }
    }
    edges
}

/// Options for the LLM reranker within recall. When `None`, the reranker
/// is skipped entirely and only the heuristic dynamic gate runs (the default
/// no-LLM path). When `Some`, the topic-stability gate in `rerank.rs` may
/// still skip the reranker — it self-counts stable-topic turns against the
/// query embedding `recall` already computes, so no turn number or embedding
/// has to be threaded through here.
pub struct RerankerOptions<'a> {
    pub app: &'a vivianne_ai::events::Events,
    pub model: &'a vivianne_ai::host::ModelRef,
    /// The focused query — latest user intent, noise-stripped. Used as the
    /// "CURRENT REQUEST" in the reranker prompt. When `None`, falls back to
    /// the raw `query` parameter.
    pub focused_query: Option<&'a str>,
}

/// Hybrid search: BM25 lexical rank (SQLite FTS5) fused with cosine-similarity
/// vector rank via Reciprocal Rank Fusion (ported from TencentDB-Agent-Memory's
/// `rrfMerge`; see `rrf`). Vector search only runs when `auth` resolves
/// an embedding API key — with no key configured this degrades gracefully to
/// BM25-only, which is still a real relevance ranking (vs. the old naive
/// substring-overlap count).
///
/// The raw RRF merge is then filtered through the **dynamic two-threshold gate**
/// (score-relative, not fixed top-K) and the effective confidence decays the
/// combined score so stale/low-confidence entries sink below the gate even if
/// their raw embedding similarity is high.
///
/// When `reranker` is `Some`, the pipeline runs an **LLM listwise reranker**
/// (subject to the topic-stability gate) between confidence decay and the
/// dynamic gate. The reranker can reject ALL memories (return `[]`) — a
/// stricter empty-gold signal than the absolute score floor alone.
pub async fn recall(
    root: &str,
    query: &str,
    auth: Option<&std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
    reranker: Option<RerankerOptions<'_>>,
) -> Vec<MemoryEntry> {
    recall_at(root, query, None, auth, reranker).await
}

/// The end of a day (`YYYY-MM-DD`) or month (`YYYY-MM`), UTC, in ms since
/// the epoch — the moment `recall`'s `as_of` asks about.
pub fn parse_as_of(s: &str) -> Option<u64> {
    let parts: Vec<i64> = s
        .trim()
        .split('-')
        .map(|p| p.parse::<i64>().ok())
        .collect::<Option<_>>()?;
    let (y, m, d) = match parts.as_slice() {
        [y, m] => (*y, *m, None),
        [y, m, d] => (*y, *m, Some(*d)),
        _ => return None,
    };
    if !(1..=12).contains(&m) || !(1970..=9999).contains(&y) {
        return None;
    }
    // Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
    let days = |y: i64, m: i64, d: i64| {
        let y = if m <= 2 { y - 1 } else { y };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    };
    // The first day after the period, so everything within it counts.
    let next = match d {
        Some(d) if (1..=31).contains(&d) => days(y, m, d) + 1,
        Some(_) => return None,
        None => {
            if m == 12 {
                days(y + 1, 1, 1)
            } else {
                days(y, m + 1, 1)
            }
        }
    };
    Some((next * 86_400_000 - 1) as u64)
}

/// `recall` over what was true at `as_of` (ms since epoch) — "what did I
/// think in March" — or what is true now, for `None`.
pub async fn recall_at(
    root: &str,
    query: &str,
    as_of: Option<u64>,
    auth: Option<&std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
    reranker: Option<RerankerOptions<'_>>,
) -> Vec<MemoryEntry> {
    recall_in(root, true, query, as_of, auth, reranker).await
}

/// `recall_at`, with or without the user's own store — the benchmark
/// measures a project store on its own.
pub(crate) async fn recall_in(
    root: &str,
    include_user: bool,
    query: &str,
    as_of: Option<u64>,
    auth: Option<&std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
    reranker: Option<RerankerOptions<'_>>,
) -> Vec<MemoryEntry> {
    recall_with(
        root,
        include_user,
        query,
        as_of,
        auth,
        reranker,
        Effort {
            depth: self::budget::Depth::Mid,
            patience: None,
            source: "api",
        },
    )
    .await
}

/// How hard one recall tries.
pub(crate) struct Effort {
    pub depth: self::budget::Depth,
    /// The longest to wait on anything outside this machine's store (the embedder, a Hindsight server); what has not
    /// answered by then is left out.
    pub patience: Option<std::time::Duration>,
    /// Who is asking, for the debug log: `tool`, `context`, `topic`, `list` or `api`.
    pub source: &'static str,
}

/// `work`'s answer, or nothing if it takes longer than `patience`.
pub(super) async fn within<T>(
    patience: Option<std::time::Duration>,
    work: impl std::future::Future<Output = T>,
) -> Option<T> {
    match patience {
        Some(limit) => tokio::time::timeout(limit, work).await.ok(),
        None => Some(work.await),
    }
}

#[allow(clippy::too_many_lines)]
/// `recall_in` at a chosen depth: how many hits, how many graph hops, and whether the reranker runs (see `budget`).
pub(crate) async fn recall_with(
    root: &str,
    include_user: bool,
    query: &str,
    as_of: Option<u64>,
    auth: Option<&std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
    reranker: Option<RerankerOptions<'_>>,
    effort: Effort,
) -> Vec<MemoryEntry> {
    let Effort {
        depth,
        patience,
        source,
    } = effort;
    let started = std::time::Instant::now();
    let asked_with_reranker = reranker.is_some() && depth.rerank();
    let hits_cap = depth.hits();
    let hops = depth.hops();
    let reranker = if depth.rerank() { reranker } else { None };
    let user_store = include_user && user_store_exists();
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }

    let embedding = within(
        patience,
        vivianne_ai::ai::embedding::embed_query(auth.map(|a| a.as_ref()), query),
    )
    .await
    .and_then(Result::ok)
    .flatten();
    let embedded = embedding.is_some();
    // A time in the question ("last spring", "in March 2025") is a window: what happened in it is its own list, and a fact that fits it ranks higher.
    let window = as_of
        .is_none()
        .then(|| self::temporal::window_of(query, chrono::Utc::now().date_naive()))
        .flatten();
    // This project's store and the user's own, searched together: each
    // gives a keyword list and a vector list, and all four are fused.
    let search = |store: &'static str, user_wide: bool| {
        let store_root = if user_wide {
            store.to_string()
        } else {
            root.to_string()
        };
        let embedding = embedding.clone();
        async move {
            if user_wide && !user_store {
                return Vec::new();
            }
            let fts = self::store::search_fts_at(&store_root, query, hits_cap * 3, as_of)
                .await
                .unwrap_or_default();
            let vec = match embedding {
                Some(e) => {
                    self::store::search_vector_scored_at(&store_root, &e, hits_cap * 3, as_of)
                        .await
                        .map(|hits| hits.into_iter().map(|(e, _)| e).collect())
                        .unwrap_or_default()
                }
                None => Vec::new(),
            };
            let mark = |mut v: Vec<MemoryEntry>| {
                v.iter_mut().for_each(|e| e.user_wide = user_wide);
                v
            };
            // Everything linked to an entity the query names: "what do we know about Tauri" is one lookup, not a guess at wording.
            let ids = match as_of {
                // Entity links do not say when a fact stopped holding, so a question about then goes without them.
                Some(_) => Vec::new(),
                None => self::entities::recall_ids(&store_root, query).await,
            };
            let named = if ids.is_empty() {
                Vec::new()
            } else {
                self::store::get_entries_by_ids(&store_root, &ids)
                    .await
                    .unwrap_or_default()
            };
            let timed = match window {
                Some(w) => {
                    self::store::entries_in_window(&store_root, w.start, w.end, hits_cap * 2)
                        .await
                        .unwrap_or_default()
                }
                None => Vec::new(),
            };
            vec![mark(fts), mark(vec), mark(named), mark(timed)]
        }
    };
    // A connected Hindsight server answers too; what it says joins the ranking as one more list.
    let external = async {
        if as_of.is_some() {
            Vec::new()
        } else {
            within(patience, self::hindsight::recall(query))
                .await
                .unwrap_or_default()
        }
    };
    let (project_lists, user_lists, external) =
        tokio::join!(search("", false), search(USER_ROOT, true), external);
    let lists: Vec<Vec<MemoryEntry>> = project_lists
        .into_iter()
        .chain(user_lists)
        .chain(std::iter::once(external))
        .filter(|l| !l.is_empty())
        .collect();

    if lists.is_empty() {
        return Vec::new();
    }

    // Step 1: RRF merge (identity ranking — no confidence factored in yet,
    // just position across the BM25 + vector lists of both stores)
    let merged = self::rrf::rrf_merge(&lists, |e: &MemoryEntry| e.id.clone(), self::rrf::RRF_K);

    // Step 2: Decay the RRF score by each entry's effective confidence so
    // stale/rarely-accessed entries sink below the gate threshold
    let mut confidence_decayed: Vec<(MemoryEntry, f32)> = merged
        .into_iter()
        .map(|(entry, rrf_score)| {
            let half_life = category_half_life_days(&entry.kind);
            let conf = effective_confidence(
                entry.confidence,
                entry.created_at,
                entry.last_accessed_at,
                entry.access_count,
                half_life,
            );
            // Multiply the raw RRF score by effective confidence
            (entry, (rrf_score as f32) * conf)
        })
        .collect();
    // A question with a time in it: a fact from that time gains a little and one from far away loses a little (bounded; see `temporal`).
    if let Some(w) = window {
        for (store, user_wide) in [(root, false), (USER_ROOT, true)] {
            let ids: Vec<String> = confidence_decayed
                .iter()
                .filter(|(e, _)| e.user_wide == user_wide)
                .map(|(e, _)| e.id.clone())
                .collect();
            let times = self::store::times_of(store, &ids).await.unwrap_or_default();
            for (e, score) in confidence_decayed
                .iter_mut()
                .filter(|(e, _)| e.user_wide == user_wide)
            {
                if let Some(t) = times.get(&e.id) {
                    *score *= self::temporal::multiplier(*t, w);
                }
            }
        }
    }

    // Sort by the confidence-decayed score descending
    confidence_decayed.sort_by(|a, b| b.1.total_cmp(&a.1));

    // Step 3: Apply the heuristic dynamic gate unconditionally — extracts
    // the top candidates from the confidence-decayed ranking. This is the
    // result we use when no reranker is configured or when the reranker
    // is skipped by the topic-stability gate. With no embedding the RRF
    // merge is BM25-only and its scores are noisier, so a slightly relaxed
    // relative floor keeps paraphrase hits from being cut on spread alone.
    let gate_floor = if embedding.is_some() {
        GATE_REL_FLOOR
    } else {
        GATE_REL_FLOOR_BM25_ONLY
    };
    let heuristic_results = dynamic_gate_select_with(confidence_decayed, hits_cap, gate_floor);

    // Step 4: Optional LLM reranker (with topic-stability gate)
    let selected: Vec<MemoryEntry> = if let Some(opts) = reranker {
        let candidates: Vec<MemoryEntry> =
            heuristic_results.iter().map(|(e, _)| e.clone()).collect();

        if candidates.is_empty() {
            return Vec::new();
        }

        // Topic-stability gate: decide whether to actually call the LLM. It
        // self-counts stable-topic turns internally against the query
        // embedding computed above; `None` there is the conservative case —
        // rerank anyway.
        let should_rerank = self::rerank::should_run_rerank(embedding.as_deref());

        if should_rerank {
            let focused = opts.focused_query.unwrap_or(query);
            let result = self::rerank::rerank(opts.app, opts.model, focused, &candidates).await;

            // Record the rerank for the topic-stability gate
            if let Some(emb) = &embedding {
                self::rerank::record_rerank(emb.clone());
            }

            match result {
                Some(reordered) => {
                    // Apply the dynamic gate on top of the LLM's ranking
                    self::rerank::rerank_and_gate(reordered, hits_cap)
                }
                None => {
                    // Reranker failed — fall back to heuristic results
                    candidates
                }
            }
        } else {
            // Topic-stability gate skipped the reranker — use heuristic results
            candidates
        }
    } else {
        // No reranker configured → pure heuristic path
        heuristic_results.into_iter().map(|(e, _)| e).collect()
    };

    // Step 5: BFS cascade — from seed entries (the directly-matched results),
    // follow typed edges to discover indirectly related memories. Cascade
    // results are ranked below direct matches with a fractional score.
    let mut gated = selected;
    // Each store's edges link only its own facts, so each cascades from its
    // own seeds — hop-wise edge fetches (`cascade_edges`) instead of a full
    // table scan per turn.
    for (store, user_wide) in [(root, false), (USER_ROOT, true)] {
        if (user_wide && !user_store) || as_of.is_some() {
            continue;
        }
        let seed_ids: Vec<String> = gated
            .iter()
            .filter(|e| e.user_wide == user_wide)
            .map(|e| e.id.clone())
            .collect();
        if seed_ids.is_empty() {
            continue;
        }
        let edges = cascade_edges(store, &seed_ids, hops).await;
        if edges.is_empty() {
            continue;
        }
        let cascade = self::graph::bfs_cascade(&seed_ids, &edges, hops, CASCADE_WEIGHT_FLOOR);
        if cascade.is_empty() {
            continue;
        }
        // Filter out entries already in the direct results
        let existing: std::collections::HashSet<&str> =
            gated.iter().map(|e| e.id.as_str()).collect();
        let new_ids: Vec<String> = cascade
            .iter()
            .map(|r| r.entry_id.clone())
            .filter(|id| !existing.contains(id.as_str()))
            .collect();
        if new_ids.is_empty() {
            continue;
        }
        if let Ok(cascade_entries) = self::store::get_entries_by_ids(store, &new_ids).await {
            // Add cascade entries sorted by cumulative_weight descending,
            // ranked below direct matches.
            let cascade_to_add: Vec<String> = cascade
                .iter()
                .filter(|r| !existing.contains(r.entry_id.as_str()))
                .map(|r| r.entry_id.clone())
                .collect();
            for cid in &cascade_to_add {
                if let Some(entry) = cascade_entries.iter().find(|e| e.id == *cid) {
                    let mut entry = entry.clone();
                    entry.user_wide = user_wide;
                    gated.push(entry);
                }
            }
        }
    }

    // Step 6: Bump access_count + last_accessed_at for surfaced entries —
    // batched as one UPDATE per store (the project store and the user-wide
    // one are separate databases) instead of one write per entry.
    {
        let project_ids: Vec<String> = gated
            .iter()
            .filter(|e| !e.user_wide)
            .map(|e| e.id.clone())
            .collect();
        let user_ids: Vec<String> = gated
            .iter()
            .filter(|e| e.user_wide)
            .map(|e| e.id.clone())
            .collect();
        if !project_ids.is_empty() {
            let _ = self::store::touch_entries(root, &project_ids).await;
        }
        if !user_ids.is_empty() {
            let _ = self::store::touch_entries(USER_ROOT, &user_ids).await;
        }
    }

    self::trace::note(self::trace::recall_line(&self::trace::Recalled {
        source,
        query,
        depth: depth.name(),
        took_ms: started.elapsed().as_millis(),
        embedded,
        reranked: asked_with_reranker,
        hits: &gated,
    }));
    gated
}
