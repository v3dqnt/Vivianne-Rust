//! A project's requests to join, its people, and what has happened in it.

use chrono::{DateTime, Local};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::prelude::*;
use gpui_kit::{Context, div, px};
use vivianne_projects::audit::Actor;
use vivianne_projects::membership::{self, Membership, Status};
use vivianne_projects::model::UserId;
use vivianne_projects::permission::{Permission, Role};

use super::detail::allowed;
use super::ui::{avatar, card, chip, label, loading, muted, nothing, person, row, warning_chip};
use super::{ExploreView, Open};
use crate::theme::{self, color};

/// People listed before "N more".
const MEMBERS_LISTED: usize = 100;

/// The roles you could give `target`, by the same rules the service applies.
pub fn role_choices(me: &Membership, target: &Membership) -> Vec<Role> {
    Role::ALL
        .into_iter()
        .filter(|&to| to != target.role && membership::check_role_change(me, target, to).is_ok())
        .collect()
}

impl ExploreView {
    /// Your own membership in the open project, as the rules need it.
    fn my_membership(&self, open: &Open) -> Option<Membership> {
        let standing = open.standing.as_ref()?;
        let mut me = Membership::active(
            open.listing.id.clone(),
            UserId(self.user.clone()?),
            standing.role?,
        );
        me.status = standing.status?;
        Some(me)
    }

