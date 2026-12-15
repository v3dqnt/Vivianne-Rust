//! Part of `sleep.rs`.

use super::{
    ARCHIVE_CONFIDENCE, ARCHIVE_UNUSED_MS, DUPLICATE_SIMILARITY, Edge, EdgeKind, HashSet,
    MAX_DEDUPE_SCAN, MemoryEntry, now_ms, store,
};

/// Pairs of live facts that say the same thing: (kept, closed) by id.
pub(crate) fn duplicates(
    facts: &[(MemoryEntry, Vec<f32>)],
    threshold: f32,
) -> Vec<(String, String)> {
    let mut closed: HashSet<usize> = HashSet::new();
    let mut out = Vec::new();
    for i in 0..facts.len() {
        if closed.contains(&i) {
            continue;
        }
        for j in (i + 1)..facts.len() {
            if closed.contains(&j)
                || facts[i].0.kind != facts[j].0.kind
                || facts[i].1.len() != facts[j].1.len()
            {
                continue;
            }
            let sim: f32 = facts[i].1.iter().zip(&facts[j].1).map(|(a, b)| a * b).sum();
            if sim < threshold {
                continue;
            }
            // Keep the one most recently confirmed (written or recalled).
            let seen = |e: &MemoryEntry| e.created_at.max(e.last_accessed_at);
            let (keep, drop) = if seen(&facts[j].0) >= seen(&facts[i].0) {
                (j, i)
            } else {
                (i, j)
            };
            closed.insert(drop);
            out.push((facts[keep].0.id.clone(), facts[drop].0.id.clone()));
            if drop == i {
                break;
            }
        }
    }
    out
}

pub(super) async fn dedupe(root: &str) -> usize {
    let model = vivianne_ai::ai::embedding::embedding_model();
    let Ok(live) = store::live_entries(root, model).await else {
        return 0;
    };
    let mut facts: Vec<(MemoryEntry, Vec<f32>)> = live
        .into_iter()
        // Session notes are raw material, not facts to fold.
        .filter(|(e, _)| e.kind != "auto")
        .filter_map(|(e, v)| v.map(|v| (e, normalised(v))))
        .collect();
    if facts.len() > MAX_DEDUPE_SCAN {
        facts.drain(..facts.len() - MAX_DEDUPE_SCAN);
    }
    let now = now_ms();
    let mut merged = 0;
    for (keep, drop) in duplicates(&facts, DUPLICATE_SIMILARITY) {
        if store::invalidate_entry(root, &drop, now).await.is_ok() {
            let _ = store::insert_edge(
                root,
                &Edge {
                    source: keep.clone(),
                    target: drop,
                    kind: EdgeKind::Supersedes,
                    created_at: now,
                },
            )
            .await;
            let _ = store::touch_entry(root, &keep).await;
            merged += 1;
        }
    }
    merged
}

pub(super) fn normalised(mut v: Vec<f32>) -> Vec<f32> {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        v.iter_mut().for_each(|x| *x /= n);
    }
    v
}

/// Whether a fact has faded enough to archive at `now`.
pub(crate) fn should_archive(e: &MemoryEntry, now: u64) -> bool {
    if matches!(e.kind.as_str(), "correction" | "instruction" | "fact") {
        return false;
    }
    if now.saturating_sub(e.created_at.max(e.last_accessed_at)) < ARCHIVE_UNUSED_MS {
        return false;
    }
    let half_life = crate::category_half_life_days(&e.kind);
    let conf = crate::effective_confidence_at(
        e.confidence,
        e.created_at,
        e.last_accessed_at,
        e.access_count,
        half_life,
        now,
    );
    conf < ARCHIVE_CONFIDENCE
}

pub(super) async fn archive_unused(root: &str) -> usize {
    let Ok(live) = store::live_entries(root, "").await else {
        return 0;
    };
    let now = now_ms();
    let mut archived = 0;
    for (e, _) in live {
        if should_archive(&e, now) && store::archive_entry(root, &e.id, now).await.is_ok() {
            archived += 1;
        }
    }
    archived
}
