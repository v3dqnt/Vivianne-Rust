//! The whole page as an interface draws it.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use vivianne_ai::inference::usage_store;

use super::activity::{self, Cell, Mode};
use super::agents::{self, Card, Said};
use super::series::{self, Axis, Point};
use super::{Data, Range, TOTALS_NOTE, format, list_price, report, tables, totals};
use crate::dates;

/// What the person has chosen on the page.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Ask {
    pub range: Range,
    pub mode: Mode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Figure {
    pub label: &'static str,
    pub value: String,
}

fn figures<const N: usize>(pairs: [(&'static str, String); N]) -> Vec<Figure> {
    pairs
        .into_iter()
        .map(|(label, value)| Figure { label, value })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Table {
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Month {
    /// The column it starts in.
    pub week: usize,
    pub name: &'static str,
}

/// One day of the year, with what it says under the pointer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct YearDay {
    #[serde(flatten)]
    pub cell: Cell,
    pub tip: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Year {
    pub figures: Vec<Figure>,
    /// Whole weeks, Sunday first: day `i` is in column `i / 7`.
    pub days: Vec<YearDay>,
    /// The largest `value` there is, at least 1.
    pub most: u64,
    pub months: Vec<Month>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PointSaid {
    pub processed: String,
    pub cached: String,
    pub cost: String,
}

/// One day of the graphs, with how its figures are said.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GraphPoint {
    #[serde(flatten)]
    pub point: Point,
    pub said: PointSaid,
}

impl From<Point> for GraphPoint {
    fn from(point: Point) -> Self {
        let said = PointSaid {
            processed: format::compact(point.processed),
            cached: format::compact(point.cached),
            cost: format::money(point.cost),
        };
        Self { point, said }
    }
}

/// The value axes: the token graphs share one, cost has its own.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Axes {
    pub tokens: Vec<Axis>,
    pub cost: Vec<Axis>,
}

fn axes(points: &[Point]) -> Axes {
    let most = |of: fn(&Point) -> f64| points.iter().map(of).fold(0.0, f64::max);
    Axes {
        tokens: series::axis(most(|p| p.processed.max(p.cached) as f64), 4.0, |v| {
            format::compact(v as u64)
        }),
        cost: series::axis(most(|p| p.cost), 1.0, format::money),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    pub totals: Vec<Vec<Figure>>,
    pub note: &'static str,
    pub agents: Vec<Card>,
    /// Nothing was recorded in the range: no graphs or tables.
    pub quiet: bool,
    pub points: Vec<GraphPoint>,
    pub axes: Axes,
    pub models: Table,
    pub days: Table,
    pub year: Year,
}

fn year(data: &Data, today: i64, mode: Mode) -> Year {
    let (start, days) = activity::cells(&data.days, today, mode);
    Year {
        figures: figures(activity::figures(&data.days, today)),
        most: days.iter().map(|c| c.value).max().unwrap_or(0).max(1),
        months: activity::month_labels(start)
            .into_iter()
            .map(|(week, name)| Month { week, name })
            .collect(),
        days: days
            .into_iter()
            .map(|cell| YearDay {
                tip: cell.said(),
                cell,
            })
            .collect(),
    }
}

fn of(data: &Data, said: &Said, ask: Ask, today_key: &str, now: u64) -> View {
    let today = dates::epoch_day(today_key).unwrap_or(0);
    let since = ask.range.since(today);
    let report = report::build(&data.by_model, since.as_deref(), list_price);
    let quiet = report.total.requests == 0;
    let points = if quiet {
        Vec::new()
    } else {
        series::points(&report, since.as_deref(), today_key)
    };
    View {
        totals: totals(&report).into_iter().map(figures).collect(),
        note: TOTALS_NOTE,
        agents: agents::cards(&report, said, now),
        quiet,
        axes: axes(&points),
        points: points.into_iter().map(GraphPoint::from).collect(),
        models: Table {
            headers: tables::headers("Model"),
            rows: tables::by_model(&report),
        },
        days: Table {
            headers: tables::headers("Day"),
            rows: tables::by_day(&report),
        },
        year: year(data, today, ask.mode),
    }
}

/// Reads the usage and works the page out.
pub async fn view(ask: Ask) -> View {
    // At most once a minute, unless asked: the agents' limits as they stand now.
    super::live::refresh(false).await;
    let data = Data::read().await;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let since = ask
        .range
        .since(dates::epoch_day(&usage_store::today_key()).unwrap_or(0));
    let report = report::build(&data.by_model, since.as_deref(), list_price);
    let said = Said::read(&report, data.found.clone());
    of(&data, &said, ask, &usage_store::today_key(), now)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use vivianne_ai::inference::usage_store::DayUsage;

    use super::*;

    #[test]
    fn the_graphs_and_the_year_come_with_their_words() {
        let used = DayUsage {
            input: 9_000,
            output: 3_000,
            cache_read: 0,
            cache_write: 0,
            cost: 0.5,
            saved: 0.0,
            requests: 2,
            has_unknown_cost: false,
        };
        let data = Data {
            by_model: super::super::History::from([(
                "2026-12-02".to_owned(),
                BTreeMap::from([("openai/gpt".to_owned(), used.clone())]),
            )]),
            days: BTreeMap::from([("2026-12-02".to_owned(), used)]),
            ..Data::default()
        };
        let page = of(
            &data,
            &Said::default(),
            Ask {
                range: Range::Week,
                mode: Mode::Daily,
            },
            "2026-12-03",
            0,
        );
        let said = serde_json::to_value(&page).expect("the page is JSON");
        let point = &said["points"][5];
        assert_eq!(point["label"], "2 Dec");
        assert_eq!(
            point["said"],
            serde_json::json!({"processed": "12.0K", "cached": "0", "cost": "$0.50"})
        );
        let labels = |axis: &str| -> Vec<String> {
            said["axes"][axis]
                .as_array()
                .expect("marks")
                .iter()
                .map(|m| m["label"].as_str().unwrap_or("").to_owned())
                .collect()
        };
        assert_eq!(labels("tokens"), ["20.0K", "15.0K", "10.0K", "5.0K", "0"]);
        assert_eq!(
            labels("cost"),
            ["$0.50", "$0.38", "$0.25", "$0.12", "$0.00"]
        );
        assert_eq!(said["axes"]["tokens"][0]["value"], 20_000.0);
        let day = |date: &str| {
            said["year"]["days"]
                .as_array()
                .expect("days")
                .iter()
                .find(|d| d["date"] == date)
                .expect("the day")["tip"]
                .clone()
        };
        assert_eq!(
            day("2026-12-02"),
            "2026-12-02: 2 requests, 12,000 tokens processed"
        );
        assert_eq!(day("2026-12-01"), "2026-12-01: no activity");
    }

    #[test]
    fn a_range_with_nothing_has_totals_and_a_year_but_no_graphs() {
        let used = DayUsage {
            input: 5,
            output: 1,
            cache_read: 0,
            cache_write: 0,
            cost: 0.5,
            saved: 0.0,
            requests: 1,
            has_unknown_cost: false,
        };
        let data = Data {
            by_model: super::super::History::from([(
                "2026-11-01".to_owned(),
                BTreeMap::from([("openai/gpt".to_owned(), used.clone())]),
            )]),
            days: BTreeMap::from([("2026-11-01".to_owned(), used)]),
            ..Data::default()
        };
        let ask = |range| Ask {
            range,
            mode: Mode::Daily,
        };
        let week = of(&data, &Said::default(), ask(Range::Week), "2026-12-03", 0);
        assert!(week.quiet && week.points.is_empty() && week.models.rows.is_empty());
        assert_eq!(week.year.figures[0].value, "1");
        let all = of(&data, &Said::default(), ask(Range::All), "2026-12-03", 0);
        assert_eq!(all.totals[1][1].value, "$0.50");
        assert_eq!(all.models.rows[0][0], "gpt · openai");
        assert_eq!(all.year.days.len(), activity::WEEKS * 7);
    }
}
