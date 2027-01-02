//! The archive of candidate harnesses: which ones may be built on next, and which versions were already evaluated.
//!
//! Parent selection keeps the Pareto front per task (as in GEPA: a candidate survives if it is best on some task) and
//! then weights the choice by a child-count penalty (as in the Darwin Gödel Machine: a parent with few children is
//! tried more often).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// One candidate harness in the archive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The id of this candidate.
    pub id: String,
    /// The id of the candidate it was built from; `None` for a root.
    pub parent: Option<String>,
    /// Mean score per task id, valid trials only.
    pub scores: BTreeMap<String, f64>,
}

/// Scale of the selection weights: a parent's weight is this divided by one plus its number of children.
const WEIGHT_SCALE: u64 = 1_000_000;

/// True when `b` dominates `a`: over the tasks both scored, `b` is at least as good on every one and better on one.
/// With no task in common, neither dominates.
fn dominates(b: &Entry, a: &Entry) -> bool {
    let mut shared = false;
    let mut strictly_better = false;
    for (task, a_score) in &a.scores {
        if let Some(b_score) = b.scores.get(task) {
            shared = true;
            if b_score < a_score {
                return false;
            }
            if b_score > a_score {
                strictly_better = true;
            }
        }
    }
    shared && strictly_better
}

/// The entries that no other entry dominates, in their input order (see [`Entry::scores`] for what is compared).
#[must_use]
pub fn pareto_front(entries: &[Entry]) -> Vec<&Entry> {
    entries
        .iter()
        .filter(|a| !entries.iter().any(|b| dominates(b, a)))
        .collect()
}

/// One splitmix64 step: maps `seed` to a well-mixed `u64`.
fn splitmix64(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// How many entries name `id` as their parent.
fn children(entries: &[Entry], id: &str) -> u64 {
    let count = entries
        .iter()
        .filter(|e| e.parent.as_deref() == Some(id))
        .count();
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// The next parent. It is drawn from the Pareto front with weight `1 / (1 + children)`, so a parent with few children
/// is picked more often, and the draw is deterministic for a given `seed`. `None` when `entries` is empty.
#[must_use]
pub fn pick_parent(entries: &[Entry], seed: u64) -> Option<&Entry> {
    let front = pareto_front(entries);
    // Dominance is not transitive over partly shared tasks, so a front can be empty; then every entry is a candidate.
    let pool: Vec<&Entry> = if front.is_empty() {
        entries.iter().collect()
    } else {
        front
    };
    // Integer weights: the scale is divided, never multiplied, so the weights stay exact and deterministic.
    let weighted: Vec<(&Entry, u64)> = pool
        .iter()
        .map(|e| {
            let kids = children(entries, &e.id).saturating_add(1);
            (*e, (WEIGHT_SCALE / kids).max(1))
        })
        .collect();
    let total: u64 = weighted.iter().map(|&(_, w)| w).sum();
    if total == 0 {
        return None;
    }
    let mut ticket = splitmix64(seed) % total;
    for &(entry, weight) in &weighted {
        if ticket < weight {
            return Some(entry);
        }
        ticket -= weight;
    }
    weighted.last().map(|&(entry, _)| entry)
}

/// True when a candidate whose harness version is `version` was already evaluated: `seen` holds the earlier versions.
#[must_use]
pub fn is_repeat(version: u64, seen: &[u64]) -> bool {
    seen.contains(&version)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, parent: Option<&str>, scores: &[(&str, f64)]) -> Entry {
        Entry {
            id: id.to_owned(),
            parent: parent.map(str::to_owned),
            scores: scores
                .iter()
                .map(|(task, score)| ((*task).to_owned(), *score))
                .collect(),
        }
    }

    fn ids(front: &[&Entry]) -> Vec<String> {
        front.iter().map(|e| e.id.clone()).collect()
    }

    /// Two entries that trade wins, and three children of `p1` that both parents dominate.
    fn explored_and_fresh() -> Vec<Entry> {
        vec![
            entry("p1", None, &[("t1", 1.0), ("t2", 0.0)]),
            entry("p2", None, &[("t1", 0.0), ("t2", 1.0)]),
            entry("c1", Some("p1"), &[("t1", 0.0), ("t2", 0.0)]),
            entry("c2", Some("p1"), &[("t1", 0.0), ("t2", 0.0)]),
            entry("c3", Some("p1"), &[("t1", 0.0), ("t2", 0.0)]),
        ]
    }

    #[test]
    fn dominance_uses_only_the_tasks_both_scored() {
        // a has a task t2 that b never scored, so only t1 counts: b is better on t1 and never worse.
        let all = vec![
            entry("a", None, &[("t1", 1.0), ("t2", 9.0)]),
            entry("b", None, &[("t1", 2.0), ("t3", 0.0)]),
        ];
        assert_eq!(ids(&pareto_front(&all)), ["b"]);
    }

    #[test]
    fn ties_and_trade_offs_keep_both() {
        let tie = vec![
            entry("a", None, &[("t1", 1.0)]),
            entry("b", None, &[("t1", 1.0)]),
        ];
        assert_eq!(ids(&pareto_front(&tie)), ["a", "b"]);
        let trade = vec![
            entry("a", None, &[("t1", 2.0), ("t2", 0.0)]),
            entry("b", None, &[("t1", 0.0), ("t2", 2.0)]),
        ];
        assert_eq!(ids(&pareto_front(&trade)), ["a", "b"]);
    }

    #[test]
    fn no_shared_task_means_neither_dominates() {
        let all = vec![
            entry("a", None, &[("t1", 1.0)]),
            entry("b", None, &[("t2", 9.0)]),
        ];
        assert_eq!(ids(&pareto_front(&all)), ["a", "b"]);
    }

    #[test]
    fn a_less_explored_parent_is_picked_more_often() {
        let all = explored_and_fresh();
        assert_eq!(ids(&pareto_front(&all)), ["p1", "p2"]);
        let (mut p1, mut p2) = (0_usize, 0_usize);
        for seed in 0..1000 {
            match pick_parent(&all, seed).map(|e| e.id.as_str()) {
                Some("p1") => p1 += 1,
                Some("p2") => p2 += 1,
                _ => {}
            }
        }
        assert_eq!(p1 + p2, 1000);
        // Weights are 1/4 for p1 (three children) and 1 for p2: p2 should win about four times in five.
        assert!(p2 > 2 * p1, "p1 {p1}, p2 {p2}");
    }

    #[test]
    fn the_same_seed_gives_the_same_parent() {
        let all = explored_and_fresh();
        for seed in [0, 7, 42, u64::MAX] {
            assert_eq!(
                pick_parent(&all, seed).map(|e| e.id.as_str()),
                pick_parent(&all, seed).map(|e| e.id.as_str()),
            );
        }
    }

    #[test]
    fn empty_input_has_no_front_and_no_parent() {
        assert!(pareto_front(&[]).is_empty());
        assert!(pick_parent(&[], 1).is_none());
    }

    #[test]
    fn repeats_are_recognised() {
        assert!(is_repeat(3, &[1, 2, 3]));
        assert!(!is_repeat(4, &[1, 2, 3]));
        assert!(!is_repeat(1, &[]));
    }
}
