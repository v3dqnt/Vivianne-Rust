//! The harness as one value: every number the agent loop works by, grouped by the mechanism it belongs to and the
//! point in the loop (the seam) where that mechanism acts. A run is stamped with the version of the value it used, so
//! a score can always be traced to the harness that earned it. The plan is `docs/plans/harness-evolution.md`.
//!
//! Phase 0 holds today's numbers and nothing changes them. Permissions, approvals, the sandbox, secrets and limits
//! are not part of the harness and never will be: this crate has no way to reach them.

pub mod archive;
pub mod audit;
pub mod score;
pub mod suite;

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// A point in the agent loop where mechanisms act.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seam {
    /// While the context for a model call is built.
    BeforeTurn,
    /// When a tool call arrives from the model, before it runs.
    RepairCall,
    /// When a tool's result comes back.
    AfterTool,
    /// When the conversation is condensed to make room.
    Compact,
    /// When the model says it is done.
    StopGate,
    /// After the run has ended.
    AfterRun,
}

/// A mechanism the harness has: its name, where it acts, and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mechanism {
    pub id: &'static str,
    pub seam: Seam,
    pub does: &'static str,
}

/// Every mechanism with numbers in [`Harness`], one per field.
pub const MECHANISMS: [Mechanism; 4] = [
    Mechanism {
        id: "repeats",
        seam: Seam::AfterTool,
        does: "Reminds a model that makes the same call again and again",
    },
    Mechanism {
        id: "attempts",
        seam: Seam::AfterTool,
        does: "Shows the record of earlier failures when a call fails again",
    },
    Mechanism {
        id: "masking",
        seam: Seam::BeforeTurn,
        does: "Replaces large old tool results with a short note",
    },
    Mechanism {
        id: "compaction",
        seam: Seam::Compact,
        does: "Condenses the older part of the conversation when the window fills",
    },
];

/// Consecutive identical calls that draw a reminder: the first gently, the later ones in detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repeats {
    pub thresholds: [usize; 3],
}

/// Failures of one call before the model is shown the record of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempts {
    pub show_after: usize,
}

/// Which old tool results are replaced with a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Masking {
    /// The newest results, kept as they are.
    pub keep_recent: usize,
    /// Results shorter than this are kept.
    pub min_chars: usize,
    /// Results are replaced only once this much could go, so the prompt cache is broken rarely.
    pub batch_chars: usize,
}

/// When the conversation is condensed, and how much of it stays word for word.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Compaction {
    /// Share of the window that, once filled, starts a condensing.
    pub threshold: f32,
    /// Share of the window kept word for word.
    pub keep: f32,
    /// Newest messages always kept word for word.
    pub min_messages: usize,
}

/// Mending of what the model gets slightly wrong. Off until a candidate with it has beaten the harness without it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Repair {
    /// Mend a tool call whose arguments are not valid JSON only because of leaked closing tags or missing closers.
    pub tool_call_json: bool,
}

/// What to do when the model stops while its work is plainly unfinished. Off (0) until proven.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StopGate {
    /// How many times a stop is answered with a reminder instead of ending the run: when files were changed and nothing
    /// was run or read afterwards to check them.
    pub max_nudges: u32,
}

/// Every number the agent loop works by. A file naming only some of them is read as those over today's.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Harness {
    pub repeats: Repeats,
    pub attempts: Attempts,
    pub masking: Masking,
    pub compaction: Compaction,
    /// Left out of the version while off, so a harness without these mechanisms keeps the version it always had.
    #[serde(skip_serializing_if = "is_default")]
    pub repair: Repair,
    #[serde(skip_serializing_if = "is_default")]
    pub stop_gate: StopGate,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl Default for Harness {
    /// The numbers the loop has always used.
    fn default() -> Self {
        Self {
            repeats: Repeats {
                thresholds: [3, 5, 8],
            },
            attempts: Attempts { show_after: 2 },
            masking: Masking {
                keep_recent: 10,
                min_chars: 1_200,
                batch_chars: 80_000,
            },
            compaction: Compaction {
                threshold: 0.8,
                keep: 0.2,
                min_messages: 6,
            },
            repair: Repair::default(),
            stop_gate: StopGate::default(),
        }
    }
}

