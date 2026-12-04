//! The whole page drawn in a test window: before the first read, with nothing recorded and with some usage.

use std::collections::{BTreeMap, BTreeSet};

use gpui::{TestAppContext, VisualTestContext};
use vivianne_ai::inference::usage_store::{self, DayUsage};
use vivianne_ui_base::usage::report::History;

use super::*;

fn show(page: &gpui::Entity<UsagePage>, data: Option<Data>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        page.update(cx, |page, cx| {
            page.data = data;
            cx.notify();
        });
        window.refresh();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_page_draws_before_reading_with_nothing_and_with_usage(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (page, cx) = cx.add_window_view(|_, cx| UsagePage::new(cx));
    show(&page, None, cx);
    show(&page, Some(Data::default()), cx);
    let used = DayUsage {
        input: 97,
        output: 139,
        cache_read: 130_554,
        cache_write: 36_307,
        cost: 0.4,
        saved: 0.1,
        requests: 1,
        has_unknown_cost: false,
    };
    let today = usage_store::today_key();
    let data = Data {
        by_model: History::from([(
            today.clone(),
            BTreeMap::from([(
                "harness/claude-acp/claude-opus-5-5".to_owned(),
                used.clone(),
            )]),
        )]),
        days: BTreeMap::from([(today, used)]),
        found: BTreeSet::from(["codex-acp".to_owned()]),
    };
    show(&page, Some(data), cx);
}
