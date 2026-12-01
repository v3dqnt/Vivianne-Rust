//! Above the message box: the conversation's background work (jobs, subagents, the task board) and what the newest
//! run changed, with Undo. Nothing is drawn while there is neither.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, px};

use super::{activity, muted};
use crate::theme::{self, color};

/// What it asks the app to do.
#[derive(Debug, Clone, Copy)]
pub enum DockEvent {
    /// Put the project back the way it was before the newest run.
    UndoLastRun,
}

impl gpui_kit::EventEmitter<DockEvent> for Dock {}

#[derive(Default)]
pub struct Dock {
    /// The active chat's jobs, subagents and task board.
    pub(super) activity: activity::State,
    /// What the newest run changed, with the means to undo it.
    changes: Option<vivianne_runtime::checkpoints::LastRun>,
    /// The same run per file with line counts; preferred over `changes` for what is listed.
    summary: Option<vivianne_runtime::changes::ChangesSummary>,
    open: bool,
}

impl Dock {
    /// Takes what the newest run changed, copying it only when it differs: this is asked at every frame. `true` when
    /// the dock must be drawn again.
    pub fn set_changes(
        &mut self,
        changes: Option<&vivianne_runtime::checkpoints::LastRun>,
        summary: Option<&vivianne_runtime::changes::ChangesSummary>,
    ) -> bool {
        let differs = self.changes.as_ref() != changes || self.summary.as_ref() != summary;
        if differs {
            self.changes = changes.cloned();
            self.summary = summary.cloned();
        }
        differs
    }

    /// The newest run's files with an Undo button, or nothing when it changed none.
    fn last_run(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        // Per file with line counts, and covering edits git does not see, when the recorder has the run.
        if let Some(summary) = self.summary.as_ref().filter(|s| s.total > 0) {
            return Some(self.summary_card(summary, cx));
        }
        let run = self.changes.as_ref().filter(|run| !run.files.is_empty())?;
        let undo = Button::new("undo-run")
            .ghost()
            .xsmall()
            .label("Undo")
            .tooltip("Put the project back the way it was before this run")
            .on_click(cx.listener(|_dock, _event, _window, cx| cx.emit(DockEvent::UndoLastRun)));
        let mut lines = Vec::new();
        lines.extend(run.files.iter().take(12).map(|(path, status)| {
            let hex = match status {
                'A' => theme::palette().success,
                'D' => theme::palette().danger,
                _ => theme::palette().accent_text,
            };
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(14.0))
                        .flex_none()
                        .font_family(theme::MONO)
                        .text_size(px(theme::TEXT_XS))
                        .text_color(color(hex))
                        .child(status.to_string()),
                )
                .child(div().min_w_0().truncate().child(path.clone()))
                .into_any_element()
        }));
        if run.files.len() > 12 {
            lines.push(muted(format!("and {} more", run.files.len() - 12)).into_any_element());
        }
        let title = format!(
            "Last run · {} {}",
            run.files.len(),
            if run.files.len() == 1 {
                "file"
            } else {
                "files"
            }
        );
        Some(section_with(&title, Some(undo.into_any_element()), lines).into_any_element())
    }

    /// The newest run as the recorder saw it: each file with `+added -deleted`. Undo is offered only while the
    /// checkpoints can undo it (a project in a repository).
    fn summary_card(
        &self,
        summary: &vivianne_runtime::changes::ChangesSummary,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        const SHOWN: usize = 12;
        let undo = self
            .changes
            .as_ref()
            .filter(|run| !run.files.is_empty())
            .map(|_| {
                Button::new("undo-run")
                    .ghost()
                    .xsmall()
                    .label("Undo")
                    .tooltip("Put the project back the way it was before this run")
                    .on_click(
                        cx.listener(|_dock, _event, _window, cx| cx.emit(DockEvent::UndoLastRun)),
                    )
                    .into_any_element()
            });
        let mut lines: Vec<gpui_kit::AnyElement> = summary
            .files
            .iter()
            .take(SHOWN)
            .map(|file| {
                let counts = if file.binary {
                    div()
                        .text_color(color(theme::palette().ink_muted))
                        .child("binary".to_owned())
                } else if file.oversized {
                    div()
                        .text_color(color(theme::palette().ink_muted))
                        .child("large".to_owned())
                } else {
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_color(color(theme::palette().success))
                                .child(format!("+{}", file.added)),
                        )
                        .child(
                            div()
                                .text_color(color(theme::palette().danger))
                                .child(format!("\u{2212}{}", file.deleted)),
                        )
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(64.0))
                            .flex_none()
                            .font_family(theme::MONO)
                            .text_size(px(theme::TEXT_XS))
                            .child(counts),
                    )
                    .child(div().min_w_0().truncate().child(file.display.clone()))
                    .into_any_element()
            })
            .collect();
        if summary.total > SHOWN {
            lines.push(muted(format!("and {} more", summary.total - SHOWN)).into_any_element());
        }
        let title = format!(
            "Last run \u{b7} {} {} \u{b7} +{} \u{2212}{}",
            summary.total,
            if summary.total == 1 { "file" } else { "files" },
            summary.added,
            summary.deleted
        );
        section_with(&title, undo, lines).into_any_element()
    }
}

/// A section with an action (a button) at the right of its title.
pub(super) fn section_with(
    title: &str,
    action: Option<gpui_kit::AnyElement>,
    lines: impl IntoIterator<Item = gpui_kit::AnyElement>,
) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .py(px(16.0))
        .border_t_1()
        .border_color(color(theme::palette().hairline))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(22.0))
                .child(theme::label(title))
                .children(action),
        )
        .children(lines)
}

impl Render for Dock {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let running = self.running();
        let changed = self.summary.as_ref().map_or_else(
            || self.changes.as_ref().map_or(0, |run| run.files.len()),
            |summary| summary.total,
        );
        let work = self.activity_sections(cx);
        if work.is_empty() && changed == 0 {
            return div();
        }
        let mut said = Vec::new();
        if running > 0 {
            said.push(format!("{running} running"));
        }
        if changed > 0 {
            let files = if changed == 1 { "file" } else { "files" };
            said.push(format!("Last run changed {changed} {files}"));
        }
        if said.is_empty() {
            said.push("Background work".to_owned());
        }
        let open = self.open;
        let card = div()
            .w_full()
            .max_w(px(theme::COLUMN_MAX))
            .flex()
            .flex_col()
            .px(px(14.0))
            .py(px(4.0))
            .rounded(px(theme::RADIUS_SURFACE))
            .border_1()
            .border_color(color(theme::palette().hairline))
            .bg(color(theme::palette().surface_1))
            .text_size(px(theme::TEXT_SM))
            .child(
                div().flex().child(
                    Button::new("dock-toggle")
                        .ghost()
                        .xsmall()
                        .label(said.join(" \u{b7} "))
                        .dropdown_caret(true)
                        .on_click(cx.listener(|dock, _event, _window, cx| {
                            dock.open = !dock.open;
                            cx.notify();
                        })),
                ),
            )
            .when(open, |card| {
                card.child(
                    div()
                        .id("dock-details")
                        .max_h(px(260.0))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(work)
                        .children(self.last_run(cx)),
                )
            });
        div().w_full().flex().justify_center().child(card)
    }
}