    pub(super) fn requests(open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap(px(8.0));
        let Some(waiting) = &open.requests else {
            return page.child(loading("Loading…"));
        };
        if waiting.requests.is_empty() {
            return page.child(nothing(
                "Nobody is waiting",
                "Requests to join show up here.",
            ));
        }
        let rows = waiting.requests.iter().enumerate().map(|(index, request)| {
            let who = person(
                &request.user.0,
                waiting.names.get(&request.user.0).map(String::as_str),
            );
            let approve = (request.id.clone(), request.revision);
            let reject = approve.clone();
            card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(avatar(who.clone()))
                        .child(div().text_color(color(theme::palette().ink)).child(who)),
                )
                .when(!request.note.trim().is_empty(), |card| {
                    card.child(muted(request.note.clone()))
                })
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            Button::new(("approve", index))
                                .primary()
                                .small()
                                .label("Approve as contributor")
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.decide(approve.clone(), Some(Role::Contributor), cx);
                                })),
                        )
                        .child(
                            Button::new(("reject", index))
                                .ghost()
                                .small()
                                .label("Decline")
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.decide(reject.clone(), None, cx);
                                })),
                        ),
                )
        });
        page.children(rows.map(IntoElement::into_any_element).collect::<Vec<_>>())
    }

    pub(super) fn people(&self, open: &Open, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut page = div().flex().flex_col().gap(px(8.0));
        let Some(members) = &open.members else {
            return page.child(loading("Loading…"));
        };
        let me = self.my_membership(open);
        let manages_roles = allowed(open, Permission::ChangeRoles);
        let removes = allowed(open, Permission::RemoveMembers);
        let hands_on = allowed(open, Permission::TransferOwnership);
        let mut rows = Vec::new();
        let mut left_out = 0;
        for (index, member) in members.members.iter().enumerate() {
            if member.status == Status::Removed {
                continue;
            }
            if rows.len() >= MEMBERS_LISTED {
                left_out += 1;
                continue;
            }
            let user = member.user.0.clone();
            let who = person(&user, members.names.get(&user).map(String::as_str));
            let myself = self.user.as_deref() == Some(user.as_str());
            let mut line = row(format!("member-{index}"))
                .child(avatar(who.clone()))
                .child(div().flex_1().min_w_0().truncate().child(if myself {
                    format!("{who} (you)")
                } else {
                    who.clone()
                }))
                .when(member.status == Status::Suspended, |line| {
                    line.child(warning_chip("suspended"))
                })
                .when(member.status == Status::Invited, |line| {
                    line.child(chip("invited"))
                })
                .child(chip(member.role.label()));
            let choices = me
                .as_ref()
                .filter(|_| manages_roles)
                .map(|me| role_choices(me, member))
                .unwrap_or_default();
            let may_remove = !myself
                && removes
                && me
                    .as_ref()
                    .is_some_and(|me| membership::check_removal(me, member).is_ok());
            let may_own = hands_on && !myself && member.status == Status::Active;
            if !choices.is_empty() || may_remove || may_own {
                let view = cx.entity().downgrade();
                let (target, status) = (user.clone(), member.status);
                let shown = who.clone();
                line = line.child(
                    Button::new(("manage", index))
                        .ghost()
                        .xsmall()
                        .label("Manage")
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _window, _cx| {
                            for &to in &choices {
                                let (view, target) = (view.clone(), target.clone());
                                menu = menu.item(
                                    PopupMenuItem::new(format!("Make {}", to.label())).on_click(
                                        move |_, _, app| {
                                            view.update(app, |view, cx| {
                                                view.give_role(target.clone(), to, cx);
                                            })
                                            .ok();
                                        },
                                    ),
                                );
                            }
                            let entry =
                                |menu: gpui_kit::component::menu::PopupMenu,
                                 text: &'static str,
                                 what: MemberAction| {
                                    let (view, target, shown) =
                                        (view.clone(), target.clone(), shown.clone());
                                    menu.item(PopupMenuItem::new(text).on_click(
                                        move |_, window, app| {
                                            view.update(app, |view, cx| {
                                                view.act_on_member(
                                                    what,
                                                    target.clone(),
                                                    &shown,
                                                    window,
                                                    cx,
                                                );
                                            })
                                            .ok();
                                        },
                                    ))
                                };
                            if may_remove {
                                menu = menu.separator();
                                menu = if status == Status::Suspended {
                                    entry(menu, "Reinstate", MemberAction::Reinstate)
                                } else if status == Status::Active {
                                    entry(menu, "Suspend…", MemberAction::Suspend)
                                } else {
                                    menu
                                };
                                menu = entry(menu, "Remove…", MemberAction::Remove);
                                menu = entry(menu, "Remove and block…", MemberAction::Block);
                            }
                            if may_own {
                                menu = entry(
                                    menu.separator(),
                                    "Hand over ownership…",
                                    MemberAction::Own,
                                );
                            }
                            menu
                        }),
                );
            }
            rows.push(line.into_any_element());
        }
        page = page.children(rows);
        if left_out > 0 {
            page = page.child(muted(format!("{left_out} more")));
        }
        if allowed(open, Permission::InviteMembers) {
            page = page.child(self.invite_card(cx));
        }
        page
    }

    fn invite_card(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        card()
            .child(muted(
                "Invite someone: ask them for their member id (Copy my member id on their page).",
            ))
            .child(Input::new(&self.invite))
            .child(
                div().flex().child(
                    Button::new("explore-invite")
                        .outline()
                        .small()
                        .label("Invite as contributor")
                        .on_click(cx.listener(|view, _, _, cx| view.send_invite(cx))),
                ),
            )
    }

    pub(super) fn activity(open: &Open) -> impl IntoElement + use<> {
        let page = div().flex().flex_col().gap(px(4.0));
        let Some(audit) = &open.audit else {
            return page.child(loading("Loading…"));
        };
        let rows = audit.events.iter().rev().map(|event| {
            let at = i64::try_from(event.at)
                .ok()
                .and_then(DateTime::from_timestamp_millis)
                .map(|t| t.with_timezone(&Local).format("%d %b %H:%M").to_string())
                .unwrap_or_default();
            let names = open.members.as_ref().map(|m| &m.names);
            let by = match &event.actor {
                Actor::User(user) => person(
                    &user.0,
                    names.and_then(|n| n.get(&user.0)).map(String::as_str),
                ),
                Actor::AgentRun(_) => "an agent".to_owned(),
                Actor::System => "the service".to_owned(),
            };
            div()
                .flex()
                .gap(px(8.0))
                .child(div().w(px(90.0)).flex_none().child(label(at)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(event.action.replace('.', " ")),
                )
                .child(label(by))
        });
        page.children(rows.map(IntoElement::into_any_element).collect::<Vec<_>>())
    }
}

/// What the member menu can do to someone, beside giving a role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberAction {
    Suspend,
    Reinstate,
    Remove,
    Block,
    Own,
}

#[cfg(test)]
mod tests {
    use super::*;
    use vivianne_projects::model::ProjectId;

    #[test]
    fn the_roles_offered_are_the_ones_the_rules_allow() {
        let member =
            |user: &str, role| Membership::active(ProjectId("p".into()), UserId(user.into()), role);
        let owner = member("o", Role::Owner);
        let admin = member("a", Role::Admin);
        let other = member("c", Role::Contributor);
        assert_eq!(
            role_choices(&owner, &other),
            [Role::Viewer, Role::Maintainer, Role::Admin],
            "never owner, never the one held"
        );
        assert_eq!(
            role_choices(&admin, &other),
            [Role::Viewer, Role::Maintainer]
        );
        assert!(role_choices(&admin, &owner).is_empty() && role_choices(&owner, &owner).is_empty());
    }
}
