//! A chart card drawn in a test window: its title, its picture, and under the picture every label as its own row.

use gpui::{Context, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::super::chart::{Chart, Kind};
use super::draw;

struct Card {
    chart: Chart,
}

impl Render for Card {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(560.0)).child(draw("chart", &self.chart))
    }
}

fn sales(kind: Kind) -> Chart {
    Chart {
        kind,
        title: "Sales".into(),
        labels: vec!["Jan".into(), "Feb".into(), "Mar".into()],
        values: vec![3.0, 4.5, 0.0],
        unit: "k".into(),
    }
}

fn open(cx: &mut TestAppContext, kind: Kind) -> &mut VisualTestContext {
    cx.update(gpui_kit::component::init);
    let (_view, cx) = cx.add_window_view(|_, _| Card { chart: sales(kind) });
    cx.run_until_parked();
    cx
}

fn check(cx: &mut VisualTestContext) {
    let title = cx.debug_bounds("chart-title").expect("the title is drawn");
    let picture = cx.debug_bounds("chart-picture").expect("the picture is drawn");
    assert!(title.bottom() <= picture.top(), "the title sits above the picture");
    for row in ["chart-row-0", "chart-row-1", "chart-row-2"] {
        let drawn = cx.debug_bounds(row).expect(row);
        assert!(drawn.top() >= picture.bottom(), "{row} is under the picture, so it can be read without it");
    }
    assert!(cx.debug_bounds("chart-row-3").is_none(), "there is one row per label");
}

#[gpui::test]
fn a_bar_chart_has_its_title_its_picture_and_a_row_per_label(cx: &mut TestAppContext) {
    check(open(cx, Kind::Bar));
}

#[gpui::test]
fn a_line_chart_has_its_title_its_picture_and_a_row_per_label(cx: &mut TestAppContext) {
    check(open(cx, Kind::Line));
}

#[gpui::test]
fn a_pie_chart_has_its_title_its_picture_and_a_row_per_label(cx: &mut TestAppContext) {
    check(open(cx, Kind::Pie));
}
