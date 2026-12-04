//! Performance (Settings → Diagnostics): how smoothly the app is drawing, and what its background parts are doing.
//!
//! While this tab is open it asks for a new frame as soon as each one is drawn, so the numbers are the real pace of
//! the window: on a 120 Hz screen a smooth app shows about 120 fps and frames under 8.3 ms. Closing the tab ends the
//! constant redrawing, so it costs nothing when it is not open.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, px};

use crate::theme::{self, color};
use vivianne_ui_base::panels::performance::{BUDGET_120, Grade, Summary, grade, log, summarise};

/// Frames drawn as bars.
const BARS: usize = 120;
/// The slowest frame the graph has room for, in milliseconds.
const GRAPH_MAX_MS: f32 = 33.3;
const GRAPH_HEIGHT: f32 = 56.0;

pub struct PerformanceView;

impl PerformanceView {
    /// Looks at the numbers twice a second while it is on screen (it is dropped with the tab's view).
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(500))
                    .await;
                if !vivianne_ui_base::perf::window_active() {
                    continue;
                }
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self
    }
}

fn bar_color(ms: f32) -> u32 {
    match grade(ms) {
        Grade::Smooth => theme::palette().success,
        Grade::Fair => theme::palette().accent,
        Grade::Slow => theme::palette().danger,
    }
}

fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

impl Render for PerformanceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The numbers are the whole window's: the root view records every frame it draws. This tab only looks, and
        // looks again soon, so it keeps up while the app is being used.
        let _ = window;
        let continuous = crate::perf::continuous();
        let frames: Vec<f32> = crate::perf::intervals();
        let summary: Option<Summary> = summarise(&frames);
        let muted = |text: String| {
            div()
                .text_size(theme::rem(12.0))
                .text_color(color(theme::palette().ink_muted))
                .child(text)
        };

        let headline = summary
            .as_ref()
            .map_or_else(|| "measuring…".to_owned(), |s| format!("{:.0} fps", s.fps));
        let detail = summary.as_ref().map_or_else(String::new, |s| {
            format!(
                "average {:.1} ms · 99% under {:.1} ms · worst {:.1} ms",
                s.average_ms, s.p99_ms, s.worst_ms
            )
        });
        let budgets = summary.as_ref().map_or_else(String::new, |s| {
            format!(
                "on time for 60 Hz {} · 120 Hz {} · 144 Hz {}",
                percent(s.within_60),
                percent(s.within_120),
                percent(s.within_144)
            )
        });

        let recent = frames.len().saturating_sub(BARS);
        let bars = frames[recent..].iter().map(|ms| {
            let height = (ms.min(GRAPH_MAX_MS) / GRAPH_MAX_MS * GRAPH_HEIGHT).max(1.0);
            div()
                .w(px(2.0))
                .h(px(height))
                .flex_none()
                .bg(color(bar_color(*ms)))
        });
        // The line for the 120 Hz budget, drawn across the graph.
        let budget_line = (BUDGET_120 / GRAPH_MAX_MS * GRAPH_HEIGHT).round();

        let log_rows = log().into_iter().map(|e| {
            div()
                .flex()
                .gap(px(8.0))
                .font_family(theme::MONO)
                .text_size(theme::rem(11.0))
                .child(
                    div()
                        .flex_none()
                        .text_color(color(theme::palette().ink_muted))
                        .child(e.time),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(44.0))
                        .text_color(color(theme::palette().accent_text))
                        .child(e.category),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_color(color(theme::palette().ink))
                        .child(e.text),
                )
        });

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .px(px(20.0))
            .py(px(14.0))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().text_size(theme::rem(26.0)).text_color(color(theme::palette().ink)).child(headline))
                    .child(muted(detail))
                    .child(muted(budgets)),
            )
            .child(
                div()
                    .relative()
                    .h(px(GRAPH_HEIGHT))
                    .w_full()
                    .flex()
                    .items_end()
                    .gap(px(0.0))
                    .overflow_hidden()
                    .child(div().absolute().left_0().right_0().bottom(px(budget_line)).h(px(1.0)).bg(color(theme::palette().hairline_strong)))
                    .children(bars),
            )
            .child(muted("Bars are frame times of the whole window as you use it; the line is the 120 Hz budget (8.3 ms). The app draws only when something changes, so idle shows nothing.".to_owned()))
            .child(
                div().flex().gap(px(8.0)).child(
                    Button::new("debug-continuous")
                        .outline()
                        .label(if continuous { "Stop redrawing" } else { "Redraw continuously" })
                        .on_click(cx.listener(move |_view, _e, window, cx| {
                            crate::perf::set_continuous(!crate::perf::continuous());
                            window.refresh();
                            cx.notify();
                        })),
                ).child(
                    Button::new("debug-reset").ghost().label("Reset").on_click(cx.listener(|_view, _e, _w, cx| {
                        crate::perf::reset();
                        cx.notify();
                    })),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_color(color(theme::palette().ink)).child("Log"))
                    .child(
                        Button::new("debug-clear")
                            .ghost()
                            .label("Clear")
                            .on_click(cx.listener(|_view, _e, _w, cx| {
                                vivianne_ui_base::panels::performance::clear_log();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("debug-log")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .overflow_y_scroll()
                    .children(log_rows),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_grade_of_frame_has_its_colour() {
        assert_eq!(bar_color(8.0), theme::palette().success);
        assert_eq!(bar_color(15.0), theme::palette().accent);
        assert_eq!(bar_color(40.0), theme::palette().danger);
    }
}
