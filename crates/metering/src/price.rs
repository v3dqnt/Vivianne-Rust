//! What a model call costs. Prices are dated versions, so a price change never rewrites a past charge, and a model
//! with no price is a model nobody may call: the table is the allowlist.

use serde::{Deserialize, Serialize};

use crate::money::Money;

/// Paise per million tokens. Integers, so a cost is exact (see `money`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    pub input: u64,
    /// Input the provider served from its cache; usually cheaper than `input`.
    pub cached_input: u64,
    /// Output, reasoning tokens included (providers bill them as output).
    pub output: u64,
}

/// What one call used, as the provider reported it. `input` does not include `cached_input`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Usage {
    pub input: u64,
    pub cached_input: u64,
    pub output: u64,
}

impl Price {
    /// The exact cost of `usage`, or `None` on overflow (refuse; never wrap).
    #[must_use]
    pub fn cost(&self, usage: &Usage) -> Option<Money> {
        let input = usage.input.checked_mul(self.input)?;
        let cached = usage.cached_input.checked_mul(self.cached_input)?;
        let output = usage.output.checked_mul(self.output)?;
        input.checked_add(cached)?.checked_add(output).map(Money)
    }

    /// The most a call can cost: every input token at the dearer input rate, and the output cap used in full.
    #[must_use]
    pub fn ceiling(&self, input_tokens: u64, max_output_tokens: u64) -> Option<Money> {
        let input = input_tokens.checked_mul(self.input.max(self.cached_input))?;
        let output = max_output_tokens.checked_mul(self.output)?;
        input.checked_add(output).map(Money)
    }
}

/// Which allowance a model draws on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tier {
    Economy,
    Premium,
}

/// One model's price from a moment on (seconds since the epoch, UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceVersion {
    pub model: String,
    pub effective_from: u64,
    pub tier: Tier,
    pub price: Price,
}

/// Every model that may be called, with its dated prices.
#[derive(Debug, Clone, Default)]
pub struct PriceTable {
    versions: Vec<PriceVersion>,
}

impl PriceTable {
    #[must_use]
    pub fn new(versions: Vec<PriceVersion>) -> PriceTable {
        PriceTable { versions }
    }

    /// The version in force for `model` at `at`: the latest one that has begun. `None` if the model is not allowed
    /// or none of its prices has begun.
    #[must_use]
    pub fn at(&self, model: &str, at: u64) -> Option<&PriceVersion> {
        self.versions
            .iter()
            .filter(|v| v.model == model && v.effective_from <= at)
            .max_by_key(|v| v.effective_from)
    }
}
