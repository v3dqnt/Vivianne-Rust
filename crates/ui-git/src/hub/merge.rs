//! Squash and merge, or auto-merge, with the message shown first: agent credit lines taken out when that setting is
//! on, people kept, and editable. Since a merge cannot be undone, this panel is also the confirmation.

use std::path::Path;

use gpui_kit::base::input::TextareaState;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea};
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, FontWeight, Window, div, px};
use vivianne_runtime::source_control::merge::{self, Prepared};
use vivianne_runtime::source_control::settings;
use vivianne_ui_base::error::error_text;

use super::prs::Prs;
use super::{HubEvent, bordered, loading_with, textarea};
use crate::theme::{self, color};

/// The merge being looked at.
pub(super) struct Panel {
    number: i64,
    auto: bool,
    /// What GitHub said the merge would be, once read.
    prepared: Option<Result<Prepared, String>>,
    /// The editable message, made when the panel is first drawn with it.
    fields: Option<(Entity<InputState>, Entity<TextareaState>)>,
    busy: bool,
    problem: Option<String>,
}

impl Prs {
    /// Opens the panel for pull request `number` and reads the message it would merge with.
    pub(super) fn open_merge(&mut self, number: i64, auto: bool, cx: &mut Context<Self>) {
        let Ok(asked) = u64::try_from(number) else { return };
        self.merging = Some(Panel { number, auto, prepared: None, fields: None, busy: false, problem: None });
        let root = self.root_folder().to_owned();
        let view = cx.entity().downgrade();
        let read = async move {
            let strip = settings::effective(Path::new(&root)).remove_agent_credits;
            let mut prepared = merge::prepare(&root, asked).await?;
            if !strip && prepared.left_alone.is_none() {
                prepared.left_alone = Some("Removing agent credits is off for this project, so GitHub writes the message.");
            }
            Ok::<_, String>(prepared)
        };
        crate::backend::run(cx, read, move |found, cx| {
            view.update(cx, |this, cx| {
                if let Some(panel) = this.merging.as_mut().filter(|p| p.number == number) {
                    panel.prepared = Some(found);
                    cx.notify();
                }
            })
            .ok();
        });
        cx.notify();
    }

    /// Makes the editable fields, which need the window.
    pub(super) fn fill_merge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = &self.merging else { return };
        let Some(Ok(prepared)) = &panel.prepared else { return };
        if panel.fields.is_some() || prepared.left_alone.is_some() {
            return;
        }
        let (headline, body) = (prepared.draft.headline.clone(), prepared.draft.body.clone());
        let title = cx.new(|cx| InputState::new(window, cx).default_value(headline));
        let text = textarea(6, "Commit message", window, cx);
        text.update(cx, |state, cx| state.set_value(body, window, cx));
        if let Some(panel) = self.merging.as_mut() {
            panel.fields = Some((title, text));
        }
    }

    fn confirm_merge(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.merging.as_mut() else { return };
        let Some(Ok(prepared)) = &mut panel.prepared else { return };
        if let Some((title, body)) = &panel.fields {
            prepared.draft.headline = title.read(cx).value().to_string();
            prepared.draft.body = body.read(cx).value().to_string();
        }
        // The panel keeps its own copy until GitHub answers.
        let send = prepared.clone();
        panel.busy = true;
        panel.problem = None;
        let (number, auto) = (panel.number, panel.auto);
        let root = self.root_folder().to_owned();
        let view = cx.entity().downgrade();
        crate::backend::run(cx, async move { merge::merge(&root, &send, auto).await }, move |done, cx| {
            view.update(cx, |this, cx| {
                match done {
                    Ok(said) => {
                        this.merging = None;
                        this.merged_said = Some((number, said));
                        this.refresh_picked(number, cx);
                        cx.emit(HubEvent::Changed);
                    }
                    Err(why) => {
                        if let Some(panel) = this.merging.as_mut() {
                            panel.busy = false;
                            panel.problem = Some(why);
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    /// The panel and what the last merge said, for pull request `number`.
    pub(super) fn merge_panel(&self, number: i64, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = theme::palette();
        let muted = |said: String| div().text_color(color(p.ink_muted)).child(said).into_any_element();
        let mut shown = Vec::new();
        if let Some((_, said)) = self.merged_said.as_ref().filter(|(n, _)| *n == number) {
            shown.push(muted(said.clone()));
        }
        let Some(panel) = self.merging.as_ref().filter(|m| m.number == number) else { return shown };
        let what = if panel.auto { "Enable auto-merge (squash)" } else { "Squash and merge" };
        shown.push(div().font_weight(FontWeight::SEMIBOLD).child(what).into_any_element());
        let cancel = Button::new("merge-cancel").ghost().small().label("Cancel").on_click(cx.listener(|this, _, _, cx| {
            this.merging = None;
            cx.notify();
        }));
        let ready = match &panel.prepared {
            None => {
                shown.push(loading_with("Reading the pull request…"));
                false
            }
            Some(Err(why)) => {
                shown.push(error_text(why.clone()).into_any_element());
                false
            }
            Some(Ok(prepared)) => {
                if let Some(why) = prepared.left_alone {
                    shown.push(muted(why.to_owned()));
                } else {
                    shown.push(muted(format!(
                        "Removed {}. People who wrote or were credited in the commits stay as co-authors.",
                        vivianne_ui_base::text::plural(u64::try_from(prepared.draft.removed).unwrap_or(0), "agent credit line", "agent credit lines")
                    )));
                    if let Some((title, body)) = &panel.fields {
                        shown.push(Input::new(title).small().into_any_element());
                        shown.push(bordered(Textarea::new(body).appearance(false)).into_any_element());
                    }
                }
                if panel.auto {
                    shown.push(muted("The message is fixed when auto-merge is turned on: later commits are not in it.".to_owned()));
                }
                true
            }
        };
        if let Some(why) = &panel.problem {
            shown.push(error_text(why.clone()).into_any_element());
        }
        let confirm = Button::new("merge-confirm")
            .primary()
            .small()
            .label(if panel.busy { "Working…" } else { what })
            .disabled(!ready || panel.busy)
            .on_click(cx.listener(|this, _, _, cx| this.confirm_merge(cx)));
        shown.push(div().flex().gap(px(8.0)).child(confirm).child(cancel).into_any_element());
        shown
    }
}
