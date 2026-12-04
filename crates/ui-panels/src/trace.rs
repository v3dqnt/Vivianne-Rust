//! The Trace tab: the open conversation as a ledger of turns, replies and tool calls, a strip of when each happened,
//! and an inspector for the one picked. What to list comes from `vivianne_runtime::query::trajectory`.
//!
//! Port of `ui-trajectory`.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Local};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Entity, ScrollStrategy, SharedString, Subscription,
    UniformListScrollHandle, Window, div, px, relative, uniform_list,
};
use vivianne_runtime::query::Query;
use vivianne_runtime::query::trajectory::{self, Kind, Line, Record, Span};

use vivianne_ui_base::focus::Reachable as _;
use vivianne_ui_base::text::plural;

use crate::theme::{self, color};

const REFRESH: Duration = Duration::from_secs(1);
const ROW: f32 = 24.0;

/// The conversation file as last read: when it changed, and whether a run owned it.
type Stamp = (SystemTime, bool);

pub struct TraceView {
    thread: Option<String>,
    running: bool,
    records: Rc<Vec<Record>>,
    spans: Rc<Vec<Span>>,
    lines: Rc<Vec<Line>>,
    seen: Option<Stamp>,
    folded: HashSet<u32>,
    calls: bool,
    selected: Option<usize>,
    /// Keeps the newest record in view until the person scrolls up.
    follow: bool,
    problem: Option<String>,
    search: Entity<InputState>,
    scroll: UniformListScrollHandle,
    _search: Subscription,
}

/// A time span as a person reads it.
#[must_use]
pub fn duration(ms: u64) -> String {
    match ms {
        0..1_000 => format!("{ms} ms"),
        1_000..60_000 => format!("{}.{} s", ms / 1_000, ms % 1_000 / 100),
        _ => format!("{}m {}s", ms / 60_000, ms % 60_000 / 1_000),
    }
}

fn clock(ms: u64) -> Option<String> {
    let at = DateTime::from_timestamp_millis(i64::try_from(ms).ok()?)?;
    Some(at.with_timezone(&Local).format("%H:%M:%S").to_string())
}

fn tint(record: &Record) -> u32 {
    if record.failed {
        return theme::palette().danger;
    }
    match record.kind {
        Kind::User => theme::palette().accent_text,
        Kind::Assistant => theme::palette().success,
        Kind::Tool => theme::palette().warning,
        Kind::Context | Kind::Checkpoint => theme::palette().ink_subtle,
    }
}

/// Reads the conversation if its file changed since `seen`. `None`: nothing changed.
#[allow(clippy::type_complexity)]
fn read(
    query: &Query,
    thread: &str,
    running: bool,
    seen: Option<Stamp>,
) -> Option<(Option<Stamp>, Result<Vec<Record>, String>)> {
    let file = query.dir().join(format!("{thread}.json"));
    let Ok(changed) = std::fs::metadata(&file).and_then(|m| m.modified()) else {
        // Never saved: an empty trace, not a failure.
        return Some((None, Ok(Vec::new())));
    };
    if seen == Some((changed, running)) {
        return None;
    }
    let records = query
        .read_thread(thread)
        .map(|saved| trajectory::records(&saved.history, running))
        .map_err(|error| error.to_string());
    Some((Some((changed, running)), records))
}

