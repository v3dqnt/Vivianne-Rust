//! One project's page: what it says about itself, and what you can do about joining it.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div, px};
use vivianne_projects::membership::Status;
use vivianne_projects::model::{JoinPolicy, Lifecycle};
use vivianne_projects::wire::Listing;

use super::{ExploreView, Open};
use crate::theme::{self, color};

/// What joining takes, said plainly.
pub fn joining(policy: JoinPolicy) -> &'static str {
    match policy {
        JoinPolicy::Open => "Anyone signed in may join.",
        JoinPolicy::Approval => "A maintainer approves each request.",
        JoinPolicy::InviteOnly => "By invitation only.",
        JoinPolicy::Closed => "Not taking new members.",
    }
}

fn section(title: &'static str, text: &str) -> Option<AnyElement> {
    (!text.trim().is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(div().text_color(color(theme::MUTED)).child(title))
            .child(
                div()
                    .whitespace_normal()
                    .text_color(color(theme::TEXT))
                    .child(text.to_owned()),
            )
            .into_any_element()
    })
}

impl ExploreView {
    pub(super) fn project_page(
        &self,
        open: &Open,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let listing: &Listing = &open.listing;
        let facts = [
            Some(listing.slug.clone()),
            Some(listing.about.category.clone()).filter(|c| !c.is_empty()),
            Some(listing.about.tags.join(", ")).filter(|t| !t.is_empty()),
            (listing.lifecycle == Lifecycle::Archived).then(|| "archived".to_owned()),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div().flex().child(
                    Button::new("explore-back")
                        .ghost()
                        .small()
                        .icon(IconName::Undo2)
                        .label("All projects")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.open = None;
                            view.problem = None;
                            cx.notify();
                        })),
                ),
            )
            .child(
                div()
                    .text_size(px(18.0))
                    .text_color(color(theme::TEXT))
                    .child(listing.name.clone()),
            )
            .child(
                div()
                    .text_color(color(theme::FAINT))
                    .child(facts.into_iter().flatten().collect::<Vec<_>>().join(" · ")),
            )
            .children(section("Summary", &listing.summary))
            .children(section("About", &listing.about.description))
            .children(section("How to contribute", &listing.about.guidance))
            .child(
                div()
                    .text_color(color(theme::MUTED))
                    .child(joining(listing.join_policy)),
            )
            .child(self.membership(open, cx))
    }

    /// Where you stand with this project, and the one thing you can do next.
    fn membership(&self, open: &Open, cx: &mut Context<Self>) -> AnyElement {
        let note = |text: String| {
            div()
                .text_color(color(theme::MUTED))
                .child(text)
                .into_any_element()
        };
        if self.user.is_none() {
            return note("Add your token under Connection to ask to join.".to_owned());
        }
        let Some(standing) = &open.standing else {
            return note("Loading…".to_owned());
        };
        if let Some(request) = &standing.request {
            let id = request.id.clone();
            return div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(note("Your request to join is waiting.".to_owned()))
                .child(
                    Button::new("explore-withdraw")
                        .outline()
                        .small()
                        .label("Withdraw")
                        .on_click(cx.listener(move |view, _, _, cx| view.withdraw(id.clone(), cx))),
                )
                .into_any_element();
        }
        let role = standing
            .role
            .map(|r| format!("{r:?}").to_lowercase())
            .unwrap_or_default();
        match standing.status {
            Some(Status::Active) => return note(format!("You are a member ({role}).")),
            Some(Status::Suspended) => return note("Your membership is suspended.".to_owned()),
            Some(Status::Invited) => {
                let id = open.listing.id.clone();
                return div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(note(format!("You are invited as {role}.")))
                    .child(
                        Button::new("explore-accept")
                            .primary()
                            .small()
                            .label("Accept invitation")
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.accept(id.clone(), cx)),
                            ),
                    )
                    .into_any_element();
            }
            Some(Status::Removed) | None => {}
        }
        let takes_requests = matches!(
            open.listing.join_policy,
            JoinPolicy::Open | JoinPolicy::Approval
        ) && open.listing.lifecycle == Lifecycle::Active;
        if !takes_requests {
            return note("You can't ask to join this project.".to_owned());
        }
        let label = if open.listing.join_policy == JoinPolicy::Open {
            "Join"
        } else {
            "Ask to join"
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(Input::new(&self.note))
            .child(
                div().flex().child(
                    Button::new("explore-join")
                        .primary()
                        .small()
                        .label(label)
                        .on_click(cx.listener(|view, _, _, cx| view.join(cx))),
                ),
            )
            .into_any_element()
    }
}
