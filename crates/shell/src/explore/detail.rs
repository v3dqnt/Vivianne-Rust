//! One project's page: its tabs, what it says about itself, your standing with it, and its settings.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::Input;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div, px};
use vivianne_projects::membership::Status;
use vivianne_projects::model::{JoinPolicy, Lifecycle, Visibility};
use vivianne_projects::permission::{Permission, Role, can};
use vivianne_projects::repository;

use super::ui::{card, chip, field, loading, muted, title, warning_chip};
use super::{ExploreView, Open, Section};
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

/// The record's repository, only when it is a name this app would have made: what a service sends is checked before
/// it is shown or used.
fn repository_of(open: &Open) -> Option<&str> {
    let name = open.record.as_ref()?.repository.as_deref()?;
    (repository::parse(name).as_deref() == Some(name)).then_some(name)
}

fn section(name: &'static str, text: &str) -> Option<AnyElement> {
    (!text.trim().is_empty()).then(|| {
        card()
            .child(field(
                name,
                div()
                    .whitespace_normal()
                    .text_color(color(theme::palette().ink))
                    .child(text.to_owned()),
            ))
            .into_any_element()
    })
}

/// Whether your standing in the open project allows `permission`.
pub fn allowed(open: &Open, permission: Permission) -> bool {
    let (Some(record), Some(standing)) = (&open.record, &open.standing) else {
        return false;
    };
    match (standing.role, standing.status) {
        (Some(role), Some(status)) => can(record, role, status, permission),
        _ => false,
    }
}

/// The tabs worth showing you.
pub fn sections(open: &Open) -> Vec<(Section, &'static str)> {
    let mut tabs = vec![(Section::Overview, "Overview")];
    if allowed(open, Permission::ReviewJoinRequests) {
        tabs.push((Section::Requests, "Requests"));
    }
    if allowed(open, Permission::ViewContent) {
        tabs.push((Section::People, "People"));
    }
    if allowed(open, Permission::EditSettings) || allowed(open, Permission::ChangeLifecycle) {
        tabs.push((Section::Settings, "Settings"));
    }
    if allowed(open, Permission::ManagePolicy) {
        tabs.push((Section::Activity, "Activity"));
    }
    tabs
}

/// One thing that can be done in Settings: what it is, and its button.
fn setting(what: &'static str, button: Button) -> GroupBox {
    card()
        .child(muted(what))
        .child(div().flex().child(button.small()))
}

