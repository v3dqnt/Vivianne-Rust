//! Money as whole micro-paise: 1 rupee is 100 paise is 100,000,000 micro-paise. Integers only, so a sum never drifts
//! and a token count times a price per million tokens is exact: `tokens * paise_per_million` is already micro-paise.

use serde::{Deserialize, Serialize};

/// An amount of money in micro-paise. Reporting currency is INR; a provider's dollar price is converted once, when a
/// price version is made, never per request.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Money(pub u64);

impl Money {
    pub const ZERO: Money = Money(0);
    const PER_PAISE: u64 = 1_000_000;

    /// `paise` whole paise, or `None` if that does not fit.
    #[must_use]
    pub fn from_paise(paise: u64) -> Option<Money> {
        paise.checked_mul(Self::PER_PAISE).map(Money)
    }

    /// Whole paise, rounded up: what a meter shows, so a person is never shown less than was charged.
    #[must_use]
    pub fn paise_ceil(self) -> u64 {
        self.0.div_ceil(Self::PER_PAISE)
    }

    #[must_use]
    pub fn checked_add(self, other: Money) -> Option<Money> {
        self.0.checked_add(other.0).map(Money)
    }

    #[must_use]
    pub fn saturating_add(self, other: Money) -> Money {
        Money(self.0.saturating_add(other.0))
    }

    #[must_use]
    pub fn saturating_sub(self, other: Money) -> Money {
        Money(self.0.saturating_sub(other.0))
    }
}
