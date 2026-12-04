//! The workspace's own pages (Inbox, Issues, Reviews) and moving to another workspace. A workspace is the folder
//! the app is working in.

use std::path::PathBuf;

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, Window, div, px};

use super::{AppView, Page};
use crate::git::{GitView, HubEvent, Issues, Prs};
use crate::theme::{self, color};

impl AppView {
    pub(super) fn show_inbox(&mut self, cx: &mut Context<Self>) {
        self.page = Page::Inbox;
        cx.notify();
    }

    /// The issues of the folder's repository. Made when first shown, and again for another workspace.
    pub(super) fn show_issues(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.views.issues.is_none() {
            let root = self.workspace.display().to_string();
            let issues = cx.new(|cx| Issues::new(root, window, cx));
            let events = cx.subscribe(&issues, Self::on_github);
            self.views.issues = Some((issues, events));
        }
        self.page = Page::Issues;
        cx.notify();
    }

    /// The pull requests of the folder's repository, with their checks and reviews.
    pub(super) fn show_reviews(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.views.reviews.is_none() {
            let root = self.workspace.display().to_string();
            let reviews = cx.new(|cx| Prs::new(root, window, cx));
            let events = cx.subscribe(&reviews, Self::on_github);
            self.views.reviews = Some((reviews, events));
        }
        self.page = Page::Reviews;
        cx.notify();
    }

    /// The Reviews page with this pull request picked.
    pub(super) fn open_pull_request(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.show_reviews(window, cx);
        if let Some((reviews, _)) = &self.views.reviews {
            reviews.update(cx, |reviews, cx| reviews.select(number, cx));
        }
    }

    fn on_github<T: 'static>(
        &mut self,
        _from: Entity<T>,
        event: &HubEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            HubEvent::Changed => self.views.git.update(cx, GitView::refresh_github),
            // The Git page says what the check out did, so it is shown.
            HubEvent::Checkout { branch, pr } => {
                let (branch, pr) = (branch.clone(), *pr);
                self.page = Page::Git;
                self.views
                    .git
                    .update(cx, |git, cx| git.check_out(branch, Some(pr), cx));
                cx.notify();
            }
        }
    }

    /// Moves to another folder's workspace.
    pub(super) fn show_workspace(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.browse_project(folder, window, cx);
        self.show_home(cx);
    }
}

/// Team chat is not built: the page says so rather than showing an empty list.
pub(super) fn inbox() -> AnyElement {
    let p = theme::palette();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .child(
            div()
                .text_size(theme::rem(theme::TEXT_LG))
                .child("Nothing here yet"),
        )
        .child(
            div()
                .text_size(theme::rem(theme::TEXT_SM))
                .text_color(color(p.ink_subtle))
                .child("Chat with a shared project's members isn't built yet."),
        )
        .into_any_element()
}
