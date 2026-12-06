//! The two tables: what each model used, and what each day did.

use super::format;
use super::report::{Report, Sum};

/// How many days the day table goes back, latest first.
pub const DAYS_LISTED: usize = 31;

pub const FIGURES: [&str; 7] = [
    "Requests",
    "Input",
    "Cache read",
    "Cache write",
    "Output",
    "Processed",
    "Est. cost",
];

#[must_use]
pub fn figures(sum: &Sum) -> [String; 7] {
    [
        format::thousands(u64::from(sum.requests)),
        format::compact(sum.input),
        format::compact(sum.cache_read),
        format::compact(sum.cache_write),
        format::compact(sum.output),
        format::compact(sum.processed()),
        format::cost(sum),
    ]
}

#[must_use]
pub fn headers(first: &'static str) -> Vec<&'static str> {
    std::iter::once(first).chain(FIGURES).collect()
}

/// A row per model, busiest first: its name and who ran it, then the figures.
#[must_use]
pub fn by_model(report: &Report) -> Vec<Vec<String>> {
    report
        .models
        .iter()
        .map(|m| {
            let via = m
                .agent
                .as_deref()
                .map_or_else(|| m.provider.clone(), format::agent_name);
            std::iter::once(format!("{} · {via}", m.model))
                .chain(figures(&m.sum))
                .collect()
        })
        .collect()
}

/// A row per day, latest first.
#[must_use]
pub fn by_day(report: &Report) -> Vec<Vec<String>> {
    report
        .days
        .iter()
        .rev()
        .take(DAYS_LISTED)
        .map(|d| {
            std::iter::once(format::day(&d.date))
                .chain(figures(&d.sum))
                .collect()
        })
        .collect()
}
