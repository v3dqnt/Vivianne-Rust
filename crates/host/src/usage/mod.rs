//! The Usage page: what the coding agents and models have used, as figures, graphs and tables, and what is left of
//! each agent's limits.

pub mod activity;
pub mod agents;
pub mod format;
pub mod live;
pub mod report;
pub mod series;
pub mod tables;
mod view;

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use vivianne_ai::ai::types::Usage;
use vivianne_ai::inference::usage_store::{self, DayUsage};

use report::{History, Report};
pub use view::{Ask, View, view};

use crate::dates;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Range {
    Week,
    Month,
    All,
}

impl Range {
    /// The first day it covers, counting today; `None` for all time.
    #[must_use]
    pub fn since(self, today: i64) -> Option<String> {
        match self {
            Self::Week => Some(dates::date(today - 6)),
            Self::Month => Some(dates::date(today - 29)),
            Self::All => None,
        }
    }
}

/// What is read from disk.
#[derive(Debug, Default)]
pub struct Data {
    pub by_model: History,
    pub days: BTreeMap<String, DayUsage>,
    /// Agents last found signed in.
    pub found: BTreeSet<String>,
}

impl Data {
    pub async fn read() -> Self {
        let by_model = usage_store::read_history_by_model().await;
        Self {
            found: agents::found_signed_in(&by_model),
            days: usage_store::read_history().await,
            by_model,
        }
    }
}

/// Changes whenever something new is recorded.
#[must_use]
pub fn version() -> u64 {
    usage_store::version()
}

/// What a record would cost at its model's list price.
#[must_use]
pub fn list_price(vendor: &str, model: &str, usage: &DayUsage) -> Option<f64> {
    let clamp = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let usage = Usage {
        input: clamp(usage.input),
        output: clamp(usage.output),
        cache_read: clamp(usage.cache_read),
        cache_write: clamp(usage.cache_write),
        total_tokens: 0,
        cost: None,
    };
    vivianne_ai::ai::pricing::compute_cost(vendor, model, &usage)
}

/// The two rows of totals over the page.
#[must_use]
pub fn totals(report: &Report) -> [[(&'static str, String); 4]; 2] {
    let total = &report.total;
    [
        [
            ("Processed tokens", format::compact(total.processed())),
            ("Input (uncached)", format::compact(total.input)),
            ("Cache read", format::compact(total.cache_read)),
            ("Cache write", format::compact(total.cache_write)),
        ],
        [
            ("Output tokens", format::compact(total.output)),
            ("Estimated cost", format::cost(total)),
            ("Saved by caching", format::money(total.saved)),
            ("Requests", format::thousands(u64::from(total.requests))),
        ],
    ]
}

pub const TOTALS_NOTE: &str = "Processed = input + cache read + cache write + output; input is what no cache served. \
                               Cost is what the provider or agent reported, else worked out from list prices (≈); + \
                               means some requests had no price.";
