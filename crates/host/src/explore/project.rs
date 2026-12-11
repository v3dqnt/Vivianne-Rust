//! One project's page: its tabs, your standing with it, and what each tab shows.

use chrono::{DateTime, Local};
use serde::Serialize;
use vivianne_projects::audit::Actor;
use vivianne_projects::membership::{self, Status};
use vivianne_projects::model::{JoinPolicy, Lifecycle, UserId, Visibility};
use vivianne_projects::permission::{Permission, Role};
use vivianne_projects::repository;

use super::page::{Button, Chip, button, card, chip, warning};
use super::words::{allowed, joining, person, role_choices};
use super::{Action, Open, Section, State};

/// People listed before "N more".
const MEMBERS_LISTED: usize = 100;

/// Where you stand with a project, and the one thing you can do next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Membership {
    pub said: String,
    pub button: Option<Button>,
    /// A note can be sent with a request to join; the button's action takes it.
    pub join: Option<&'static str>,
    pub loading: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Text {
    pub title: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Waiting {
    pub who: String,
    pub note: String,
    pub approve: Button,
    pub decline: Button,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub user: String,
    pub who: String,
    pub chips: Vec<Chip>,
    /// What the member's menu offers.
    pub menu: Vec<Button>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct People {
    pub members: Vec<Member>,
    pub left_out: usize,
    pub can_invite: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Setting {
    pub what: &'static str,
    pub button: Button,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Activity {
    pub at: String,
    pub what: String,
    pub by: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tab {
    pub section: Section,
    pub label: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPage {
    pub id: String,
    pub name: String,
    pub chips: Vec<Chip>,
    pub tabs: Vec<Tab>,
    pub section: Section,
    /// Shown on the overview.
    pub publish: Option<Setting>,
    pub ownership: Option<Setting>,
    pub membership: Membership,
    pub repository: Option<String>,
    pub link_hint: bool,
    pub texts: Vec<Text>,
    /// `None` while loading.
    pub requests: Option<Vec<Waiting>>,
    pub people: Option<People>,
    pub activity: Option<Vec<Activity>>,
    /// On the settings tab.
    pub can_edit: bool,
    pub can_link: bool,
    pub settings: Vec<Setting>,
    /// Icon, screenshots, videos, contributors and changelog; `None` while loading.
    pub showcase: Option<super::Showcase>,
    /// The service is too old for pictures, videos and the changelog.
    pub pages_off: bool,
    /// Changes kept on this computer and not yet published; only the person who made them sees them.
    pub draft: Option<DraftBar>,
    /// The latest check before listing; only those who may publish see it.
    pub review: Option<super::marketplace::Checked>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftBar {
    pub changes: usize,
    /// The page shows its controls for changing it.
    pub editing: bool,
    /// The live page changed after the draft was started; publishing writes over that.
    pub stale: bool,
}

/// The record's repository, only when it is a name this app would have made: what a service sends is checked before
/// it is shown or used.
fn repository_of(open: &Open) -> Option<&str> {
    let name = open.record.as_ref()?.repository.as_deref()?;
    (repository::parse(name).as_deref() == Some(name)).then_some(name)
}

fn may(open: &Open, permission: Permission) -> bool {
    allowed(open.record.as_deref(), open.standing.as_ref(), permission)
}

/// The tabs worth showing you.
fn tabs(open: &Open) -> Vec<Tab> {
    let tab = |section, label| Tab { section, label };
    let mut tabs = vec![
        tab(Section::Overview, "Overview"),
        tab(Section::Changelog, "Changelog"),
    ];
    if may(open, Permission::ReviewJoinRequests) {
        tabs.push(tab(Section::Requests, "Requests"));
    }
    if may(open, Permission::ViewContent) {
        tabs.push(tab(Section::People, "People"));
    }
    if may(open, Permission::EditSettings) || may(open, Permission::ChangeLifecycle) {
        tabs.push(tab(Section::Settings, "Settings"));
    }
    if may(open, Permission::ManagePolicy) {
        tabs.push(tab(Section::Activity, "Activity"));
    }
    tabs
}

fn membership_of(state: &State, open: &Open) -> Membership {
    let said = |said: String| Membership {
        said,
        button: None,
        join: None,
        loading: false,
    };
    if state.user.is_none() {
        return said(format!(
            "{} Sign in to ask to join.",
            joining(open.listing.join_policy)
        ));
    }
    let Some(standing) = &open.standing else {
        return Membership {
            loading: true,
            ..said("Loading…".to_owned())
        };
    };
    let with = |text: String, offered: Button| Membership {
        button: Some(offered),
        ..said(text)
    };
    if let Some(request) = &standing.request {
        return with(
            "Your request to join is waiting.".to_owned(),
            button(
                "Withdraw",
                Action::Withdraw {
                    request: request.id.clone(),
                },
            ),
        );
    }
    let role = standing.role.map(Role::label).unwrap_or_default();
    match standing.status {
        Some(Status::Active) => {
            let text = format!("You are the {role} of this project.");
            return if standing.role == Some(Role::Owner) {
                said(text)
            } else {
                with(text, button("Leave project…", Action::Leave))
            };
        }
        Some(Status::Suspended) => return said("Your membership is suspended.".to_owned()),
        Some(Status::Invited) => {
            return with(
                format!("You're invited to join as {role}."),
                button(
                    "Accept invitation",
                    Action::Accept {
                        project: open.listing.id.0.clone(),
                    },
                ),
            );
        }
        Some(Status::Removed) | None => {}
    }
    let policy = open.listing.join_policy;
    let takes_requests = matches!(policy, JoinPolicy::Open | JoinPolicy::Approval)
        && open.listing.lifecycle == Lifecycle::Active;
    if !takes_requests {
        return said(joining(policy).to_owned());
    }
    let label = if policy == JoinPolicy::Open {
        "Join"
    } else {
        "Ask to join"
    };
    Membership {
        join: Some(label),
        ..said(joining(policy).to_owned())
    }
}

fn settings(open: &Open) -> Vec<Setting> {
    let listing = &open.listing;
    let public = listing.visibility == Visibility::Public;
    let mut settings = Vec::new();
    if may(open, Permission::Unpublish) {
        let (what, label) = if public {
            ("Anyone using this service can find it.", "Make private…")
        } else {
            ("Only members can see it.", "Make public…")
        };
        settings.push(Setting {
            what,
            button: button(label, Action::SetVisibility { public: !public }),
        });
    }
    if may(open, Permission::ChangeLifecycle) {
        let to = match listing.lifecycle {
            Lifecycle::Active => Some((
                Lifecycle::Archived,
                "Archive…",
                "Freeze it: no new members or changes.",
            )),
            Lifecycle::Archived => Some((Lifecycle::Active, "Restore", "Bring it back.")),
            _ => None,
        };
        if let Some((lifecycle, label, what)) = to {
            settings.push(Setting {
                what,
                button: button(label, Action::SetLifecycle { lifecycle }),
            });
        }
    }
    if may(open, Permission::DeleteProject) {
        let (lifecycle, label, what) = if listing.lifecycle == Lifecycle::DeletionPending {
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
        let mut offered = button(label, Action::SetLifecycle { lifecycle });
        offered.danger = true;
        settings.push(Setting {
            what,
            button: offered,
        });
    }
    settings
}

fn waiting(open: &Open) -> Option<Vec<Waiting>> {
    let found = open.requests.as_ref()?;
    Some(
        found
            .requests
            .iter()
            .map(|request| {
                let decide = |role| Action::Decide {
                    request: request.id.clone(),
                    revision: request.revision,
                    role,
                };
                Waiting {
                    who: person(
                        &request.user.0,
                        found.names.get(&request.user.0).map(String::as_str),
                    ),
                    note: request.note.trim().to_owned(),
                    approve: button("Approve as contributor", decide(Some(Role::Contributor))),
                    decline: button("Decline", decide(None)),
                }
            })
            .collect(),
    )
}

fn role_label(to: Role) -> &'static str {
    match to {
        Role::Viewer => "Make viewer",
        Role::Contributor => "Make contributor",
        Role::Maintainer => "Make maintainer",
        Role::Admin => "Make admin",
        Role::Owner => "Make owner",
    }
}

fn people(state: &State, open: &Open) -> Option<People> {
    let found = open.members.as_ref()?;
    // Your own membership, as the rules need it.
    let me = (|| {
        let standing = open.standing.as_ref()?;
        let mut me = membership::Membership::active(
            open.listing.id.clone(),
            UserId(state.user.clone()?),
            standing.role?,
        );
        me.status = standing.status?;
        Some(me)
    })();
    let mut members = Vec::new();
    let mut left_out = 0;
    for member in found.members.iter().filter(|m| m.status != Status::Removed) {
        if members.len() >= MEMBERS_LISTED {
            left_out += 1;
            continue;
        }
        let user = member.user.0.clone();
        let who = person(&user, found.names.get(&user).map(String::as_str));
        let myself = state.user.as_deref() == Some(user.as_str());
        let mut chips = Vec::new();
        match member.status {
            Status::Suspended => chips.push(warning("suspended")),
            Status::Invited => chips.push(chip("invited")),
            Status::Active | Status::Removed => {}
        }
        chips.push(chip(member.role.label()));
        let mut menu: Vec<Button> = me
            .as_ref()
            .filter(|_| may(open, Permission::ChangeRoles))
            .map(|me| role_choices(me, member))
            .unwrap_or_default()
            .into_iter()
            .map(|role| {
                button(
                    role_label(role),
                    Action::GiveRole {
                        user: user.clone(),
                        role,
                    },
                )
            })
            .collect();
        let removes = !myself
            && may(open, Permission::RemoveMembers)
            && me
                .as_ref()
                .is_some_and(|me| membership::check_removal(me, member).is_ok());
        if removes {
            if member.status == Status::Suspended {
                menu.push(button(
                    "Reinstate",
                    Action::Reinstate { user: user.clone() },
                ));
            } else if member.status == Status::Active {
                menu.push(button("Suspend…", Action::Suspend { user: user.clone() }));
            }
            menu.push(button("Remove…", Action::Remove { user: user.clone() }));
            menu.push(button(
                "Remove and block…",
                Action::Block { user: user.clone() },
            ));
        }
        if may(open, Permission::TransferOwnership) && !myself && member.status == Status::Active {
            menu.push(button(
                "Hand over ownership…",
                Action::OfferOwnership { user: user.clone() },
            ));
        }
        let who = if myself { format!("{who} (you)") } else { who };
        members.push(Member {
            user,
            who,
            chips,
            menu,
        });
    }
    Some(People {
        members,
        left_out,
        can_invite: may(open, Permission::InviteMembers),
    })
}

fn activity(open: &Open) -> Option<Vec<Activity>> {
    let audit = open.audit.as_ref()?;
    let names = open.members.as_ref().map(|m| &m.names);
    Some(
        audit
            .events
            .iter()
            .rev()
            .map(|event| Activity {
                at: i64::try_from(event.at)
                    .ok()
                    .and_then(DateTime::from_timestamp_millis)
                    .map(|t| t.with_timezone(&Local).format("%d %b %H:%M").to_string())
                    .unwrap_or_default(),
                what: event.action.replace('.', " "),
                by: match &event.actor {
                    Actor::User(user) => person(
                        &user.0,
                        names.and_then(|n| n.get(&user.0)).map(String::as_str),
                    ),
                    Actor::AgentRun(_) => "an agent".to_owned(),
                    Actor::System => "the service".to_owned(),
                },
            })
            .collect(),
    )
}

pub(super) fn project(state: &State, open: &Open) -> ProjectPage {
    let listing = &open.listing;
    let lifecycle = match listing.lifecycle {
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
    let mut chips: Vec<Chip> = lifecycle
        .map(warning)
        .into_iter()
        .chain([chip(seen)])
        .collect();
    chips.extend(card(listing).chips);
    let draft = listing.lifecycle == Lifecycle::Draft && may(open, Permission::EditSettings);
    // The draft's text stands in for the live text, for the one who wrote it.
    let kept = open.unpublished.as_ref().and_then(|u| u.listing.as_ref());
    let name = kept.map_or(&listing.name, |k| &k.name);
    let summary = kept.map_or(&listing.summary, |k| &k.summary);
    let description = kept.map_or(&listing.about.description, |k| &k.description);
    let guidance = kept.map_or(&listing.about.guidance, |k| &k.guidance);
    let bar = (open.editing || open.unpublished.is_some()).then(|| DraftBar {
        changes: open
            .unpublished
            .as_ref()
            .map_or(0, super::unpublished::Unpublished::count),
        editing: open.editing,
        stale: open
            .unpublished
            .as_ref()
            .zip(open.record.as_ref())
            .is_some_and(|(u, r)| u.revision != r.revision),
    });
    let offered = open.standing.as_ref().is_some_and(|s| s.offered_ownership);
    let repository = repository_of(open).map(str::to_owned);
    ProjectPage {
        id: listing.id.0.clone(),
        name: name.clone(),
        chips,
        tabs: tabs(open),
        section: open.section,
        publish: draft.then(|| Setting {
            what: "Only you can see this project. Publish it when it's ready to be found.",
            button: button("Publish…", Action::Publish),
        }),
        ownership: offered.then(|| Setting {
            what: "You've been offered ownership of this project.",
            button: button("Become the owner", Action::AcceptOwnership),
        }),
        membership: membership_of(state, open),
        link_hint: repository.is_none() && may(open, Permission::ConnectRepository),
        repository,
        texts: [
            ("Summary", summary),
            ("About", description),
            ("How to contribute", guidance),
        ]
        .into_iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(title, text)| Text {
            title,
            text: text.clone(),
        })
        .collect(),
        requests: waiting(open),
        people: people(state, open),
        activity: activity(open),
        can_edit: may(open, Permission::EditSettings),
        can_link: may(open, Permission::ConnectRepository),
        settings: settings(open),
        showcase: super::showcase::of(open),
        draft: bar,
        review: super::marketplace::checked(open),
        pages_off: open.pages_off,
    }
}
