//! The scorecard: what a trial earned, how trials add up to a run's raw numbers, the score those numbers give under
//! the current weights, the noise of a run, and whether a candidate beats the current best.
//!
//! The rules come from the paper behind `docs/plans/harness-evolution.md`: optimize the dense criterion rate, fold in
//! the sparse all-pass rate as a bonus, charge for tokens; average three trials; never count a trial that failed for
//! infrastructure; and always recompute both sides' scores from their raw numbers under the same weights, never trust
//! a score stored earlier.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// What one trial of one task earned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    /// The check ran: how many of its criteria passed, out of how many, and the tokens the run spent.
    Scored {
        passed: u32,
        total: u32,
        tokens: u64,
    },
    /// The trial says nothing about the harness: the provider failed, the run could not be saved, the check could not
    /// start. It leaves both sides' averages.
    Invalid { reason: String },
}

/// One trial of one task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trial {
    pub task: String,
    /// 0 for the first trial of a task, 1 for the second, and so on.
    pub index: u32,
    pub outcome: Outcome,
}

/// The raw numbers of a run, from which every score is recomputed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Raw {
    /// Criteria passed over criteria checked, across every valid trial.
    pub criterion_rate: f64,
    /// Share of valid trials in which every criterion passed.
    pub all_pass_rate: f64,
    /// Mean tokens a valid trial spent.
    pub tokens_per_trial: f64,
    pub valid: u32,
    pub invalid: u32,
}

/// What the score charges and rewards. Settings: the loop never changes them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Weights {
    pub all_pass: f64,
    /// Taken off per million tokens a trial spends.
    pub per_million_tokens: f64,
}

impl Default for Weights {
    /// The paper's final weights.
    fn default() -> Self {
        Self {
            all_pass: 0.5,
            per_million_tokens: 0.005,
        }
    }
}

impl Raw {
    /// Adds up trials. Only the tasks in `only` count, when it is given, so two runs can be compared on the tasks both
    /// have valid trials for.
    #[must_use]
    pub fn of(trials: &[Trial], only: Option<&[String]>) -> Self {
        let (mut passed, mut total, mut all, mut tokens, mut valid, mut invalid) =
            (0u64, 0u64, 0u32, 0u64, 0u32, 0u32);
        for trial in trials {
            if only.is_some_and(|tasks| !tasks.contains(&trial.task)) {
                continue;
            }
            match &trial.outcome {
                Outcome::Scored {
                    passed: p,
                    total: t,
                    tokens: k,
                } => {
                    valid += 1;
                    passed += u64::from(*p);
                    total += u64::from(*t);
                    tokens += k;
                    if p == t && *t > 0 {
                        all += 1;
                    }
                }
                Outcome::Invalid { .. } => invalid += 1,
            }
        }
        Self {
            criterion_rate: ratio(float(passed), float(total)),
            all_pass_rate: ratio(f64::from(all), f64::from(valid)),
            tokens_per_trial: ratio(float(tokens), f64::from(valid)),
            valid,
            invalid,
        }
    }

    /// The score under `weights`, on a 0 to 1 scale.
    #[must_use]
    pub fn score(&self, weights: Weights) -> f64 {
        self.criterion_rate + weights.all_pass * self.all_pass_rate
            - weights.per_million_tokens * self.tokens_per_trial / 1_000_000.0
    }
}

/// A count as a float. Counts of criteria, trials and tokens stay far below 2^52, where f64 stops being exact.
#[allow(clippy::cast_precision_loss, reason = "counts stay far below 2^52")]
fn float(count: u64) -> f64 {
    count as f64
}

fn ratio(part: f64, whole: f64) -> f64 {
    if whole > 0.0 { part / whole } else { 0.0 }
}

/// The tasks with at least one valid trial.
#[must_use]
pub fn scored_tasks(trials: &[Trial]) -> Vec<String> {
    let mut tasks: Vec<String> = trials
        .iter()
        .filter(|t| matches!(t.outcome, Outcome::Scored { .. }))
        .map(|t| t.task.clone())
        .collect();
    tasks.sort();
    tasks.dedup();
    tasks
}

/// How much a run's averaged criterion rate would move from luck alone: the spread of the single passes (each trial
/// index taken as one pass over the tasks), divided by the square root of the number of passes. `None` with fewer
/// than two passes.
#[must_use]
pub fn noise(trials: &[Trial]) -> Option<f64> {
    let mut passes: BTreeMap<u32, Vec<Trial>> = BTreeMap::new();
    for trial in trials {
        passes.entry(trial.index).or_default().push(trial.clone());
    }
    let rates: Vec<f64> = passes
        .values()
        .map(|pass| Raw::of(pass, None))
        .filter(|raw| raw.valid > 0)
        .map(|raw| raw.criterion_rate)
        .collect();
    if rates.len() < 2 {
        return None;
    }
    let n = float(rates.len() as u64);
    let mean = rates.iter().sum::<f64>() / n;
    let spread = (rates.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    Some(spread / n.sqrt())
}

/// The standard error of the mean of `values`; zero for fewer than two.
fn standard_error(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let n = float(values.len() as u64);
    let mean = values.iter().sum::<f64>() / n;
    let spread = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    spread / n.sqrt()
}

/// A comparison of a candidate with the current best, both recomputed from their trials on the tasks both scored.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub candidate: f64,
    pub incumbent: f64,
    pub margin: f64,
    /// The standard error of the candidate's gain, from how much the gain differs from task to task. Zero when fewer
    /// than two tasks were shared, where it cannot be told.
    #[serde(default)]
    pub error: f64,
    pub promote: bool,
}