impl ExploreView {
    pub(super) fn project_page(
        &self,
        open: &Open,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let listing = &open.listing;
        let state = match listing.lifecycle {
            Lifecycle::Draft => Some("not published"),
            Lifecycle::Archived => Some("archived"),
            Lifecycle::Suspended => Some("suspended"),
            Lifecycle::DeletionPending => Some("being deleted"),
            Lifecycle::Active | Lifecycle::Deleted => None,
        };
        let seen = if listing.visibility == Visibility::Public {
            "public"
        } else {
            "private"
        };
        let facts = std::iter::once(listing.about.category.clone())
            .chain(listing.about.tags.iter().cloned())
            .filter(|t| !t.is_empty())
            .map(chip);
        let chips = state
            .map(warning_chip)
            .into_iter()
            .chain(std::iter::once(chip(seen)))
            .chain(facts);
        let tabs = sections(open);
        let many = tabs.len() > 1;
        let order: Vec<Section> = tabs.iter().map(|(tab, _)| *tab).collect();
        let tab_bar = TabBar::new("explore-sections")
            .segmented()
            .selected_index(order.iter().position(|t| *t == open.section).unwrap_or(0))
            .on_click(cx.listener(move |view, index: &usize, _, cx| {
                if let Some(&tab) = order.get(*index) {
                    view.pick_section(tab, cx);
                }
            }))
            .children(tabs.into_iter().map(|(_, text)| Tab::new().label(text)));
        let body = match open.section {
            Section::Overview => self.overview(open, cx).into_any_element(),
            Section::Requests => Self::requests(open, cx).into_any_element(),
            Section::People => self.people(open, cx).into_any_element(),
            Section::Settings => self.settings(open, cx).into_any_element(),
            Section::Activity => Self::activity(open).into_any_element(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div().flex().child(
                    Button::new("explore-back")
                        .ghost()
                        .small()
                        .icon(IconName::ArrowLeft)
                        .label("All projects")
                        .on_click(cx.listener(|view, _, _, cx| view.back(cx))),
                ),
            )
            .child(title(listing.name.clone()))
            .child(div().flex().flex_wrap().gap(px(4.0)).children(chips))
            .when(many, |page| page.child(tab_bar))
            .child(body)
    }

    fn overview(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let listing = &open.listing;
        let draft =
            listing.lifecycle == Lifecycle::Draft && allowed(open, Permission::EditSettings);
        let offered = open.standing.as_ref().is_some_and(|s| s.offered_ownership);
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .when(draft, |page| {
                page.child(setting(
                    "Only you can see this project. Publish it when it's ready to be found.",
                    Button::new("explore-publish")
                        .primary()
                        .label("Publish…")
                        .on_click(cx.listener(|view, _, window, cx| view.publish(window, cx))),
                ))
            })
            .when(offered, |page| {
                page.child(setting(
                    "You've been offered ownership of this project.",
                    Button::new("explore-take-ownership")
                        .primary()
                        .label("Become the owner")
                        .on_click(cx.listener(|view, _, _, cx| view.accept_ownership(cx))),
                ))
            })
            .child(self.membership(open, cx))
            .children(repository_of(open).map(|name| muted(format!("Repository: {name}"))))
            .when(
                repository_of(open).is_none() && allowed(open, Permission::ConnectRepository),
                |page| page.child(muted("Link a repository in Settings.".to_owned())),
            )
            .children(section("Summary", &listing.summary))
            .children(section("About", &listing.about.description))
            .children(section("How to contribute", &listing.about.guidance))
    }

    /// Where you stand with this project, and the one thing you can do next.
    fn membership(&self, open: &Open, cx: &mut Context<Self>) -> AnyElement {
        let said = |text: String| card().child(muted(text));
        if self.user.is_none() {
            return said(format!(
                "{} Sign in to ask to join.",
                joining(open.listing.join_policy)
            ))
            .into_any_element();
        }
        let Some(standing) = &open.standing else {
            return loading("Loading…").into_any_element();
        };
        if let Some(request) = &standing.request {
            let id = request.id.clone();
            return said("Your request to join is waiting.".to_owned())
                .child(
                    div().flex().child(
                        Button::new("explore-withdraw")
                            .outline()
                            .small()
                            .label("Withdraw")
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.withdraw(id.clone(), cx)),
                            ),
                    ),
                )
                .into_any_element();
        }
        let role = standing.role.map(Role::label).unwrap_or_default();
        match standing.status {
            Some(Status::Active) => {
                let owner = standing.role == Some(Role::Owner);
                return said(format!("You are the {role} of this project."))
                    .when(!owner, |card| {
                        card.child(
                            div().flex().child(
                                Button::new("explore-leave")
                                    .ghost()
                                    .small()
                                    .label("Leave project…")
                                    .on_click(
                                        cx.listener(|view, _, window, cx| view.leave(window, cx)),
                                    ),
                            ),
                        )
                    })
                    .into_any_element();
            }
            Some(Status::Suspended) => {
                return said("Your membership is suspended.".to_owned()).into_any_element();
            }
            Some(Status::Invited) => {
                let id = open.listing.id.clone();
                return said(format!("You're invited to join as {role}."))
                    .child(
                        div().flex().child(
                            Button::new("explore-accept")
                                .primary()
                                .small()
                                .label("Accept invitation")
                                .on_click(
                                    cx.listener(move |view, _, _, cx| view.accept(id.clone(), cx)),
                                ),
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
            return said(joining(open.listing.join_policy).to_owned()).into_any_element();
        }
        let button = if open.listing.join_policy == JoinPolicy::Open {
            "Join"
        } else {
            "Ask to join"
        };
        said(joining(open.listing.join_policy).to_owned())
            .child(Input::new(&self.note))
            .child(
                div().flex().child(
                    Button::new("explore-join")
                        .primary()
                        .small()
                        .label(button)
                        .on_click(cx.listener(|view, _, _, cx| view.join(cx))),
                ),
            )
            .into_any_element()
    }

    /// The owner's field for the repository, with the one linked now.
    fn repository_setting(&self, open: &Open, cx: &mut Context<Self>) -> GroupBox {
        let linked = repository_of(open);
        card()
            .children(linked.map(|name| muted(format!("Linked to {name}"))))
            .child(field(
                "GitHub repository",
                Input::new(&self.repository_input),
            ))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("explore-link-repository")
                            .outline()
                            .label("Link")
                            .on_click(cx.listener(|view, _, _, cx| view.link_repository(cx))),
                    )
                    .when(linked.is_some(), |row| {
                        row.child(
                            Button::new("explore-unlink-repository")
                                .ghost()
                                .label("Unlink")
                                .on_click(cx.listener(|view, _, _, cx| view.unlink_repository(cx))),
                        )
                    }),
            )
    }

    fn settings(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let listing = &open.listing;
        let public = listing.visibility == Visibility::Public;
        let button = |id: &'static str, text: &'static str| Button::new(id).outline().label(text);
        let mut page = div().flex().flex_col().gap(px(10.0));
        if allowed(open, Permission::EditSettings) {
            page = page.child(setting(
                "The name, descriptions, category and tags.",
                button("explore-edit", "Edit details")
                    .on_click(cx.listener(|view, _, window, cx| view.edit_project(window, cx))),
            ));
        }
        if allowed(open, Permission::ConnectRepository) {
            page = page.child(self.repository_setting(open, cx));
        }
        if allowed(open, Permission::Unpublish) {
            let (what, text) = if public {
                ("Anyone using this service can find it.", "Make private…")
            } else {
                ("Only members can see it.", "Make public…")
            };
            page = page.child(setting(
                what,
                button("explore-visibility", text).on_click(cx.listener(
                    move |view, _, window, cx| view.change_visibility(!public, window, cx),
                )),
            ));
        }
        if allowed(open, Permission::ChangeLifecycle) {
            let to = match listing.lifecycle {
                Lifecycle::Active => Some((
                    Lifecycle::Archived,
                    "Archive…",
                    "Freeze it: no new members or changes.",
                )),
                Lifecycle::Archived => Some((Lifecycle::Active, "Restore", "Bring it back.")),
                _ => None,
            };
            if let Some((to, text, what)) = to {
                page = page.child(setting(
                    what,
                    button("explore-lifecycle", text).on_click(cx.listener(
                        move |view, _, window, cx| view.change_lifecycle(to, window, cx),
                    )),
                ));
            }
        }
        if allowed(open, Permission::DeleteProject) {
            let (to, text, what) = if listing.lifecycle == Lifecycle::DeletionPending {
                (
                    Lifecycle::Archived,
                    "Keep the project",
                    "It is waiting to be deleted.",
                )
            } else {
                (
                    Lifecycle::DeletionPending,
                    "Delete project…",
                    "Take it out of use, to be deleted.",
                )
            };
            page = page.child(setting(
                what,
                button("explore-delete", text).danger().on_click(
                    cx.listener(move |view, _, window, cx| view.change_lifecycle(to, window, cx)),
                ),
            ));
        }
        page
    }
}
