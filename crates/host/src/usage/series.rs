//! Processed tokens, cached tokens and cost, day by day, as the graphs draw them.

use serde::Serialize;

use super::format;
use super::report::{Report, Sum};
use crate::dates;

/// The most days a graph draws.
const MOST_DAYS: i64 = 90;

/// One day on a graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Point {
    pub label: String,
    pub processed: u64,
    pub cached: u64,
    pub cost: f64,
}

/// Every day from `since` (or the first with usage) to `today`, the quiet ones as zero, newest [`MOST_DAYS`] at most.
#[must_use]
pub fn points(report: &Report, since: Option<&str>, today: &str) -> Vec<Point> {
    let Some(last) = dates::epoch_day(today) else {
        return Vec::new();
    };
    let Some(first) = since
        .or_else(|| report.days.first().map(|d| d.date.as_str()))
        .and_then(dates::epoch_day)
    else {
        return Vec::new();
    };
    (first.max(last - MOST_DAYS + 1)..=last)
        .map(|n| {
            let date = dates::date(n);
            let sum = report.days.iter().find(|d| d.date == date).map(|d| &d.sum);
            Point {
                label: format::day(&date),
                processed: sum.map_or(0, Sum::processed),
                cached: sum.map_or(0, |s| s.cache_read),
                cost: sum.and_then(|s| s.cost).unwrap_or(0.0),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::report::Day;

    #[test]
    fn quiet_days_are_drawn_as_zero_up_to_today() {
        let report = Report {
            days: vec![Day {
                date: "2026-12-01".into(),
                sum: Sum {
                    input: 5,
                    cache_read: 7,
                    ..Sum::default()
                },
            }],
            ..Report::default()
        };
        let drawn = points(&report, None, "2026-12-03");
        let said: Vec<(&str, u64, u64)> = drawn
            .iter()
            .map(|p| (p.label.as_str(), p.processed, p.cached))
            .collect();
        assert_eq!(said, [("1 Dec", 12, 7), ("2 Dec", 0, 0), ("3 Dec", 0, 0)]);
        assert_eq!(points(&report, Some("2026-11-27"), "2026-12-03").len(), 7);
        assert_eq!(points(&report, Some("2020-01-01"), "2026-12-03").len(), 90);
        assert!(points(&Report::default(), None, "2026-12-03").is_empty());
    }
}
