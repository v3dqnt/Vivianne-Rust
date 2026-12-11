//! The page as an interface draws it: words already chosen, and every button carrying the change it asks for.
//! Everything a stranger wrote in it is plain text.

use serde::Serialize;
use vivianne_hub_client::config;
use vivianne_projects::about::CATEGORIES;
use vivianne_projects::membership::Status;
use vivianne_projects::model::{JoinPolicy, Lifecycle};
use vivianne_projects::wire::Listing;

use super::project::{ProjectPage, project};
use super::words::{host_of, joining, person};
use super::{Action, Service, State};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Chip {
    pub text: String,
    /// It wants noticing.
    pub warning: bool,
}

pub(super) fn chip(text: impl Into<String>) -> Chip {
    Chip {
        text: text.into(),
        warning: false,
    }
}

pub(super) fn warning(text: impl Into<String>) -> Chip {
    Chip {
        text: text.into(),
        warning: true,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Button {
    pub label: &'static str,
    pub action: Action,
    /// It takes something away.
    pub danger: bool,
}

pub(super) fn button(label: &'static str, action: Action) -> Button {
    Button {
        label,
        action,
        danger: false,
    }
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

pub(super) fn card(listing: &Listing) -> Card {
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
    /// The folder on this computer it is made from, and what was found there.
    pub local: Option<super::scan::Scanned>,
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
    /// The projects waiting for a reviewer; only a reviewer has it.
    pub queue: Option<Vec<super::marketplace::Queued>>,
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
        .map(|(policy, label)| Policy {
            policy,
            label,
            said: joining(policy),
        })
        .to_vec()
    };
    // What a draft already holds is where the form starts.
    let kept = state
        .open
        .as_ref()
        .filter(|_| form.editing.is_some())
        .and_then(|o| o.unpublished.as_ref()?.listing.clone());
    if let Some(kept) = kept {
        return Some(FormStart {
            editing: true,
            name: kept.name,
            summary: kept.summary,
            tags: kept.tags,
            description: kept.description,
            guidance: kept.guidance,
            category: kept.category,
            categories: CATEGORIES.to_vec(),
            join_policy: kept.join_policy,
            join_policies,
            local: None,
        });
    }
    if let Some(local) = &form.local {
        return Some(FormStart {
            editing: false,
            name: local.name.clone(),
            summary: local.summary.clone(),
            tags: String::new(),
            description: local.description.clone(),
            guidance: String::new(),
            category: String::new(),
            categories: CATEGORIES.to_vec(),
            join_policy: JoinPolicy::Approval,
            join_policies,
            local: Some(local.clone()),
        });
    }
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
        local: None,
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
                accept: (entry.status == Status::Invited).then(|| {
                    button(
                        "Accept",
                        Action::Accept {
                            project: entry.project.id.0.clone(),
                        },
                    )
                }),
            }
        })
        .collect();
    let requests = state
        .mine
        .requests
        .iter()
        .map(|asked| Asked {
            project: asked.project.as_ref().map(|p| p.id.0.clone()),
            name: asked.project.as_ref().map_or_else(
                || "A project you can no longer see".to_owned(),
                |p| p.name.clone(),
            ),
            withdraw: button(
                "Withdraw",
                Action::Withdraw {
                    request: asked.request.id.clone(),
                },
            ),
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
        queue: super::marketplace::queue(state),
        connected: state.service.is_some(),
        default_address: state.address.as_deref() == Some(config::DEFAULT_ADDRESS),
        address: state.address.clone(),
        connecting: state.connecting,
        account: Account {
            user: state.user.clone(),
            shown: state
                .user
                .as_ref()
                .map(|user| person(user, state.name.as_deref())),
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
