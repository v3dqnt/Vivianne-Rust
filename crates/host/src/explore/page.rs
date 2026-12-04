//! The page as an interface draws it: words already chosen, and every button carrying the change it asks for.
//! Everything a stranger wrote in it is plain text.

use chrono::{DateTime, Local};
use serde::Serialize;
use vivianne_hub_client::config;
use vivianne_projects::about::CATEGORIES;
use vivianne_projects::audit::Actor;
use vivianne_projects::membership::{self, Status};
use vivianne_projects::model::{JoinPolicy, Lifecycle, UserId, Visibility};
use vivianne_projects::permission::{Permission, Role};
use vivianne_projects::repository;
use vivianne_projects::wire::Listing;

use super::words::{allowed, host_of, joining, person, role_choices};
use super::{Action, Open, Section, Service, State};

/// People listed before "N more".
const MEMBERS_LISTED: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chip {
    pub text: String,
    /// It wants noticing.
    pub warning: bool,
}

fn chip(text: impl Into<String>) -> Chip {
    Chip { text: text.into(), warning: false }
}

fn warning(text: impl Into<String>) -> Chip {
    Chip { text: text.into(), warning: true }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Button {
    pub label: &'static str,
    pub action: Action,
    /// It takes something away.
    pub danger: bool,
}

fn button(label: &'static str, action: Action) -> Button {
    Button { label, action, danger: false }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Your member id, to give to someone who wants to invite you.
    pub user: Option<String>,
    pub shown: Option<String>,
    /// The host of the sign-in page, when the service offers one and you are signed out.
    pub sign_in_host: Option<String>,
    /// The sign-in page to open while its answer is awaited.
    pub waiting: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub chips: Vec<Chip>,
}

fn card(listing: &Listing) -> Card {
    Card {
        id: listing.id.0.clone(),
        name: listing.name.clone(),
        summary: listing.summary.clone(),
        chips: std::iter::once(listing.about.category.clone())
            .chain(listing.about.tags.iter().cloned())
            .filter(|t| !t.is_empty())
            .map(chip)
            .collect(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Yours {
    pub id: String,
    pub name: String,
    pub chips: Vec<Chip>,
    pub accept: Option<Button>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Asked {
    pub project: Option<String>,
    pub name: String,
    pub withdraw: Button,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Front {
    pub tab: super::Front,
    pub search: String,
    pub category: String,
    pub categories: Vec<&'static str>,
    pub looking: bool,
    pub listings: Vec<Card>,
    pub more: bool,
    pub yours: Vec<Yours>,
    pub requests: Vec<Asked>,
}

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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormStart {
    pub editing: bool,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub guidance: String,
    pub tags: String,
    pub category: String,
    pub categories: Vec<&'static str>,
    /// Fixed once made, so only a new project offers them.
    pub join_policies: Vec<Policy>,
    pub join_policy: JoinPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Policy {
    pub policy: JoinPolicy,
    pub label: &'static str,
    pub said: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// A service is in use; without one there is a problem, or it is still opening.
    pub connected: bool,
    pub address: Option<String>,
    pub default_address: bool,
    pub connecting: bool,
    pub account: Account,
    pub front: Front,
    pub open: Option<ProjectPage>,
    pub form: Option<FormStart>,
    pub problem: Option<String>,
    pub notice: Option<String>,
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
    let mut tabs = vec![tab(Section::Overview, "Overview")];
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
    let said = |said: String| Membership { said, button: None, join: None, loading: false };
    if state.user.is_none() {
        return said(format!("{} Sign in to ask to join.", joining(open.listing.join_policy)));
    }
    let Some(standing) = &open.standing else {
        return Membership { loading: true, ..said("Loading…".to_owned()) };
    };
    let with = |text: String, offered: Button| Membership { button: Some(offered), ..said(text) };
    if let Some(request) = &standing.request {
        return with(
            "Your request to join is waiting.".to_owned(),
            button("Withdraw", Action::Withdraw { request: request.id.clone() }),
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
                button("Accept invitation", Action::Accept { project: open.listing.id.0.clone() }),
            );
        }
        Some(Status::Removed) | None => {}
    }
    let policy = open.listing.join_policy;
    let takes_requests =
        matches!(policy, JoinPolicy::Open | JoinPolicy::Approval) && open.listing.lifecycle == Lifecycle::Active;
    if !takes_requests {
        return said(joining(policy).to_owned());
    }
    let label = if policy == JoinPolicy::Open { "Join" } else { "Ask to join" };
    Membership { join: Some(label), ..said(joining(policy).to_owned()) }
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
        settings.push(Setting { what, button: button(label, Action::SetVisibility { public: !public }) });
    }
    if may(open, Permission::ChangeLifecycle) {
        let to = match listing.lifecycle {
            Lifecycle::Active => Some((Lifecycle::Archived, "Archive…", "Freeze it: no new members or changes.")),
            Lifecycle::Archived => Some((Lifecycle::Active, "Restore", "Bring it back.")),
            _ => None,
        };
        if let Some((lifecycle, label, what)) = to {
            settings.push(Setting { what, button: button(label, Action::SetLifecycle { lifecycle }) });
        }
    }
    if may(open, Permission::DeleteProject) {
        let (lifecycle, label, what) = if listing.lifecycle == Lifecycle::DeletionPending {
            (Lifecycle::Archived, "Keep the project", "It is waiting to be deleted.")
        } else {
            (Lifecycle::DeletionPending, "Delete project…", "Take it out of use, to be deleted.")
        };
        let mut offered = button(label, Action::SetLifecycle { lifecycle });
        offered.danger = true;
        settings.push(Setting { what, button: offered });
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
                let decide = |role| Action::Decide { request: request.id.clone(), revision: request.revision, role };
                Waiting {
                    who: person(&request.user.0, found.names.get(&request.user.0).map(String::as_str)),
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
        let mut me =
            membership::Membership::active(open.listing.id.clone(), UserId(state.user.clone()?), standing.role?);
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
            .map(|role| button(role_label(role), Action::GiveRole { user: user.clone(), role }))
            .collect();
        let removes = !myself
            && may(open, Permission::RemoveMembers)
            && me.as_ref().is_some_and(|me| membership::check_removal(me, member).is_ok());
        if removes {
            if member.status == Status::Suspended {
                menu.push(button("Reinstate", Action::Reinstate { user: user.clone() }));
            } else if member.status == Status::Active {
                menu.push(button("Suspend…", Action::Suspend { user: user.clone() }));
            }
            menu.push(button("Remove…", Action::Remove { user: user.clone() }));
            menu.push(button("Remove and block…", Action::Block { user: user.clone() }));
        }
        if may(open, Permission::TransferOwnership) && !myself && member.status == Status::Active {
            menu.push(button("Hand over ownership…", Action::OfferOwnership { user: user.clone() }));
        }
        let who = if myself { format!("{who} (you)") } else { who };
        members.push(Member { user, who, chips, menu });
    }
    Some(People { members, left_out, can_invite: may(open, Permission::InviteMembers) })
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
                    Actor::User(user) => {
                        person(&user.0, names.and_then(|n| n.get(&user.0)).map(String::as_str))
                    }
                    Actor::AgentRun(_) => "an agent".to_owned(),
                    Actor::System => "the service".to_owned(),
                },
            })
            .collect(),
    )
}

fn project(state: &State, open: &Open) -> ProjectPage {
    let listing = &open.listing;
    let lifecycle = match listing.lifecycle {
        Lifecycle::Draft => Some("not published"),
        Lifecycle::Archived => Some("archived"),
        Lifecycle::Suspended => Some("suspended"),
        Lifecycle::DeletionPending => Some("being deleted"),
        Lifecycle::Active | Lifecycle::Deleted => None,
    };
    let seen = if listing.visibility == Visibility::Public { "public" } else { "private" };
    let mut chips: Vec<Chip> = lifecycle.map(warning).into_iter().chain([chip(seen)]).collect();
    chips.extend(card(listing).chips);
    let draft = listing.lifecycle == Lifecycle::Draft && may(open, Permission::EditSettings);
    let offered = open.standing.as_ref().is_some_and(|s| s.offered_ownership);
    let repository = repository_of(open).map(str::to_owned);
    ProjectPage {
        id: listing.id.0.clone(),
        name: listing.name.clone(),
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
            ("Summary", &listing.summary),
            ("About", &listing.about.description),
            ("How to contribute", &listing.about.guidance),
        ]
        .into_iter()
        .filter(|(_, text)| !text.trim().is_empty())
        .map(|(title, text)| Text { title, text: text.clone() })
        .collect(),
        requests: waiting(open),
        people: people(state, open),
        activity: activity(open),
        can_edit: may(open, Permission::EditSettings),
        can_link: may(open, Permission::ConnectRepository),
        settings: settings(open),
    }
}

fn form(state: &State) -> Option<FormStart> {
    let form = state.form.as_ref()?;
    // The open project is what is being edited.
    let listing = state
        .open
        .as_ref()
        .map(|o| &o.listing)
        .filter(|l| form.editing.as_ref().is_some_and(|(id, _)| *id == l.id));
    let about = listing.map(|l| l.about.clone()).unwrap_or_default();
    let join_policies = if form.editing.is_some() {
        Vec::new()
    } else {
        [
            (JoinPolicy::Approval, "ask first"),
            (JoinPolicy::Open, "anyone"),
            (JoinPolicy::InviteOnly, "invite only"),
            (JoinPolicy::Closed, "closed"),
        ]
        .map(|(policy, label)| Policy { policy, label, said: joining(policy) })
        .to_vec()
    };
    Some(FormStart {
        editing: form.editing.is_some(),
        name: listing.map(|l| l.name.clone()).unwrap_or_default(),
        summary: listing.map(|l| l.summary.clone()).unwrap_or_default(),
        tags: about.tags.join(", "),
        description: about.description,
        guidance: about.guidance,
        category: about.category,
        categories: CATEGORIES.to_vec(),
        join_policy: listing.map_or(JoinPolicy::Approval, |l| l.join_policy),
        join_policies,
    })
}

fn front(state: &State) -> Front {
    let yours = state
        .mine
        .projects
        .iter()
        .map(|entry| {
            let said = match entry.status {
                Status::Active => entry.role.label().to_owned(),
                Status::Invited => format!("invited as {}", entry.role.label()),
                Status::Suspended => "suspended".to_owned(),
                Status::Removed => "removed".to_owned(),
            };
            let mut chips = Vec::new();
            if entry.project.lifecycle == Lifecycle::Draft {
                chips.push(warning("not published"));
            }
            chips.push(chip(said));
            Yours {
                id: entry.project.id.0.clone(),
                name: entry.project.name.clone(),
                chips,
                accept: (entry.status == Status::Invited)
                    .then(|| button("Accept", Action::Accept { project: entry.project.id.0.clone() })),
            }
        })
        .collect();
    let requests = state
        .mine
        .requests
        .iter()
        .map(|asked| Asked {
            project: asked.project.as_ref().map(|p| p.id.0.clone()),
            name: asked
                .project
                .as_ref()
                .map_or_else(|| "A project you can no longer see".to_owned(), |p| p.name.clone()),
            withdraw: button("Withdraw", Action::Withdraw { request: asked.request.id.clone() }),
        })
        .collect();
    Front {
        tab: state.front,
        search: state.search.clone(),
        category: state.category.clone(),
        categories: CATEGORIES.to_vec(),
        looking: state.answered != state.asked,
        listings: state.listings.iter().map(card).collect(),
        more: state.more,
        yours,
        requests,
    }
}

pub(super) fn of(state: &State) -> Page {
    let signed_out = state.user.is_none();
    Page {
        connected: state.service.is_some(),
        default_address: state.address.as_deref() == Some(config::DEFAULT_ADDRESS),
        address: state.address.clone(),
        connecting: state.connecting,
        account: Account {
            user: state.user.clone(),
            shown: state.user.as_ref().map(|user| person(user, state.name.as_deref())),
            sign_in_host: state
                .sign_in
                .as_ref()
                .filter(|_| signed_out && !state.service.as_ref().is_some_and(Service::signed_in))
                .map(|s| host_of(&s.authorize_endpoint).to_owned()),
            waiting: state.waiting.as_ref().map(|w| w.url.clone()),
        },
        front: front(state),
        open: state.open.as_ref().map(|open| project(state, open)),
        form: form(state),
        problem: state.problem.clone(),
        notice: state.notice.clone(),
    }
}
