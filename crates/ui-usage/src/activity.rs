//! A year of days as a heatmap, by the day, the week or the running total, with the streaks over it.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{Div, SharedString, Styled, div, px};
use vivianne_ai::inference::usage_store::DayUsage;
use vivianne_ui_base::dates;

use crate::format::{self, MONTH_NAMES};
use crate::parts::{figure, note};
use crate::theme::{self, color};

const WEEKS: usize = 53;
const CELL: f32 = 11.0;
const CELL_GAP: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Daily,
    Weekly,
    Cumulative,
}

struct Cell {
    date: String,
    requests: u32,
    tokens: u64,
    /// What the current mode colours by.
    value: u64,
}

fn processed(day: &DayUsage) -> u64 {
    day.input + day.output + day.cache_read + day.cache_write
}

/// Whole weeks, Sunday first, ending in the week of `today`.
fn cells(days: &BTreeMap<String, DayUsage>, today: i64, mode: Mode) -> (i64, Vec<Cell>) {
    let count = (WEEKS * 7) as i64;
    let back = today - (count - 7);
    // 1970-01-01 was a Thursday, hence the 4.
    let start = back - (back + 4).rem_euclid(7);
    let mut cells: Vec<Cell> = (0..count)
        .map(|i| {
            let date = dates::date(start + i);
            let day = days.get(&date).filter(|_| start + i <= today);
            let tokens = day.map_or(0, processed);
            Cell {
                date,
                requests: day.map_or(0, |d| d.requests),
                tokens,
                value: tokens,
            }
        })
        .collect();
    match mode {
        Mode::Daily => {}
        Mode::Weekly => {
            for week in cells.chunks_mut(7) {
                let total: u64 = week.iter().map(|c| c.tokens).sum();
                for cell in week {
                    cell.value = total;
                }
            }
        }
        Mode::Cumulative => {
            let mut running = 0;
            for cell in &mut cells {
                running += cell.tokens;
                cell.value = running;
            }
        }
    }
    (start, cells)
}

/// The run of active days ending today (or yesterday, so a day not yet over does not break it), and the longest.
#[must_use]
pub fn streaks(active: &BTreeSet<i64>, today: i64) -> (u32, u32) {
    let mut longest = 0;
    let mut run = 0;
    let mut last = None;
    for day in active {
        run = if last == Some(day - 1) { run + 1 } else { 1 };
        longest = longest.max(run);
        last = Some(*day);
    }
    let mut cursor = if active.contains(&today) {
        today
    } else {
        today - 1
    };
    let mut current = 0;
    while active.contains(&cursor) {
        current += 1;
        cursor -= 1;
    }
    (current, longest)
}

/// Active days, the busiest day and the streaks, over everything kept.
pub fn figures(days: &BTreeMap<String, DayUsage>, today: i64) -> Div {
    let active: BTreeSet<i64> = days
        .iter()
        .filter(|(_, d)| d.requests > 0)
        .filter_map(|(date, _)| dates::epoch_day(date))
        .collect();
    let (current, longest) = streaks(&active, today);
    let busiest = days
        .iter()
        .max_by_key(|(_, d)| processed(d))
        .map_or_else(
            || "—".to_owned(),
            |(date, d)| format!("{} · {}", format::day(date), format::compact(processed(d))),
        );
    let said = |n: u32| {
        if n == 1 {
            "1 day".to_owned()
        } else {
            format!("{n} days")
        }
    };
    h_flex()
        .flex_wrap()
        .gap(px(16.0))
        .child(figure("Active days", active.len().to_string()))
        .child(figure("Current streak", said(current)))
        .child(figure("Longest streak", said(longest)))
        .child(figure("Busiest day", busiest))
}

/// Blend `accent` over `base` by `t` (0 to 1).
fn blend(accent: u32, base: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, &shift| {
        let over = ((accent >> shift) & 0xff) as f32;
        let under = ((base >> shift) & 0xff) as f32;
        out | (((over * t + under * (1.0 - t)).round() as u32) << shift)
    })
}

/// Each month's name with the week it starts in. One that starts too near the right edge has no room, and the part
/// month at the left edge goes unnamed when the next name would run into it.
fn month_labels(start: i64) -> Vec<(usize, &'static str)> {
    let mut last = 0;
    let mut months = Vec::new();
    for week in 0..WEEKS - 2 {
        let month = dates::civil(start + (week * 7) as i64).1;
        if month != last {
            months.push((week, MONTH_NAMES[month as usize - 1]));
            last = month;
        }
    }
    if matches!(months[..], [(first, _), (second, _), ..] if second - first < 3) {
        months.remove(0);
    }
    months
}

pub fn heatmap(days:&BTreeMap<String, DayUsage>, today: i64, mode: Mode) -> Div {
    let (start, cells) = cells(days, today, mode);
    let max = cells.iter().map(|c| c.value).max().unwrap_or(0).max(1);
    let mut grid = v_flex().gap(px(2.0));
    for weekday in 0..7 {
        grid = grid.child(h_flex().gap(px(CELL_GAP)).children((0..WEEKS).map(|week| {
            let cell = &cells[week * 7 + weekday];
            let shade = if cell.value == 0 {
                theme::palette().surface_2
            } else {
                let t = (cell.value as f32 / max as f32).max(0.2);
                blend(theme::palette().accent, theme::palette().canvas, t)
            };
            let tip: SharedString = if cell.requests == 0 {
                format!("{}: no activity", cell.date).into()
            } else {
                format!(
                    "{}: {} requests, {} tokens processed",
                    cell.date,
                    cell.requests,
                    format::thousands(cell.tokens)
                )
                .into()
            };
            div()
                .id(SharedString::from(format!("usage-day-{}", cell.date)))
                .size(px(CELL))
                .rounded(px(2.0))
                .bg(color(shade))
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
        })));
    }
    let months = month_labels(start);
    let axis = div()
        .relative()
        .h(px(16.0))
        .children(months.into_iter().map(|(week, name)| {
            note(name)
                .absolute()
                .left(px(week as f32 * (CELL + CELL_GAP)))
                .whitespace_nowrap()
        }));
    v_flex().gap_1().child(grid).child(axis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_still_counts_before_today_is_over() {
        let days = |list: &[i64]| list.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(streaks(&days(&[1, 2, 3, 8, 9]), 10), (2, 3));
        assert_eq!(streaks(&days(&[1, 2]), 10), (0, 2));
        assert_eq!(streaks(&days(&[]), 10), (0, 0));
    }

    #[test]
    fn month_names_never_run_into_each_other() {
        // Every Sunday of a year as the first week, so every length of part month at the left edge.
        for week in 0..60 {
            let start: i64 = 20_422 + week * 7;
            assert_eq!((start + 4).rem_euclid(7), 0);
            let at: Vec<usize> = month_labels(start).iter().map(|(week, _)| *week).collect();
            assert!(at.len() >= 11, "{at:?}");
            assert!(at.windows(2).all(|w| w[1] - w[0] >= 3), "{at:?} from {start}");
        }
    }

    #[test]
    fn the_heatmap_is_whole_weeks_ending_with_this_one() {
        for today in 20_790..20_797 {
            let (start, cells) = cells(&BTreeMap::new(), today, Mode::Daily);
            assert_eq!(cells.len(), WEEKS * 7);
            assert_eq!((start + 4).rem_euclid(7), 0, "starts on a Sunday");
            let end = start + cells.len() as i64;
            assert!(today < end && end - today <= 7, "today is in the last week");
        }
    }
}
