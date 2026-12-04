//! The Usage page: what the coding agents and models have used, as figures, graphs and tables, and who each agent
//! is signed in as with what is left of its plan. Its own crate, so a change to it rebuilds only this and the app.

pub(crate) use vivianne_ui_base::{backend, brand, theme};

mod activity;
mod agents;
mod charts;
mod format;
mod parts;
pub mod report;
mod tables;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div, FontWeight, IntoElement, Render, Styled, Window, div, px};
use vivianne_ai::ai::types::Usage;
use vivianne_ai::inference::usage_store::{self, DayUsage};
use vivianne_ui_base::dates;

use activity::Mode;
use agents::Said;
use parts::{card, figure, note, title};
use report::{History, Report};

/// How often a page that has been shown looks for something new.
const LOOK_EVERY: Duration = Duration::from_secs(2);
const WIDTH: f32 = 1040.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Range {
    Week,
    Month,
    All,
}

impl Range {
    /// The first day it covers, counting today; `None` for all time.
    fn since(self, today: i64) -> Option<String> {
        match self {
            Self::Week => Some(dates::date(today - 6)),
            Self::Month => Some(dates::date(today - 29)),
            Self::All => None,
        }
    }
}

/// What is read from disk.
#[derive(Default)]
struct Data {
    by_model: History,
    days: BTreeMap<String, DayUsage>,
    /// Agents last found signed in.
    found: BTreeSet<String>,
}

pub struct UsagePage {
    range: Range,
    mode: Mode,
    /// `None` until the first read comes back.
    data: Option<Data>,
    /// The usage store's version when it was last read.
    seen: u64,
}

/// What a record would cost at its model's list price.
fn list_price(vendor: &str, model: &str, usage: &DayUsage) -> Option<f64> {
    let clamp = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
    let usage = Usage {
        input: clamp(usage.input),
        output: clamp(usage.output),
        cache_read: clamp(usage.cache_read),
        cache_write: clamp(usage.cache_write),
        total_tokens: 0,
        cost: None,
    };
    vivianne_ai::ai::pricing::compute_cost(vendor, model, &usage)
}

impl UsagePage {
    #[must_use]
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |page, cx| {
            loop {
                cx.background_executor().timer(LOOK_EVERY).await;
                let alive = page.update(cx, |page, cx| {
                    if page.data.is_some() && usage_store::version() != page.seen {
                        page.load(cx);
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
        })
        .detach();
        Self {
            range: Range::Month,
            mode: Mode::Daily,
            data: None,
            seen: 0,
        }
    }

    /// Reads the usage again: when the page is opened, and when something new is recorded.
    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.seen = usage_store::version();
        let page = cx.weak_entity();
        backend::run(
            cx,
            async move {
                let by_model = usage_store::read_history_by_model().await;
                Data {
                    found: agents::found_signed_in(&by_model),
                    days: usage_store::read_history().await,
                    by_model,
                }
            },
            move |data, cx| {
                // The page may have gone with its window meanwhile.
                let _ = page.update(cx, |page, cx| {
                    page.data = Some(data);
                    cx.notify();
                });
            },
        );
        cx.notify();
    }

    /// One of a row of choices: filled when it is the one in use.
    fn choice<T: Copy + PartialEq + 'static>(
        id: &'static str,
        label: &'static str,
        (want, now): (T, T),
        set: fn(&mut Self, T),
        cx: &mut Context<Self>,
    ) -> Button {
        let button = Button::new(id).label(label).small();
        let button = if want == now {
            button.secondary()
        } else {
            button.ghost()
        };
        button.on_click(cx.listener(move |page, _, _, cx| {
            set(page, want);
            cx.notify();
        }))
    }

    fn heading(&self, cx: &mut Context<Self>) -> Div {
        let set: fn(&mut Self, Range) = |page, range| page.range = range;
        let now = self.range;
        h_flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(vivianne_ui_base::theme::rem(theme::TEXT_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::color(theme::palette().ink))
                    .child("Usage"),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(Self::choice("usage-7", "7 days", (Range::Week, now), set, cx))
                    .child(Self::choice("usage-30", "30 days", (Range::Month, now), set, cx))
                    .child(Self::choice("usage-all", "All time", (Range::All, now), set, cx)),
            )
    }

    fn year(&self, data: &Data, today: i64, cx: &mut Context<Self>) -> Div {
        let set: fn(&mut Self, Mode) = |page, mode| page.mode = mode;
        let now = self.mode;
        let modes = h_flex()
            .gap_1()
            .child(Self::choice("usage-daily", "Daily", (Mode::Daily, now), set, cx))
            .child(Self::choice("usage-weekly", "Weekly", (Mode::Weekly, now), set, cx))
            .child(Self::choice(
                "usage-cumulative",
                "Cumulative",
                (Mode::Cumulative, now),
                set,
                cx,
            ));
        card()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(title("Activity over a year"))
                    .child(modes),
            )
            .child(activity::figures(&data.days, today))
            .child(activity::heatmap(&data.days, today, now))
    }
}

fn totals(report: &Report) -> Div {
    let total = &report.total;
    let row = |figures: [(&'static str, String); 4]| {
        h_flex()
            .flex_wrap()
            .gap(px(16.0))
            .children(figures.map(|(label, value)| figure(label, value)))
    };
    card()
        .child(row([
            ("Processed tokens", format::compact(total.processed())),
            ("Input (uncached)", format::compact(total.input)),
            ("Cache read", format::compact(total.cache_read)),
            ("Cache write", format::compact(total.cache_write)),
        ]))
        .child(row([
            ("Output tokens", format::compact(total.output)),
            ("Estimated cost", format::cost(total)),
            ("Saved by caching", format::money(total.saved)),
            ("Requests", format::thousands(u64::from(total.requests))),
        ]))
        .child(note(
            "Processed = input + cache read + cache write + output; input is what no cache served. Cost is what the \
             provider or agent reported, else worked out from list prices (≈); + means some requests had no price.",
        ))
}

impl Render for UsagePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = v_flex()
            .w_full()
            .max_w(px(WIDTH))
            .mx_auto()
            .p(px(24.0))
            .gap(px(20.0))
            .child(self.heading(cx));
        match &self.data {
            None => page = page.child(note("Reading your usage…")),
            Some(data) => {
                let today_key = usage_store::today_key();
                let today = dates::epoch_day(&today_key).unwrap_or(0);
                let since = self.range.since(today);
                let report = report::build(&data.by_model, since.as_deref(), list_price);
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs());
                page = page
                    .child(totals(&report))
                    .child(title("Coding agents"))
                    .child(agents::cards(&report, &Said::read(&report, data.found.clone()), now));
                if report.total.requests == 0 {
                    page = page.child(card().child(note(
                        "Nothing recorded in this range. Graphs and tables fill in as you chat.",
                    )));
                } else {
                    let points = charts::points(&report, since.as_deref(), &today_key);
                    page = page
                        .children(charts::all(&points))
                        .child(card().child(title("By model")).child(tables::by_model(&report)))
                        .child(card().child(title("By day")).child(tables::by_day(&report)));
                }
                page = page.child(self.year(data, today, cx));
            }
        }
        div()
            .id("usage-page")
            .size_full()
            .overflow_y_scroll()
            .bg(theme::color(theme::palette().canvas))
            .child(page)
    }
}
