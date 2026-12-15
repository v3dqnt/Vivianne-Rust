//! Part of `lib.rs`.

use super::{
    MemoryEntry, PERSONA_BATCH_SIZE, USER_ROOT, append_entry, entities, evolve, graph,
    is_user_wide_kind, memory_dir, now_ms, persona_path, read_entries, read_state, redact_secrets,
    sleep, slug, store, trace, writes,
};

/// Record a turn's note as a memory entry (see `capture`). Only while memory
/// is enabled; deduped against the most recent entry so an idle loop doesn't spam
/// near-identical notes turn after turn.
pub async fn auto_capture(
    root: &str,
    summary: &str,
    thread: Option<&str>,
    auth: Option<std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
) -> Result<Option<MemoryEntry>, String> {
    let state = read_state(root).await;
    if !state.enabled || summary.trim().is_empty() {
        return Ok(None);
    }
    let text = redact_secrets(summary.trim());
    let entries = read_entries(root).await;
    if entries.last().is_some_and(|e| e.text == text) {
        self::trace::event("note skipped", "same as the last one");
        return Ok(None);
    }
    let entry = MemoryEntry {
        id: uuid::Uuid::new_v4().to_string(),
        key: format!("auto_{}", slug(&text)),
        text,
        kind: "auto".to_string(),
        session_id: thread.map(str::to_owned),
        created_at: now_ms(),
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    append_entry(root, &entry).await?;
    let _ = self::store::insert_entry(root, &entry).await;
    self::trace::event("note written", &entry.text);
    spawn_background_embed(root, &entry, auth);
    self::sleep::mark_dirty(root);
    Ok(Some(entry))
}

pub(super) const L1_SYSTEM_PROMPT: &str = "You distill raw conversation notes into durable atomic facts worth remembering long-term. \
For each input line, decide whether it contains something durable (skip pure one-off actions with nothing worth keeping). \
Classify each kept fact as exactly one of: \"persona\" (a stable trait or preference about the user), \"episodic\" (something time-bound that happened), or \"instruction\" (a standing directive/rule the user gave). \
Assign each fact a short (1-3 word) scene_name describing what topic/task it relates to. \
List the entities the fact is about (people, projects, libraries, organizations, places, key concepts; at most 6, by their usual name, not pronouns or generic words) as \"entities\": [{\"name\": \"...\", \"kind\": \"person|project|library|organization|place|concept\"}]. \
If the note says when the thing happened, give \"occurred_at\" as YYYY-MM-DD, otherwise leave it out. Give \"perspective\": \"self\" for what the user or agent did or experienced, \"world\" for facts about anything else. \
Respond with ONLY a JSON array, no prose, no markdown fence: [{\"text\": \"...\", \"kind\": \"persona|episodic|instruction\", \"scene_name\": \"...\", \"entities\": [], \"occurred_at\": \"...\", \"perspective\": \"self|world\"}]. \
If nothing is durable, respond with [].";

/// Batch L1 fact extraction: pull unprocessed turn-close notes, ask the
/// current chat model to distill them into typed atomic facts + scene tags,
/// store each as its own memory entry. Fire-and-forget — call via
/// `tokio::spawn`, never awaited from the turn loop. On any failure
/// (network, parse, missing key) this silently no-ops and leaves
/// `last_extraction_at` unchanged so the same batch is retried next trigger,
/// mirroring `auto_capture`'s existing "best effort, never blocks a turn" contract.
pub async fn run_l1_extraction(
    app: vivianne_ai::events::Events,
    root: String,
    model: vivianne_ai::host::ModelRef,
) {
    let state = read_state(&root).await;
    if !state.enabled || !state.extraction_enabled {
        return;
    }
    let Some(_busy) = writes::Extracting::claim(&root) else {
        return;
    };
    let after_ms = read_state(&root).await.last_extraction_at.unwrap_or(0);
    let batch = match self::store::entries_since(&root, "auto", after_ms, 20).await {
        Ok(b) if !b.is_empty() => b,
        _ => return,
    };

    let user_prompt = batch
        .iter()
        .enumerate()
        .map(|(i, e)| format!("{}. {}", i + 1, e.text))
        .collect::<Vec<_>>()
        .join("\n");
    let response = match vivianne_ai::ai::completion::complete_background(
        &app,
        &model,
        L1_SYSTEM_PROMPT,
        &user_prompt,
    )
    .await
    {
        Ok(r) => r,
        Err(e) => {
            log::warn!("[memory] L1 extraction call failed, will retry next batch: {e}");
            return;
        }
    };

    let Some(serde_json::Value::Array(facts)) =
        vivianne_ai::ai::completion::extract_json_array(&response)
    else {
        log::warn!("[memory] L1 extraction returned unparseable output, skipping this batch");
        extracted_up_to(&root, &batch).await;
        return;
    };

    let mut candidates = Vec::new();
    for fact in &facts {
        let Some(text) = fact
            .get("text")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let kind = fact
            .get("kind")
            .and_then(|v| v.as_str())
            .unwrap_or("episodic");
        let kind = if matches!(kind, "persona" | "episodic" | "instruction") {
            kind
        } else {
            "episodic"
        };
        let scene = fact
            .get("scene_name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(String::from);
        let text = redact_secrets(text);
        candidates.push(self::evolve::Candidate {
            entry: MemoryEntry {
                id: uuid::Uuid::new_v4().to_string(),
                key: format!("{kind}_{}", slug(&text)),
                text,
                kind: kind.to_string(),
                session_id: None,
                created_at: now_ms(),
                confidence: 1.0,
                access_count: 0,
                last_accessed_at: 0,
                embedding_model: None,
                user_wide: false,
            },
            scene,
            extra: self::entities::parse_extracted(fact),
        });
    }
    // Reconciled against what is already known (ADD / UPDATE / DELETE /
    // NOOP) instead of appended: see `evolve`. Facts about the user
    // themselves are reconciled against the user's own store.
    let (user_facts, project_facts): (Vec<_>, Vec<_>) = candidates
        .into_iter()
        .partition(|c| is_user_wide_kind(&c.entry.kind));
    let (mut added, mut updated, mut deleted, mut skipped) =
        self::evolve::write_facts(&app, &root, &model, project_facts).await;
    if !user_facts.is_empty() {
        self::sleep::mark_dirty(USER_ROOT);
        let (a, u, d, s) = self::evolve::write_facts(&app, USER_ROOT, &model, user_facts).await;
        added += a;
        updated += u;
        deleted += d;
        skipped += s;
    }
    log::info!(
        "[memory] L1 extraction from {} notes: {added} added, {updated} merged, {deleted} replaced, {skipped} already known",
        batch.len()
    );

    // Up to the last note read, not to now: any beyond this batch are still to be read.
    extracted_up_to(&root, &batch).await;

    // The profile is the user's: built from their store, kept with it.
    let persona_after = read_state(USER_ROOT)
        .await
        .last_persona_synthesis_at
        .unwrap_or(0);
    if let Ok(n) = self::store::count_since(USER_ROOT, "persona", persona_after).await {
        if n as u64 >= PERSONA_BATCH_SIZE {
            run_l3_persona_synthesis(app, USER_ROOT.to_string(), model).await;
        }
    }
}

pub(super) async fn extracted_up_to(root: &str, batch: &[MemoryEntry]) {
    if let Some(last) = batch.last().map(|e| e.created_at) {
        let _ = writes::update_state(root, |s| s.last_extraction_at = Some(last)).await;
    }
}

/// Re-synthesize `.vivianne/memory/persona.md` from all accumulated
/// `kind = "persona"` facts. Fire-and-forget, best-effort — same failure
/// contract as `run_l1_extraction`. Chained from the tail of `run_l1_extraction`
/// (using the same model already resolved there) rather than triggered
/// separately, since persona facts only ever appear as L1 extraction output.
pub async fn run_l3_persona_synthesis(
    app: vivianne_ai::events::Events,
    root: String,
    model: vivianne_ai::host::ModelRef,
) {
    let state = read_state(&root).await;
    let current = tokio::fs::read_to_string(persona_path(&root))
        .await
        .unwrap_or_default();
    // Only what arrived since the last pass: the profile is edited by
    // deltas (ACE), not regenerated from a window of recent facts, which is
    // how repeated rewrites erode detail.
    let since = if current.trim().is_empty() {
        0
    } else {
        state.last_persona_synthesis_at.unwrap_or(0)
    };
    let persona_facts = match self::store::entries_since(&root, "persona", since, 50).await {
        Ok(f) if !f.is_empty() => f,
        _ => return,
    };
    let Some(read_up_to) = persona_facts.last().map(|e| e.created_at) else {
        return;
    };
    let profile = match self::evolve::evolve_profile(&app, &model, &current, &persona_facts).await {
        Ok(Some(profile)) => profile,
        Ok(None) => {
            let _ = writes::update_state(&root, |s| s.last_persona_synthesis_at = Some(read_up_to))
                .await;
            return;
        }
        // The call failed: the same facts are read again next time.
        Err(error) => {
            log::warn!("[memory] profile not updated: {error}");
            return;
        }
    };

    if let Err(e) = tokio::fs::create_dir_all(memory_dir(&root)).await {
        log::warn!("[memory] failed to create memory dir for persona.md: {e}");
        return;
    }
    if let Err(e) = tokio::fs::write(persona_path(&root), profile.trim()).await {
        log::warn!("[memory] failed to write persona.md: {e}");
        return;
    }

    let _ = writes::update_state(&root, |s| s.last_persona_synthesis_at = Some(read_up_to)).await;
    log::info!(
        "[memory] profile updated from {} new facts",
        persona_facts.len()
    );
}

/// Background maintenance: infer `RelatesTo` and `InCluster` edges between
/// entries that share a `scene_name` (tagged during L1 extraction). This
/// connects facts about the same topic so the BFS cascade can surface them
/// together even when only some match the query directly.
///
/// Runs as a fire-and-forget spawn — never blocks the caller. The crawl
/// limit avoids O(entries²) work on a large store; realistically, scene
/// clusters are small (usually 2-10 entries per scene).
pub async fn run_edge_inference(root: &str, entry_id: &str, scene_name: Option<&str>) {
    let Some(scene) = scene_name else { return };
    let scene = scene.trim().to_lowercase();
    if scene.is_empty() {
        return;
    }
    let root = root.to_string();
    let entry_id = entry_id.to_string();

    tokio::spawn(async move {
        // Find sibling entries sharing this scene_name in SQLite
        let siblings = match self::store::entries_with_scene(&root, &scene, 20).await {
            Ok(e) => e,
            Err(_) => return,
        };
        if siblings.len() < 2 {
            return; // No peers to link to
        }

        for sibling in &siblings {
            if sibling.id == entry_id {
                continue; // Don't link to self
            }
            let edge = self::graph::Edge {
                source: entry_id.clone(),
                target: sibling.id.clone(),
                kind: self::graph::EdgeKind::HasTag { tag: scene.clone() },
                created_at: now_ms(),
            };
            let _ = self::store::insert_edge(&root, &edge).await;
        }
    });
}

/// Fire-and-forget: embed a newly written entry's text and store the vector,
/// without blocking the caller. No-op when `auth` is `None` (no app handle
/// available at the call site) or when no embedding key is configured —
/// `ai::embedding::embed_text` already treats that as `Ok(None)`, not an error.
pub(super) fn spawn_background_embed(
    root: &str,
    entry: &MemoryEntry,
    auth: Option<std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
) {
    let Some(auth) = auth else { return };
    let root = root.to_string();
    let id = entry.id.clone();
    let text = entry.text.clone();
    tokio::spawn(async move {
        if let Ok(Some(embedding)) = vivianne_ai::ai::embedding::embed_text(&auth, &text).await {
            let _ = self::store::update_embedding(
                &root,
                &id,
                &embedding,
                vivianne_ai::ai::embedding::embedding_model(),
            )
            .await;
        }
    });
}

/// Fire-and-forget reconcile of a freshly appended memory: embed its text
/// once (storing the vector so the embed isn't wasted), then look for an
/// already-stored near-identical entry. A ≥0.95 cosine hit means the model
/// restated something that was already known — the fresh copy is deleted and
/// the older one's access counter is bumped, so recall doesn't split its
/// score across two copies of the same fact. `remember` writes first and
/// calls this in the background, so the turn the write belongs to never
/// waits on the embed round-trip.
pub(super) fn spawn_background_dedup(
    root: &str,
    entry: &MemoryEntry,
    auth: Option<std::sync::Arc<vivianne_ai::ai::auth::AuthState>>,
) {
    let Some(auth) = auth else { return };
    let root = root.to_string();
    let id = entry.id.clone();
    let text = entry.text.clone();
    tokio::spawn(async move {
        let Ok(Some(emb)) = vivianne_ai::ai::embedding::embed_text(&auth, &text).await else {
            return;
        };
        let _ = self::store::update_embedding(
            &root,
            &id,
            &emb,
            vivianne_ai::ai::embedding::embedding_model(),
        )
        .await;
        // The self-hit occupies one of the two slots we ask for.
        let Ok(hits) = self::store::search_vector_scored(&root, &emb, 2).await else {
            return;
        };
        let Some((existing, _)) = hits.into_iter().find(|(e, s)| *s >= 0.95 && e.id != id) else {
            return;
        };
        // Drop the fresh copy from both mirrors (SQLite store + entries.jsonl),
        // then reinforce the survivor.
        let _ = self::store::delete_entry(&root, &id).await;
        let _ = writes::retain_entries(&root, |e| e.id != id).await;
        let _ = self::store::touch_entry(&root, &existing.id).await;
    });
}
