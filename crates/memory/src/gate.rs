//! Part of `lib.rs`.

use super::now_ms;

// ── Dynamic two-threshold gate ────────────────────────────────────────────
// Ported from jcode's score-relative gating (see deep-dive §3c). Instead of a
// fixed top-K, the gate keeps candidates while their similarity score stays
// within striking distance of the best match AND doesn't drop too steeply
// from one kept candidate to the next. Pure heuristic, zero LLM cost, cuts
// ~55% of injected tokens and improves precision ~56%.

/// Candidate must score at least this fraction of the top candidate's
/// similarity to be kept. A floor of 0.90 means the 2nd candidate needs
/// >= 90% of the best score.
pub(super) const GATE_REL_FLOOR: f32 = 0.90;

/// The gate's relative floor when recall ran BM25-only (no embedding key and
/// no local model): lexical ranking is coarser, so a synonym-phrased match
/// often sits well below the top keyword hit without being irrelevant. At a
/// 0.90 floor the too-strict calibrated cut turned into ~15% of relevant
/// turns returning nothing at all for such setups — the floor relaxes so
/// BM25 determinations of "best match" aren't discarded over score spread.
pub(super) const GATE_REL_FLOOR_BM25_ONLY: f32 = 0.75;

/// Candidate must score at least this fraction of the PREVIOUSLY KEPT
/// candidate. Catches score-distribution cliffs — as soon as a score drops
/// more than 5% from the prior kept entry, the tail is cut.
pub(super) const GATE_DROP_RATIO: f32 = 0.95;

/// Absolute cosine floor: if even the top candidate scores below this,
/// inject nothing. Provides a zero-cost "empty-gold" signal for the no-LLM
/// path — catches ~15% of empty-gold turns at 0.25, ~40% at 0.50 (at the
/// cost of ~15% false-negative rate on relevant turns).
pub(super) const GATE_ABS_FLOOR: f32 = 0.25;

/// Score-relative dynamic gate: walk pre-ranked candidates in descending
/// similarity order and keep entries as long as both the relative-floor and
/// drop-ratio conditions hold. The first candidate that fails either check
/// cuts the entire tail. Always keeps at least the top candidate (which
/// has already passed GATE_ABS_FLOOR by the time this is called).
///
/// The floor is a parameter so the BM25-only ranking (whose scores are
/// relative to far less comparable lexical evidence) can run the same logic
/// with a relaxed calibration instead of duplicating the walk.
pub fn dynamic_gate_select_with<T>(
    candidates: Vec<(T, f32)>,
    max_k: usize,
    rel_floor: f32,
) -> Vec<(T, f32)> {
    if candidates.is_empty() {
        return Vec::new();
    }
    let top = candidates[0].1.max(f32::MIN_POSITIVE);
    let mut prev = top;
    let mut out = Vec::new();
    for (entry, sim) in candidates.into_iter().take(max_k) {
        if !out.is_empty() && (sim < top * rel_floor || sim < prev * GATE_DROP_RATIO) {
            break;
        }
        prev = sim;
        out.push((entry, sim));
    }
    out
}

/// The gate at its default embedding-calibrated floor.
pub fn dynamic_gate_select<T>(candidates: Vec<(T, f32)>, max_k: usize) -> Vec<(T, f32)> {
    dynamic_gate_select_with(candidates, max_k, GATE_REL_FLOOR)
}

/// Return the absolute-score floor used by the gate — exposed so the
/// benchmark harness can measure the tradeoff without hardcoding the
/// constant.
pub fn gate_abs_floor() -> f32 {
    GATE_ABS_FLOOR
}
pub fn gate_rel_floor() -> f32 {
    GATE_REL_FLOOR
}
pub fn gate_drop_ratio() -> f32 {
    GATE_DROP_RATIO
}

// ── Confidence decay with category half-lives ─────────────────────────────
// Each memory has a confidence score [0, 1] that decays exponentially over
// time. The half-life depends on the memory category — corrections are
// permanent (365d), codebase facts go stale faster (30d). An access boost
// (logarithmic) rewards frequently-consulted memories. The effective
// confidence multiplies into the similarity score during ranking, so old
// or irrelevant memories naturally sink without explicit deletion.
//
// Ported from jcode's confidence-decay design (§3f) with the same category
// half-lives and access-boost formula.

/// Category half-lives in days. Each category has a different decay rate
/// reflecting how quickly facts of that type tend to become stale.
/// Correction: 365 days — user corrections are permanently valuable.
/// Preference: 90 days — preferences evolve slowly.
/// Fact: 30 days — codebase facts can change fast.
/// Episodic: 60 days — project events have moderate shelf life.
/// Instruction: 180 days — standing directives should stick.
/// Auto (turn summaries): 45 days — raw turn notes decay faster than
///   distilled L1 extraction facts.
/// Persona: 90 days — user traits shift slowly.
pub fn category_half_life_days(kind: &str) -> f64 {
    match kind {
        "correction" => 365.0,
        "preference" => 90.0,
        "persona" => 90.0,
        "episodic" => 60.0,
        "entity" => 60.0,
        "instruction" => 180.0,
        "auto" => 45.0,
        "episode" => 120.0,
        "observation" => 120.0,
        "page" => 120.0,
        _ => 45.0, // "fact" and unknown kinds default to 45 days
    }
}

/// Compute the effective confidence of a memory entry, combining:
/// - Base confidence (stored, starts at 1.0)
/// - Exponential time decay: `exp(-age_days / half_life * ln(2))`
/// - Logarithmic access boost: `1.0 + 0.1 * ln(access_count + 1)`
/// The result is clamped to [0, 1].
pub fn effective_confidence(
    confidence: f32,
    created_at_ms: u64,
    last_accessed_at_ms: u64,
    access_count: u32,
    half_life_days: f64,
) -> f32 {
    effective_confidence_at(
        confidence,
        created_at_ms,
        last_accessed_at_ms,
        access_count,
        half_life_days,
        now_ms(),
    )
}

/// `effective_confidence` as of `now_ms`.
pub fn effective_confidence_at(
    confidence: f32,
    created_at_ms: u64,
    last_accessed_at_ms: u64,
    access_count: u32,
    half_life_days: f64,
    now_ms: u64,
) -> f32 {
    // Use last_accessed_at for age if available (resets decay on each access),
    // otherwise created_at. Using access-time-based age means refreshing a
    // memory keeps it from decaying further — the "use it or lose it" dynamic.
    let reference = last_accessed_at_ms.max(created_at_ms);
    let age_ms = now_ms.saturating_sub(reference);
    let age_days = age_ms as f64 / 86_400_000.0;
    let decay = (-age_days / half_life_days * 0.693_f64).exp() as f32;
    let access_boost = 1.0 + 0.1 * (access_count as f32 + 1.0).ln();
    (confidence * decay * access_boost).min(1.0).max(0.01)
}
