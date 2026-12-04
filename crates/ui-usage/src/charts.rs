//! The graphs: processed tokens and estimated cost day by day, and how much of each day came from a cache.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::chart::{AreaChart, BarChart};
use gpui_kit::prelude::*;
use gpui_kit::{Div, Hsla, IntoElement, Styled, div, px};
use vivianne_ui_base::dates;

use crate::format;
use crate::parts::{card, note, title};
use crate::report::{Report, Sum};
use crate::theme::{self, color};

/// The most days a graph draws.
const MOST_DAYS: i64 = 90;
const HEIGHT: f32 = 180.0;

/// One day on a graph.
#[derive(Debug, Clone, PartialEq)]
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

fn framed(name: &'static str, said: &'static str, chart: impl IntoElement) -> Div {
    card()
        .child(v_flex().gap_1().child(title(name)).child(note(said)))
        .child(div().h(px(HEIGHT)).w_full().child(chart))
}

fn key(name: &'static str, ink: Hsla) -> Div {
    h_flex()
        .items_center()
        .gap_1()
        .child(div().size(px(8.0)).rounded_full().bg(ink))
        .child(note(name))
}

pub fn all(points: &[Point]) -> Vec<Div> {
    let step = (points.len() / 8).max(1);
    let accent: Hsla = color(theme::palette().accent).into();
    let quiet: Hsla = color(theme::palette().ink_muted).into();
    let tokens = BarChart::new(points.to_vec())
        .band(|p: &Point| p.label.clone())
        .value(|p: &Point| p.processed as f64)
        .fill(move |_, _, _, _| accent)
        .tick_margin(step)
        .value_axis(true)
        .value_tick_format(|v| format::compact(v as u64))
        .name("Processed tokens")
        .tooltip_value(|_, v| format::compact(v as u64).into());
    let split = AreaChart::new(points.to_vec())
        .x(|p: &Point| p.label.clone())
        .y(|p: &Point| p.processed as f64)
        .stroke(accent)
        .fill(accent.opacity(0.18))
        // Straight from day to day: a smooth curve would dip below zero between quiet days.
        .linear()
        .name("Processed")
        .y(|p: &Point| p.cached as f64)
        .stroke(quiet)
        .fill(quiet.opacity(0.28))
        .linear()
        .name("Read from cache")
        .tick_margin(step)
        .tooltip_value(|_, _, v| format::compact(v as u64).into());
    let cost = BarChart::new(points.to_vec())
        .band(|p: &Point| p.label.clone())
        .value(|p: &Point| p.cost)
        .fill(move |_, _, _, _| accent)
        .tick_margin(step)
        .value_axis(true)
        .value_tick_format(format::money)
        .name("Estimated cost")
        .tooltip_value(|_, v| format::money(v).into());
    vec![
        framed("Tokens by day", "Processed tokens, cache included.", tokens),
        framed(
            "Cached against processed",
            "How much of each day was read from a cache.",
            split,
        )
        .child(
            h_flex()
                .gap_4()
                .child(key("Processed", accent))
                .child(key("Read from cache", quiet)),
        ),
        framed(
            "Cost by day",
            "Estimated, in US dollars. Requests without a price count as nothing here.",
            cost,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::Day;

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