impl TraceView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the trace"));
        let typed = cx.subscribe(&search, |view, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                view.relist(cx);
            }
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if !vivianne_ui_base::perf::window_active() {
                    continue;
                }
                if this.update(cx, TraceView::load).is_err() {
                    return;
                }
            }
        })
        .detach();
        Self {
            thread: None,
            running: false,
            records: Rc::default(),
            spans: Rc::default(),
            lines: Rc::default(),
            seen: None,
            folded: HashSet::new(),
            calls: true,
            selected: None,
            follow: true,
            problem: None,
            search,
            scroll: UniformListScrollHandle::new(),
            _search: typed,
        }
    }

    /// Which conversation to show, and whether a run is working in it.
    pub fn set_thread(&mut self, thread: Option<String>, running: bool, cx: &mut Context<Self>) {
        let other = self.thread != thread;
        if !other && self.running == running {
            return;
        }
        self.running = running;
        if other {
            self.thread = thread;
            self.seen = None;
            self.folded.clear();
            self.selected = None;
            self.follow = true;
            self.show(Vec::new(), cx);
        }
        self.load(cx);
    }

    /// Reads off the UI thread.
    fn load(&mut self, cx: &mut Context<Self>) {
        let Some(thread) = self.thread.clone() else {
            return;
        };
        let (running, seen) = (self.running, self.seen);
        let asked = thread.clone();
        let found = cx.background_executor().spawn(async move {
            match Query::standard() {
                Ok(query) => read(&query, &asked, running, seen),
                Err(error) => Some((None, Err(error.to_string()))),
            }
        });
        cx.spawn(async move |this, cx| {
            let Some((stamp, records)) = found.await else {
                return;
            };
            this.update(cx, |view, cx| {
                // The person may have moved to another thread meanwhile.
                if view.thread.as_deref() != Some(thread.as_str()) {
                    return;
                }
                view.seen = stamp;
                match records {
                    Ok(records) => {
                        view.problem = None;
                        if *view.records != records {
                            view.show(records, cx);
                        }
                    }
                    Err(why) => {
                        view.problem = Some(why);
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    fn show(&mut self, records: Vec<Record>, cx: &mut Context<Self>) {
        self.records = Rc::new(records);
        self.selected = self.selected.filter(|&i| i < self.records.len());
        self.restrip();
        self.relist(cx);
    }

    /// The turn the timing strip shows: the picked record's, else the newest.
    fn strip_turn(&self) -> u32 {
        self.selected
            .and_then(|i| self.records.get(i))
            .or_else(|| self.records.last())
            .map_or(0, |r| r.turn)
    }

    fn restrip(&mut self) {
        self.spans = Rc::new(trajectory::spans(&self.records, self.strip_turn()));
    }

    fn relist(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value();
        self.lines = Rc::new(trajectory::lines(
            &self.records,
            &self.folded,
            self.calls,
            &query,
        ));
        if self.follow && !self.lines.is_empty() {
            self.scroll
                .scroll_to_item(self.lines.len() - 1, ScrollStrategy::Top);
        }
        cx.notify();
    }

    /// Picks a record from the strip or the list, unfolding its turn and bringing it into view.
    fn select(&mut self, record: usize, reveal: bool, cx: &mut Context<Self>) {
        self.selected = Some(record);
        self.restrip();
        self.follow = false;
        if reveal {
            if let Some(turn) = self.records.get(record).map(|r| r.turn) {
                self.folded.remove(&turn);
            }
            self.relist(cx);
            if let Some(line) = self.lines.iter().position(|l| *l == Line::Record(record)) {
                self.scroll.scroll_to_item(line, ScrollStrategy::Center);
            }
        }
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let turns: HashSet<u32> = self.records.iter().map(|r| r.turn).collect();
        let all_folded = !turns.is_empty() && turns.is_subset(&self.folded);
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.0))
            .child(
                Button::new("trace-fold")
                    .ghost()
                    .xsmall()
                    .label(if all_folded {
                        "Open turns"
                    } else {
                        "Fold turns"
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.folded = if all_folded {
                            HashSet::new()
                        } else {
                            turns.clone()
                        };
                        view.relist(cx);
                    })),
            )
            .child(
                Button::new("trace-calls")
                    .ghost()
                    .xsmall()
                    .selected(!self.calls)
                    .label(if self.calls {
                        "Hide calls"
                    } else {
                        "Show calls"
                    })
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.calls = !view.calls;
                        view.relist(cx);
                    })),
            )
            .when(!self.follow, |bar| {
                bar.child(
                    Button::new("trace-follow")
                        .ghost()
                        .xsmall()
                        .label("Follow newest")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.follow = true;
                            view.relist(cx);
                        })),
                )
            })
            .child(
                div()
                    .w_full()
                    .child(Input::new(&self.search).small().cleanable(true)),
            )
    }

    /// When things happened, in real time: a reply's wait is the fainter part before it.
    fn strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .h(px(28.0))
            .w_full()
            .rounded(px(6.0))
            .bg(color(theme::palette().surface_1))
            .children(self.spans.iter().filter_map(|span| {
                let record = self.records.get(span.record)?;
                let index = span.record;
                let waited = if span.width > 0.0 {
                    span.waited / span.width
                } else {
                    0.0
                };
                let label = SharedString::from(format!(
                    "{} {}",
                    record.name,
                    record.took_ms.map(duration).unwrap_or_default()
                ));
                Some(
                    div()
                        .id(("trace-span", index))
                        .absolute()
                        .top(px(if record.kind == Kind::Tool { 14.0 } else { 3.0 }))
                        .h(px(11.0))
                        .left(relative(span.start.min(0.995)))
                        .w(relative(span.width.max(0.005)))
                        .bg(color(tint(record)))
                        .when(self.selected == Some(index), |bar| {
                            bar.border_1().border_color(color(theme::palette().ink))
                        })
                        .child(
                            div()
                                .h_full()
                                .w(relative(waited))
                                .bg(color(theme::palette().surface_3)),
                        )
                        .reachable()
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(label.clone())
                                .build(window, cx)
                        })
                        .on_click(cx.listener(move |view, _, _, cx| view.select(index, true, cx))),
                )
            }))
    }

    fn row(&self, line: Line, cx: &mut Context<Self>) -> AnyElement {
        let base = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(ROW))
            .w_full()
            .px(px(4.0))
            .rounded(px(5.0));
        match line {
            Line::Turn { turn, records } => {
                let folded = self.folded.contains(&turn);
                let title = if turn == 0 {
                    "Before the first message".to_owned()
                } else {
                    format!("Turn {turn}")
                };
                base.id(("trace-turn", turn as usize))
                    .text_color(color(theme::palette().ink_muted))
                    .child(if folded { "▸" } else { "▾" })
                    .child(format!("{title} · {records} records"))
                    .reachable_list()
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if !view.folded.remove(&turn) {
                            view.folded.insert(turn);
                        }
                        view.relist(cx);
                    }))
                    .into_any_element()
            }
            Line::Record(index) => {
                let Some(record) = self.records.get(index) else {
                    return base.into_any_element();
                };
                let state = if record.failed {
                    "failed".to_owned()
                } else if record.running {
                    "running".to_owned()
                } else {
                    record.took_ms.map(duration).unwrap_or_default()
                };
                base.id(("trace-record", index))
                    .when(self.selected == Some(index), |row| {
                        row.bg(color(theme::palette().surface_2))
                    })
                    .child(
                        div()
                            .flex_none()
                            .w(px(74.0))
                            .truncate()
                            .text_color(color(tint(record)))
                            .child(record.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(color(theme::palette().ink))
                            .child(record.summary.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::rem(theme::TEXT_XS))
                            .text_color(color(theme::palette().ink_subtle))
                            .child(state),
                    )
                    .reachable_list()
                    .on_click(cx.listener(move |view, _, _, cx| view.select(index, false, cx)))
                    .into_any_element()
            }
        }
    }

    fn inspector(record: &Record, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut facts = vec![format!(
            "{} · turn {}, step {}",
            record.kind.label(),
            record.turn,
            record.step
        )];
        facts.extend(record.at.and_then(clock).map(|at| format!("at {at}")));
        facts.extend(record.took_ms.map(|ms| {
            let waits = if record.kind == Kind::Tool {
                " (with any wait for you)"
            } else {
                ""
            };
            format!("took {}{waits}", duration(ms))
        }));
        facts.extend(
            record
                .first_token_ms
                .map(|ms| format!("first token after {}", duration(ms))),
        );
        if record.images > 0 {
            facts.push(plural(record.images as u64, "image", "images"));
        }
        if record.files > 0 {
            facts.push(plural(record.files as u64, "file", "files"));
        }
        if record.failed {
            facts.push("failed".to_owned());
        } else if record.running {
            facts.push("still running".to_owned());
        }
        let block = |id: &'static str, title: &'static str, text: &str| {
            let copied = text.to_owned();
            (!text.is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(color(theme::palette().ink_muted))
                                    .child(title),
                            )
                            .child(Button::new(id).ghost().xsmall().label("Copy").on_click(
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copied.clone(),
                                    ));
                                },
                            )),
                    )
                    .child(
                        div()
                            .font_family(theme::MONO)
                            .text_size(theme::rem(theme::TEXT_XS))
                            .whitespace_normal()
                            .child(text.to_owned()),
                    )
            })
        };
        div()
            .id("trace-inspector")
            .h(px(240.0))
            .flex_none()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pt(px(6.0))
            .border_t_1()
            .border_color(color(theme::palette().hairline))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        div()
                            .text_color(color(theme::palette().ink))
                            .child(record.name.clone()),
                    )
                    .child(
                        Button::new("trace-close")
                            .ghost()
                            .xsmall()
                            .label("Close")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.selected = None;
                                view.restrip();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_color(color(theme::palette().ink_muted))
                    .child(facts.join(" · ")),
            )
            .children(block("trace-copy-in", "Input", &record.input))
            .children(block("trace-copy-out", "Output", &record.output))
    }
}

