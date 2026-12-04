//! The pages the app can show: what each is called, which the sidebar lists, and what each draws. A new page is
//! added here.

use gpui_kit::component::{Icon, IconName};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div};

use super::{AppView, workspace};
use crate::theme::{self, color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Home,
    /// Messages for the workspace.
    Inbox,
    /// The repository's issues.
    Issues,
    /// The repository's pull requests.
    Reviews,
    /// The project's edit history and its files.
    Changes,
    /// The trace of a chat, by its index in `AppView::threads`.
    Trace(usize),
    /// The project's repository.
    Git,
    /// Working on the project with a partner.
    Pair,
    /// Shared projects on the service.
    Explore,
    /// What the agents and models have used.
    Usage,
    /// Index into `AppView::threads`.
    Thread(usize),
}

/// A page the sidebar lists.
pub(super) struct Listed {
    pub page: Page,
    pub id: &'static str,
    pub icon: Icon,
}

/// The sidebar's pages, in the order it shows them.
pub(super) fn listed() -> [Listed; 5] {
    let drawn = |path| Icon::empty().path(path);
    let row = |page, id, icon| Listed { page, id, icon };
    [
        row(Page::Inbox, "sidebar-inbox", Icon::new(IconName::Inbox)),
        row(
            Page::Issues,
            "sidebar-issues",
            drawn("icons/circle-dot.svg"),
        ),
        row(
            Page::Reviews,
            "sidebar-reviews",
            drawn("icons/git-pull-request.svg"),
        ),
        row(Page::Changes, "sidebar-changes", drawn("icons/clock.svg")),
        row(Page::Pair, "sidebar-pair", drawn("icons/users.svg")),
    ]
}

impl Page {
    /// What the sidebar and the strip over the page call it; a chat and Home name themselves.
    pub(super) fn name(self) -> Option<&'static str> {
        match self {
            Self::Inbox => Some("Inbox"),
            Self::Issues => Some("Issues"),
            Self::Reviews => Some("Reviews"),
            Self::Changes => Some("Changes"),
            Self::Pair => Some("Pair"),
            Self::Usage => Some("Usage"),
            Self::Trace(_) => Some("Trace"),
            Self::Home | Self::Git | Self::Explore | Self::Thread(_) => None,
        }
    }

    /// Whether the strip over the page says its name: Pair and Usage have their own headings.
    pub(super) fn named_above(self) -> Option<&'static str> {
        self.name()
            .filter(|_| !matches!(self, Self::Pair | Self::Usage))
    }
}

impl AppView {
    /// Goes to a page the sidebar lists.
    pub(super) fn go(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        match page {
            Page::Inbox => self.show_inbox(cx),
            Page::Issues => self.show_issues(window, cx),
            Page::Reviews => self.show_reviews(window, cx),
            Page::Changes => self.show_changes(cx),
            Page::Pair => self.open_pair(cx),
            Page::Usage => self.show_usage(cx),
            // The rest are reached from somewhere that knows what to open.
            Page::Home | Page::Git | Page::Explore | Page::Trace(_) | Page::Thread(_) => {}
        }
    }

    pub(super) fn body(&self) -> gpui_kit::AnyElement {
        match self.page {
            Page::Home => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.views.home.clone())
                .into_any_element(),
            Page::Inbox => div()
                .flex_1()
                .min_h_0()
                .child(workspace::inbox())
                .into_any_element(),
            Page::Issues => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.views.issues.as_ref().map(|(view, _)| view.clone()))
                .into_any_element(),
            Page::Reviews => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.views.reviews.as_ref().map(|(view, _)| view.clone()))
                .into_any_element(),
            Page::Changes => div()
                .flex_1()
                .min_h_0()
                .child(self.views.changes.clone())
                .into_any_element(),
            Page::Trace(_) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(self.trace.clone())
                .into_any_element(),
            Page::Pair => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.views.pair.clone())
                .into_any_element(),
            Page::Git => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.views.git.clone())
                .into_any_element(),
            Page::Explore => div()
                .flex_1()
                .min_h_0()
                .bg(color(theme::palette().canvas))
                .child(self.explore.clone())
                .into_any_element(),
            Page::Usage => div()
                .flex_1()
                .min_h_0()
                .child(self.views.usage.clone())
                .into_any_element(),
            Page::Thread(index) => div()
                .flex_1()
                .min_h_0()
                .children(self.threads.get(index).map(|thread| thread.chat.clone()))
                .into_any_element(),
        }
    }
}
