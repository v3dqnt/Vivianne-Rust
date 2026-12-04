//! The two tables: what each model used, and what each day did.

use gpui_kit::component::table::Table;

use crate::format;
use crate::parts::table;
use crate::report::{Report, Sum};

/// How many days the day table goes back, latest first.
const DAYS_LISTED: usize = 31;

const FIGURES: [&str; 7] = [
    "Requests",
    "Input",
    "Cache read",
    "Cache write",
    "Output",
    "Processed",
    "Est. cost",
];

fn figures(sum: &Sum) -> [String; 7] {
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

fn headers(first: &'static str) -> Vec<&'static str> {
    std::iter::once(first).chain(FIGURES).collect()
}

pub fn by_model(report: &Report) -> Table {
    let rows = report.models.iter().map(|m| {
        let via = m
            .agent
            .as_deref()
            .map_or_else(|| m.provider.clone(), format::agent_name);
        let mut row = vec![format!("{} · {via}", m.model)];
        row.extend(figures(&m.sum));
        row
    });
    table("Usage by model", &headers("Model"), rows.collect())
}

pub fn by_day(report: &Report) -> Table {
    let rows = report.days.iter().rev().take(DAYS_LISTED).map(|d| {
        let mut row = vec![format::day(&d.date)];
        row.extend(figures(&d.sum));
        row
    });
    table("Usage by day", &headers("Day"), rows.collect())
}
