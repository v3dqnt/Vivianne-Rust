//! The models that may act as an advisor (docs/plans/advisor.md). A fixed table of exact ids, written by a person
//! and reviewed like code. Nothing infers a model's strength from its name, and a model not listed here is never
//! offered, whatever else is plugged in.

/// One model that may advise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advisor {
    /// The provider's id, as the settings spell it.
    pub provider: &'static str,
    /// The model's exact id on that provider.
    pub model: &'static str,
    /// What the person sees in the picker.
    pub label: &'static str,
}

/// Every advisor Vivianne offers, in the order the picker shows them. To be confirmed by the owner before release.
pub const ADVISORS: &[Advisor] = &[
    Advisor {
        provider: "anthropic",
        model: "claude-opus-5-5",
        label: "Claude Opus 5.5",
    },
    Advisor {
        provider: "anthropic",
        model: "claude-fable-5-2",
        label: "Claude Fable 5.2",
    },
    Advisor {
        provider: "openai",
        model: "gpt-5.5-pro",
        label: "GPT-5.5 Pro",
    },
];

/// The entry for exactly this provider and model, if it may advise.
#[must_use]
pub fn find(provider: &str, model: &str) -> Option<&'static Advisor> {
    ADVISORS
        .iter()
        .find(|a| a.provider == provider && a.model == model)
}

/// The entries the person has a key for, given the providers that have one.
#[must_use]
pub fn eligible(keyed: &[&str]) -> Vec<&'static Advisor> {
    ADVISORS
        .iter()
        .filter(|a| keyed.contains(&a.provider))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_not_empty_and_has_no_repeats() {
        assert!(!ADVISORS.is_empty());
        for (i, a) in ADVISORS.iter().enumerate() {
            assert!(!a.provider.is_empty() && !a.model.is_empty() && !a.label.is_empty());
            assert!(
                ADVISORS[i + 1..]
                    .iter()
                    .all(|b| (a.provider, a.model) != (b.provider, b.model)),
                "{} {} is listed twice",
                a.provider,
                a.model
            );
        }
    }

    #[test]
    fn only_an_exact_entry_is_found_and_names_are_never_guessed() {
        let first = ADVISORS[0];
        assert_eq!(find(first.provider, first.model), Some(&first));
        assert!(find(first.provider, "claude-opus-5-5-lite").is_none());
        assert!(find("unknown", first.model).is_none());
        assert!(find(first.provider, &first.model.to_uppercase()).is_none());
    }

    #[test]
    fn a_person_sees_only_entries_they_have_a_key_for() {
        assert!(eligible(&[]).is_empty());
        let only = eligible(&["openai"]);
        assert!(!only.is_empty() && only.iter().all(|a| a.provider == "openai"));
    }
}
