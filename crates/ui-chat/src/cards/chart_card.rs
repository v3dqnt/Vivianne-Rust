//! A chart drawn as a card: its title, the picture, and under it every label with its value as text, so the numbers
//! can be read without the picture.

use gpui_kit::component::chart::{BarChart, LineChart, PieChart};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, FontWeight, Hsla, SharedString, div, px};

use super::card;
use super::chart::{Chart, Kind, value_text};
use crate::theme::{self, color};

const HEIGHT: f32 = 180.0;

/// One point of the chart: its label, its value and where it sits in the series.
#[derive(Debug, Clone)]
struct Point {
    label: String,
    value: f64,
    at: usize,
}

/// The card for `found`, with element ids made from `id`.
pub fn draw(id: &str, found: &Chart) -> AnyElement {
    let p = theme::palette();
    let accent: Hsla = color(p.accent).into();
    let points: Vec<Point> = found.labels.iter().zip(&found.values).enumerate().map(|(at, (label, value))| Point { label: label.clone(), value: *value, at }).collect();
    let step = (points.len() / 8).max(1);
    let plot_id = SharedString::from(format!("{id}-plot"));
    let picture_id = format!("{id}-picture");
    let picture = match found.kind {
        Kind::Bar => BarChart::new(points.clone())
            .id(plot_id)
            .band(|point: &Point| point.label.clone())
            .value(|point: &Point| point.value)
            .fill(move |_, _, _, _| accent)
            .tick_margin(step)
            .value_axis(true)
            .into_any_element(),
        Kind::Line => LineChart::new(points.clone())
            .id(plot_id)
            .x(|point: &Point| point.label.clone())
            .y(|point: &Point| point.value)
            .stroke(accent)
            .linear()
            .dot()
            .tick_margin(step)
            .into_any_element(),
        Kind::Pie => {
            let slices: [Hsla; 5] = [p.accent, p.success, p.warning, p.danger, p.ink_muted].map(|hex| color(hex).into());
            pie(plot_id, points.clone(), slices)
        }
    };
    let unit = found.unit.clone();
    let rows = found.labels.iter().zip(&found.values).enumerate().map(|(at, (label, value))| {
        let said = if unit.is_empty() { value_text(*value) } else { format!("{} {unit}", value_text(*value)) };
        let row = format!("{id}-row-{at}");
        h_flex()
            .debug_selector(move || row)
            .justify_between()
            .gap_3()
            .px_3()
            .py_2()
            .text_size(theme::rem(theme::TEXT_SM))
            .child(div().flex_1().min_w_0().truncate().child(label.clone()))
            .child(div().flex_none().text_color(color(p.ink_muted)).child(said))
    });
    let head = v_flex()
        .gap_2()
        .px_3()
        .py_3()
        .when(!found.title.is_empty(), |head| {
            let title_id = format!("{id}-title");
            head.child(
                div()
                    .debug_selector(move || title_id)
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(theme::rem(theme::TEXT_SM))
                    .child(found.title.clone()),
            )
        })
        .child(div().debug_selector(move || picture_id).h(px(HEIGHT)).w_full().child(picture));
    card().child(head).child(v_flex().border_t_1().border_color(color(p.hairline)).children(rows)).into_any_element()
}

#[allow(clippy::cast_possible_truncation)]
fn pie(plot_id: SharedString, points: Vec<Point>, slices: [Hsla; 5]) -> AnyElement {
    PieChart::new(points)
        .id(plot_id)
        .value(|point: &Point| point.value as f32)
        .color(move |point: &Point| slices[point.at % slices.len()])
        .into_any_element()
}

#[cfg(test)]
#[path = "chart_card_tests.rs"]
mod tests;