/// Whether `candidate` beats `incumbent` by more than `margin` (a share, 0.01 is one point) and by more than twice the
/// standard error of its per-task gains: a gain carried by one or two tasks, which a model's own variation between
/// trials can produce, is not a win. Scores are recomputed here from the trials under `weights`, on the tasks both
/// runs have valid trials for: a stored score is never used.
#[must_use]
pub fn compare(candidate: &[Trial], incumbent: &[Trial], weights: Weights, margin: f64) -> Verdict {
    let theirs = scored_tasks(incumbent);
    let shared: Vec<String> = scored_tasks(candidate)
        .into_iter()
        .filter(|task| theirs.contains(task))
        .collect();
    let gains: Vec<f64> = shared
        .iter()
        .map(|task| {
            let only = std::slice::from_ref(task);
            Raw::of(candidate, Some(only)).score(weights)
                - Raw::of(incumbent, Some(only)).score(weights)
        })
        .collect();
    let error = standard_error(&gains);
    let candidate = Raw::of(candidate, Some(&shared)).score(weights);
    let incumbent = Raw::of(incumbent, Some(&shared)).score(weights);
    let gain = candidate - incumbent;
    Verdict {
        candidate,
        incumbent,
        margin,
        error,
        promote: !shared.is_empty() && gain >= margin && gain >= 2.0 * error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scored(task: &str, index: u32, passed: u32, total: u32, tokens: u64) -> Trial {
        Trial {
            task: task.to_owned(),
            index,
            outcome: Outcome::Scored {
                passed,
                total,
                tokens,
            },
        }
    }

    fn invalid(task: &str, index: u32) -> Trial {
        Trial {
            task: task.to_owned(),
            index,
            outcome: Outcome::Invalid {
                reason: "provider".to_owned(),
            },
        }
    }

    #[test]
    fn an_infrastructure_failure_is_not_a_zero() {
        let trials = [scored("a", 0, 4, 4, 0), invalid("a", 1)];
        let raw = Raw::of(&trials, None);
        assert!((raw.criterion_rate - 1.0).abs() < 1e-9);
        assert!((raw.all_pass_rate - 1.0).abs() < 1e-9);
        assert_eq!((raw.valid, raw.invalid), (1, 1));
    }

    #[test]
    fn the_score_rewards_all_pass_and_charges_tokens() {
        let trials = [scored("a", 0, 2, 2, 2_000_000), scored("b", 0, 1, 2, 0)];
        let raw = Raw::of(&trials, None);
        // 3 of 4 criteria, 1 of 2 trials all-pass, a million tokens per trial on average.
        let expected = 0.75 + 0.5 * 0.5 - 0.005;
        assert!((raw.score(Weights::default()) - expected).abs() < 1e-9);
    }

    #[test]
    fn a_candidate_must_clear_the_margin_on_the_tasks_both_scored() {
        let best = [scored("a", 0, 6, 10, 0), scored("b", 0, 5, 10, 0)];
        // Better on "a" by a tenth, and "b" did not count (invalid), so the two are compared on "a" alone.
        let close = [scored("a", 0, 7, 10, 0), invalid("b", 0)];
        let verdict = compare(&close, &best, Weights::default(), 0.2);
        assert!(!verdict.promote);
        // Compared on "a" alone: 0.7 against 0.6, under the margin of 0.2.
        assert!((verdict.candidate - 0.7).abs() < 1e-9 && (verdict.incumbent - 0.6).abs() < 1e-9);
        let clear = [scored("a", 0, 10, 10, 0), scored("b", 0, 9, 10, 0)];
        assert!(compare(&clear, &best, Weights::default(), 0.01).promote);
    }

    #[test]
    fn a_gain_carried_by_two_tasks_out_of_many_is_not_a_win() {
        let mut best = Vec::new();
        let mut cand = Vec::new();
        for i in 0..30 {
            let id = format!("t{i}");
            best.push(scored(&id, 0, if i < 2 { 5 } else { 7 }, 7, 0));
            cand.push(scored(&id, 0, 7, 7, 0));
        }
        let verdict = compare(&cand, &best, Weights::default(), 0.01);
        assert!(verdict.candidate - verdict.incumbent >= 0.01);
        assert!(verdict.error > 0.0 && !verdict.promote);
        // The same gain on every task is a win.
        let steady: Vec<Trial> = (0..30)
            .map(|i| scored(&format!("t{i}"), 0, 7, 7, 0))
            .collect();
        let worse: Vec<Trial> = (0..30)
            .map(|i| scored(&format!("t{i}"), 0, 6, 7, 0))
            .collect();
        assert!(compare(&steady, &worse, Weights::default(), 0.01).promote);
    }

    #[test]
    fn the_weights_in_force_decide_not_the_ones_a_run_was_scored_under() {
        // Cheaper but slightly worse: it wins only while tokens cost a lot.
        let lean = [scored("a", 0, 9, 10, 0)];
        let heavy = [scored("a", 0, 10, 10, 10_000_000)];
        let costly = Weights {
            all_pass: 0.0,
            per_million_tokens: 0.05,
        };
        let cheap = Weights {
            all_pass: 0.0,
            per_million_tokens: 0.001,
        };
        assert!(compare(&lean, &heavy, costly, 0.01).promote);
        assert!(!compare(&lean, &heavy, cheap, 0.01).promote);
    }

    #[test]
    fn noise_is_the_spread_of_single_passes_over_the_root_of_their_count() {
        let trials = [
            scored("a", 0, 7, 10, 0),
            scored("a", 1, 8, 10, 0),
            scored("a", 2, 9, 10, 0),
        ];
        // Passes at 0.7, 0.8, 0.9: spread 0.1, over the root of 3.
        let noise = noise(&trials).expect("three passes");
        assert!((noise - 0.1 / 3f64.sqrt()).abs() < 1e-9);
        assert_eq!(super::noise(&trials[..1]), None);
    }
}