impl Harness {
    /// A short id for this exact set of numbers: equal harnesses have equal versions. FNV-1a over the JSON form, so it
    /// is the same on every machine and every build.
    #[must_use]
    pub fn version(&self) -> u64 {
        let text = serde_json::to_string(self).unwrap_or_default();
        text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }
}

impl Harness {
    /// A harness from the JSON of a candidate or a profile. Only the numbers it names differ from today's; one it
    /// spells wrongly is an error, not ignored, because a run scored under the wrong harness is worse than no run.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut base = serde_json::to_value(Self::default()).map_err(|e| e.to_string())?;
        // Serialization leaves out mechanisms that are off, so they are put back for the overlay to find.
        base["repair"] = serde_json::to_value(Repair::default()).map_err(|e| e.to_string())?;
        base["stop_gate"] = serde_json::to_value(StopGate::default()).map_err(|e| e.to_string())?;
        merge(&mut base, &value, "")?;
        serde_json::from_value(base).map_err(|e| e.to_string())
    }
}

/// Lays `over` on `base`, group by group, refusing a name `base` does not have.
fn merge(base: &mut serde_json::Value, over: &serde_json::Value, at: &str) -> Result<(), String> {
    let (Some(base_map), Some(over_map)) = (base.as_object_mut(), over.as_object()) else {
        *base = over.clone();
        return Ok(());
    };
    for (name, value) in over_map {
        let here = if at.is_empty() {
            name.clone()
        } else {
            format!("{at}.{name}")
        };
        let slot = base_map
            .get_mut(name)
            .ok_or_else(|| format!("no harness number named {here}"))?;
        merge(slot, value, &here)?;
    }
    Ok(())
}

static CURRENT: OnceLock<Harness> = OnceLock::new();

/// Makes `harness` the one the agent loop runs with. Only the first call counts, and only before anything has read
/// [`harness`]: a run that changed harness halfway would be scored under neither.
pub fn install(harness: Harness) -> Result<(), String> {
    CURRENT
        .set(harness)
        .map_err(|_| "the harness was already in use".to_owned())
}

/// The harness the agent loop runs with: the one installed at start, else today's.
#[must_use]
pub fn harness() -> &'static Harness {
    CURRENT.get_or_init(Harness::default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_follows_the_numbers_and_nothing_else() {
        let today = Harness::default();
        assert_eq!(today.version(), Harness::default().version());
        let mut other = today;
        other.attempts.show_after = 3;
        assert_ne!(today.version(), other.version());
    }

    #[test]
    fn the_version_does_not_drift_between_builds() {
        // A run's stamp has to mean the same harness later. This changes only when a default number changes, and then
        // on purpose.
        assert_eq!(format!("{:016x}", Harness::default().version()), PINNED);
    }

    const PINNED: &str = "3179fc0795e0030e";

    #[test]
    fn mechanisms_that_are_off_leave_the_version_alone() {
        let mut on = Harness::default();
        on.stop_gate.max_nudges = 2;
        assert_ne!(on.version(), Harness::default().version());
        on.stop_gate.max_nudges = 0;
        assert_eq!(on.version(), Harness::default().version());
    }

    #[test]
    fn a_candidate_names_only_what_it_changes_and_a_misspelling_is_refused() {
        let candidate =
            Harness::from_json(r#"{"stop_gate":{"max_nudges":2},"masking":{"keep_recent":6}}"#)
                .expect("reads");
        assert_eq!(
            (
                candidate.stop_gate.max_nudges,
                candidate.masking.keep_recent
            ),
            (2, 6)
        );
        assert_eq!(
            candidate.masking.min_chars,
            Harness::default().masking.min_chars
        );
        assert_eq!(Harness::from_json("{}").expect("reads"), Harness::default());
        assert!(Harness::from_json(r#"{"masking":{"keep_recnt":6}}"#).is_err());
        assert!(Harness::from_json(r#"{"stopgate":{}}"#).is_err());
    }

    #[test]
    fn every_mechanism_has_its_numbers() {
        let fields = serde_json::to_value(Harness::default()).expect("serializes");
        for mechanism in MECHANISMS {
            assert!(
                fields.get(mechanism.id).is_some(),
                "{} has no numbers",
                mechanism.id
            );
        }
    }
}
