//! The graphs: processed tokens and estimated cost day by day, and how much of each day came from a cache.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::chart::{AreaChart, BarChart};
use gpui_kit::prelude::*;
use gpui_kit::{Div, Hsla, IntoElement, Styled, div, px};
use vivianne_ui_base::usage::format;
use vivianne_ui_base::usage::series::Point;

use crate::parts::{card, note, title};
use crate::theme::{self, color};

const HEIGHT: f32 = 180.0;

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
