//! A year of days as a heatmap, by the day, the week or the running total, with the streaks over it. The days
//! themselves are worked out in `host/src/usage/activity.rs`.

use std::collections::BTreeMap;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{Div, SharedString, Styled, div, px};
use vivianne_ai::inference::usage_store::DayUsage;
use vivianne_ui_base::usage::activity::{WEEKS, cells, month_labels};
pub use vivianne_ui_base::usage::activity::Mode;

use crate::parts::{figure, note};
use crate::theme::{self, color};
use vivianne_ui_base::usage::format;

const CELL: f32 = 11.0;
const CELL_GAP: f32 = 3.0;

pub fn figures(days: &BTreeMap<String, DayUsage>, today: i64) -> Div {
    h_flex()
        .flex_wrap()
        .gap(px(16.0))
        .children(
            vivianne_ui_base::usage::activity::figures(days, today)
                .map(|(label, value)| figure(label, value)),
        )
}

/// Blend `accent` over `base` by `t` (0 to 1).
fn blend(accent: u32, base: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |out, &shift| {
        let over = ((accent >> shift) & 0xff) as f32;
        let under = ((base >> shift) & 0xff) as f32;
        out | (((over * t + under * (1.0 - t)).round() as u32) << shift)
    })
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