impl Render for TraceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(12.0))
            .pb(px(8.0));
        let note = |text: String| {
            div()
                .text_color(color(theme::palette().ink_muted))
                .child(text)
        };
        if let Some(why) = &self.problem {
            return page.child(note(format!("Couldn't read the conversation: {why}")));
        }
        if self.records.is_empty() {
            return page.child(note(
                "Nothing to trace yet. Send a message and it appears here.".to_owned(),
            ));
        }
        let lines = self.lines.clone();
        let list = uniform_list(
            "trace-lines",
            lines.len(),
            cx.processor(move |view, range: Range<usize>, _window, cx| {
                range
                    .filter_map(|i| view.lines.get(i).copied())
                    .map(|line| view.row(line, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .on_scroll(
            cx.listener(|view, event: &gpui_kit::ScrollEvent, window, cx| {
                // Scrolling up means: stop taking me to the newest.
                if view.follow && f32::from(event.delta.pixel_delta(window.line_height()).y) > 0.0 {
                    view.follow = false;
                    cx.notify();
                }
            }),
        )
        .flex_1()
        .min_h_0();
        let picked = self.selected.and_then(|i| self.records.get(i)).cloned();
        page.child(self.toolbar(cx))
            .child(
                div()
                    .text_size(theme::rem(theme::TEXT_XS))
                    .text_color(color(theme::palette().ink_subtle))
                    .child(format!("Timing of turn {}", self.strip_turn())),
            )
            .child(self.strip(cx))
            .when(lines.is_empty(), |page| {
                page.child(note("Nothing matches.".to_owned()))
            })
            .child(list)
            .children(picked.map(|record| Self::inspector(&record, cx)))
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
