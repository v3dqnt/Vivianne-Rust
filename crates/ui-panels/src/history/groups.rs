//! The rows of pull requests on the Timeline. A merge commit whose subject names a pull request is one group row; opened, it lists
//! the pull request's own commits and then the merge itself, and those commits are not also listed loose. A squash or
//! rebase commit ("Fix thing (#12)") is a group of one: a normal row with the pull request's badge. Nothing here asks
//! the network: the number is in the subject, and the commits are what the merge brought in (`merge_branch_commits`).

use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, SharedString, div, px};
use vivianne_tools::git;
use vivianne_ui_base::counts::added_removed;
use vivianne_ui_base::focus::Reachable as _;
use vivianne_ui_base::text::plural;
use vivianne_ui_base::tip::clipped;

use super::commits::{pr_button, quick_actions};
use super::ChangesPage;
use vivianne_ui_base::panels::history::timeline::ago;
use vivianne_ui_base::panels::history::groups::{Group, Plan, open_by_default, title};
use crate::muted;
use crate::theme::{self, color};

impl ChangesPage {
    /// The row of a commit that heads a group, or an ordinary commit row.
    pub(super) fn timeline_commit(
        &self,
        index: usize,
        plan: &Plan,
        now: u64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match plan.groups.get(&index) {
            Some(group) => self.group_row(group, now, cx),
            None => self.commit_row(index, now, cx),
        }
    }

    /// One pull request: its head, and its commits and the merge when it is open.
    fn group_row(&self, group: &Group, now: u64, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::palette();
        let merge = &self.git.commits[group.head];
        let by_default = open_by_default(group);
        let open = self
            .git
            .groups_open
            .get(&merge.hash)
            .copied()
            .unwrap_or(by_default);
        let at = group.head;
        let when = git::time::epoch(&merge.date)
            .and_then(|secs| u64::try_from(secs).ok())
            .map_or_else(String::new, |secs| ago(secs * 1000, now));
        let stat = self.git.stats.get(&merge.hash);
        let files = stat.map_or_else(String::new, |s| {
            format!(" \u{b7} {}", plural(u64::from(s.files), "file", "files"))
        });
        let hash = merge.hash.clone();
        let head = div()
            .id(("pr-group", at))
            .flex_1()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(6.0))
            .px(px(8.0))
            .py(px(7.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .cursor_pointer()
            .active(crate::theme::pressed)
            .reachable_list()
            .on_click(cx.listener(move |page, _, _, cx| {
                let was = page
                    .git
                    .groups_open
                    .get(&hash)
                    .copied()
                    .unwrap_or(by_default);
                page.git.groups_open.insert(hash.clone(), !was);
                cx.notify();
            }))
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(px(13.0))
                .text_color(color(p.ink_subtle)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        clipped(
                            format!("pr-group-title-{at}"),
                            format!(
                                "Pull request #{} \u{b7} {}",
                                group.number,
                                title(&merge.message)
                            ),
                        )
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color(p.ink)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .text_size(theme::rem(theme::TEXT_XS))
                            .text_color(color(p.ink_subtle))
                            .child(clipped(
                                format!("pr-group-meta-{at}"),
                                format!("{when}{files}"),
                            ))
                            .children(stat.map(|s| added_removed(s.added, s.removed))),
                    ),
            );
        let name = SharedString::from(format!("pr-group-{at}"));
        let top = div()
            .id(("pr-group-row", at))
            .relative()
            .group(name.clone())
            .rounded(px(theme::RADIUS_CONTROL))
            .hover(|style| style.bg(color(theme::palette().surface_2)))
            .child(div().flex().child(head))
            .child(
                quick_actions(format!("pr-group-actions-{at}"), name)
                    .child(pr_button(("pr-group-open", at), group.number, cx)),
            );
        let inside = open.then(|| {
            div()
                .flex()
                .flex_col()
                .pl(px(12.0))
                .children(group.members.iter().map(|&i| self.commit_row(i, now, cx)))
                .children((group.hidden > 0).then(|| {
                    div().px(px(8.0)).py(px(4.0)).child(muted(format!(
                        "{} not shown",
                        plural(group.hidden as u64, "more commit", "more commits")
                    )))
                }))
                .child(self.commit_row(group.head, now, cx))
        });
        div()
            .flex()
            .flex_col()
            .child(top)
            .children(inside)
            .into_any_element()
    }
}
