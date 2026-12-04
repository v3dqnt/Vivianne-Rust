//! The right side of the Timeline: the picked file's diff, whichever list it came from (a moment, a commit, the
//! working tree), or the word that says why there is none.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::diff::Diff;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, div, px};

use super::{ChangesPage, Picked, Selection};
use vivianne_ui_base::panels::history::diff::{self, Pick};
use crate::diff_view::diff_view;
use crate::muted;
use crate::theme::{self, color};

impl ChangesPage {
    pub(super) fn pick(&mut self, picked: Picked, cx: &mut Context<Self>) {
        self.select(Selection::Moment(picked), cx);
    }

    /// Picks a file and reads its diff off the UI thread.
    pub(super) fn select(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.selected = Some(selection.clone());
        self.diff = None;
        self.note = None;
        let (recording, root) = (self.recording.clone(), self.root.clone());
        // A working-tree file is read as the part of it that is not yet committed: the staged part only when that
        // is all there is.
        let staged = match &selection {
            Selection::Work { path } => self
                .git
                .work
                .iter()
                .find(|f| f.path == *path)
                .is_some_and(|f| f.staged && !f.unstaged),
            _ => false,
        };
        let pick = match &selection {
            Selection::Moment(picked) => Pick::Moment(picked.file.clone()),
            Selection::Commit { hash, path } => Pick::Commit { hash: hash.clone(), path: path.clone() },
            Selection::Work { path } => Pick::Work { path: path.clone(), staged },
        };
        let empty = diff::nothing_to_draw(&pick);
        let view = cx.entity().downgrade();
        crate::backend::run(
            cx,
            diff::read(recording, root, pick),
            move |made: Result<String, String>, cx| {
                view.update(cx, |page, cx| {
                    // Another file may have been picked meanwhile.
                    if page.selected.as_ref() != Some(&selection) {
                        return;
                    }
                    match made {
                        Ok(patch) => {
                            page.diff = diff_view(&patch, cx);
                            if page.diff.is_none() {
                                page.note = Some(empty.to_owned());
                            }
                        }
                        Err(why) => page.note = Some(why),
                    }
                    cx.notify();
                })
                .ok();
            },
        );
        cx.notify();
    }

    pub(super) fn detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::palette();
        let quiet = |said: &str| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(muted(said.to_owned()))
                .into_any_element()
        };
        // A history that cannot be read hides only the moments: a commit's or the working tree's diff still shows.
        let of_git = matches!(
            self.selected,
            Some(Selection::Commit { .. } | Selection::Work { .. })
        );
        if let Some(error) = self.unreadable.as_ref().filter(|_| !of_git) {
            return quiet(error);
        }
        let nothing_else = self.git.read && self.git.commits.is_empty() && self.git.work.is_empty();
        if self.upto.is_some() && self.moments.is_empty() && nothing_else {
            return quiet("Nothing has changed since this history started.");
        }
        let Some(selected) = &self.selected else {
            return quiet("Pick a file to see what changed.");
        };
        let thread = match selected {
            Selection::Moment(picked) => picked.thread.clone(),
            _ => None,
        };
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(7.0))
            .border_b_1()
            .border_color(color(p.hairline))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(selected.path().to_owned()),
            )
            .children(thread.map(|thread| {
                Button::new("changes-open-chat")
                    .outline()
                    .xsmall()
                    .label("Open chat")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(super::ChangesEvent::OpenChat(thread.clone()));
                    }))
            }));
        let body = match (&self.diff, &self.note) {
            (Some(diff), _) => Diff::new(diff)
                .header_visible(false)
                .soft_wrap(true)
                .size_full()
                .into_any_element(),
            (None, Some(note)) => quiet(note),
            (None, None) => quiet("Reading\u{2026}"),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
