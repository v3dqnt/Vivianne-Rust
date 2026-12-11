//! Everything that changes something: joining, deciding, roles, publishing, ownership, making and editing a
//! project. What takes something away or shows it to others asks first.

use std::future::Future;

use serde::{Deserialize, Serialize};
use vivianne_hub_client::Error;
use vivianne_projects::About;
use vivianne_projects::membership::Status;
use vivianne_projects::model::{Invalid, JoinPolicy, Lifecycle, ProjectId, Visibility};
use vivianne_projects::page::MediaKind;
use vivianne_projects::permission::{Permission, Role};
use vivianne_projects::repository;
use vivianne_projects::wire::{Create, EditListing, Listing};

use super::unpublished::{Change, Unpublished, save};
use super::words::{allowed, person, slug_of, tags_of};
use super::{Explore, Open, Service, State};

/// A change a button asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Action {
    Join {
        note: String,
    },
    Withdraw {
        request: String,
    },
    /// Accept an invitation to a project.
    Accept {
        project: String,
    },
    /// Approve a request with a role, or decline it with none.
    Decide {
        request: String,
        revision: u64,
        role: Option<Role>,
    },
    GiveRole {
        user: String,
        role: Role,
    },
    LinkRepository {
        text: String,
    },
    UnlinkRepository,
    Invite {
        user: String,
    },
    Suspend {
        user: String,
    },
    Reinstate {
        user: String,
    },
    Remove {
        user: String,
    },
    Block {
        user: String,
    },
    OfferOwnership {
        user: String,
    },
    Leave,
    AcceptOwnership,
    Publish,
    SetVisibility {
        public: bool,
    },
    SetLifecycle {
        lifecycle: Lifecycle,
    },
}

/// What to ask before a change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Question {
    pub title: String,
    pub detail: &'static str,
    pub yes: &'static str,
}

/// What the new-project and edit forms send.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Draft {
    pub name: String,
    pub summary: String,
    pub description: String,
    pub guidance: String,
    /// As typed.
    pub tags: String,
    pub category: String,
    pub join_policy: JoinPolicy,
    /// Picture files the person picked, sent to the project's page once it is saved.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub screenshots: Vec<String>,
}

#[derive(Debug, Clone)]
pub(super) struct Form {
    /// The project being edited and the revision it was read at; `None` makes a new one.
    pub editing: Option<(ProjectId, u64)>,
    /// One key per form, so pressing Create twice makes one project.
    key: String,
    /// The folder on this computer it is made from, as read.
    pub local: Option<super::scan::Scanned>,
}

impl Form {
    pub(super) fn from_folder(local: super::scan::Scanned) -> Self {
        Self {
            editing: None,
            key: uuid::Uuid::new_v4().to_string(),
            local: Some(local),
        }
    }
}

fn ask(title: impl Into<String>, detail: &'static str, yes: &'static str) -> Option<Question> {
    Some(Question {
        title: title.into(),
        detail,
        yes,
    })
}

fn shown(open: Option<&Open>, user: &str) -> String {
    let name = open
        .and_then(|o| o.members.as_ref())
        .and_then(|m| m.names.get(user));
    person(user, name.map(String::as_str))
}

fn question(state: &State, action: &Action) -> Option<Question> {
    let open = state.open.as_ref();
    let about = |title: &str, user: &str| format!("{title} ({})", shown(open, user));
    match action {
        Action::Suspend { user } => ask(
            about("Suspend them?", user),
            "They lose access until reinstated.",
            "Suspend",
        ),
        Action::Remove { user } => ask(
            about("Remove them?", user),
            "They lose access. They may ask to join again.",
            "Remove",
        ),
        Action::Block { user } => ask(
            about("Remove and block them?", user),
            "They lose access and can't ask again.",
            "Block",
        ),
        Action::OfferOwnership { user } => ask(
            about("Hand over ownership?", user),
            "If they accept, they become the owner and you become an admin.",
            "Offer ownership",
        ),
        Action::Leave => ask(
            "Leave this project?",
            "You lose access. To come back you'd have to join again.",
            "Leave",
        ),
        Action::Publish => ask(
            "Publish this project?",
            "Anyone using this service will see its name, summary, description, guidance, category and tags, and can ask to join.",
            "Publish",
        ),
        Action::SetVisibility { public: true } => ask(
            "Make it public?",
            "Anyone using this service will be able to find it and read its description.",
            "Make public",
        ),
        Action::SetVisibility { public: false } => ask(
            "Make it private?",
            "It leaves the directory; only members will see it.",
            "Make private",
        ),
        Action::SetLifecycle {
            lifecycle: Lifecycle::Archived,
        } if open.is_some_and(|o| o.listing.lifecycle == Lifecycle::Active) => ask(
            "Archive this project?",
            "It becomes read-only and takes no new members. You can restore it.",
            "Archive",
        ),
        Action::SetLifecycle {
            lifecycle: Lifecycle::DeletionPending,
        } => ask(
            "Delete this project?",
            "It is taken out of use and marked for deletion.",
            "Delete",
        ),
        _ => None,
    }
}

impl Explore {
    /// What to ask before `action`, if anything.
    #[must_use]
    pub fn question(&self, action: &Action) -> Option<Question> {
        question(&self.state(), action)
    }

    /// Does one change and reads everything again.
    ///
    /// # Errors
    /// The change asks first and `confirmed` is false.
    pub async fn act(&self, action: Action, confirmed: bool) -> Result<(), String> {
        if !confirmed && self.question(&action).is_some() {
            return Err("Confirm it first.".to_owned());
        }
        let (id, me) = {
            let state = self.state();
            (
                state.open.as_ref().map(|o| o.listing.id.clone()),
                state.user.clone(),
            )
        };
        // An invitation and a request can be answered from the lists, with no project open.
        match action {
            Action::Withdraw { request } => {
                self.change("Request withdrawn.", |s| async move {
                    s.withdraw(&request).await.map(drop)
                })
                .await;
                return Ok(());
            }
            Action::Accept { project } => {
                let project = ProjectId(project);
                self.change("You've joined.", |s| async move {
                    s.accept_invite(&project).await
                })
                .await;
                return Ok(());
            }
            Action::Decide {
                request,
                revision,
                role,
            } => {
                let done = if role.is_some() {
                    "Approved."
                } else {
                    "Declined."
                };
                self.change(done, |s| async move {
                    s.decide(&request, revision, role).await.map(drop)
                })
                .await;
                return Ok(());
            }
            _ => {}
        }
        let Some(id) = id else {
            return Ok(());
        };
        match action {
            Action::Join { note } => self.join(id, note).await,
            Action::GiveRole { user, role } => {
                self.change("Role changed.", |s| async move {
                    s.set_role(&id, &user, role).await.map(drop)
                })
                .await;
            }
            Action::LinkRepository { text } => {
                // Text that is not a repository is said so here and sent nowhere.
                let Some(name) = repository::parse(&text) else {
                    let mut state = self.state();
                    state.clear_messages();
                    state.problem = Some(Invalid::Repository.to_string());
                    return Ok(());
                };
                self.set_repository(Some(name), "Repository linked.").await;
            }
            Action::UnlinkRepository => self.set_repository(None, "Repository unlinked.").await,
            Action::Invite { user } => {
                let user = user.trim().to_owned();
                if user.is_empty() {
                    self.state().problem = Some("Paste the member id first.".to_owned());
                    return Ok(());
                }
                self.change(
                    "Invitation sent. They'll see it under Yours.",
                    |s| async move { s.invite(&id, &user, Role::Contributor).await.map(drop) },
                )
                .await;
            }
            Action::Reinstate { user } => {
                self.set_member(id, user, Status::Active, false, "Reinstated.")
                    .await
            }
            Action::Suspend { user } => {
                self.set_member(id, user, Status::Suspended, false, "Suspended.")
                    .await
            }
            Action::Remove { user } => {
                self.set_member(id, user, Status::Removed, false, "Removed.")
                    .await
            }
            Action::Block { user } => {
                self.set_member(id, user, Status::Removed, true, "Removed and blocked.")
                    .await
            }
            Action::OfferOwnership { user } => {
                self.change(
                    "Offered. They'll see it on the project's page.",
                    |s| async move { s.offer_ownership(&id, &user).await },
                )
                .await;
            }
            Action::Leave => {
                let Some(me) = me else {
                    return Ok(());
                };
                self.state().open = None;
                self.set_member(id, me, Status::Removed, false, "You left the project.")
                    .await;
            }
            Action::AcceptOwnership => {
                self.change("You're the owner now.", |s| async move {
                    s.accept_ownership(&id).await
                })
                .await;
            }
            // Makes a draft findable: public, then active.
            // Listing goes through the service's check.
            Action::Publish | Action::SetVisibility { public: true } => {
                self.publish_checked().await
            }
            Action::SetVisibility { public } => {
                let (to, done) = if public {
                    (Visibility::Public, "It's public.")
                } else {
                    (Visibility::Private, "It's private.")
                };
                self.change(done, |s| async move {
                    s.set_visibility(&id, to).await.map(drop)
                })
                .await;
            }
            Action::SetLifecycle { lifecycle } => self.set_lifecycle(id, lifecycle).await,
            Action::Withdraw { .. } | Action::Accept { .. } | Action::Decide { .. } => {}
        }
        Ok(())
    }

    /// Runs one change, says `done` when it worked, and reads everything again either way.
    async fn change<F>(&self, done: &'static str, work: impl FnOnce(Service) -> F)
    where
        F: Future<Output = Result<(), Error>>,
    {
        let Some((service, _)) = self.service() else {
            return;
        };
        self.state().clear_messages();
        let result = work(service).await;
        {
            let mut state = self.state();
            match result {
                Ok(()) => state.notice = Some(done.to_owned()),
                Err(error) => state.failed(&error),
            }
        }
        self.changed().await;
    }

    async fn join(&self, id: ProjectId, note: String) {
        let Some((service, _)) = self.service() else {
            return;
        };
        let key = {
            let mut state = self.state();
            state.clear_messages();
            let Some(open) = state.open.as_mut() else {
                return;
            };
            open.key
                .get_or_insert_with(|| uuid::Uuid::new_v4().to_string())
                .clone()
        };
        match service.join(&id, &note, &key).await {
            Ok(_) => {
                {
                    let mut state = self.state();
                    if let Some(open) = state.open.as_mut() {
                        open.key = None;
                    }
                    state.notice = Some("Your request is sent.".to_owned());
                }
                self.changed().await;
            }
            Err(error) => self.state().failed(&error),
        }
    }

    /// Follows the record's revision, so a change made since it was read is a conflict.
    async fn set_repository(&self, name: Option<String>, done: &'static str) {
        let record = self
            .state()
            .open
            .as_ref()
            .and_then(|o| o.record.as_ref().map(|r| (r.id.clone(), r.revision)));
        let Some((id, revision)) = record else {
            return;
        };
        self.change(done, |s| async move {
            s.set_repository(&id, revision, name.as_deref())
                .await
                .map(drop)
        })
        .await;
    }

    async fn set_member(
        &self,
        id: ProjectId,
        user: String,
        status: Status,
        block: bool,
        done: &'static str,
    ) {
        self.change(done, |s| async move {
            s.set_status(&id, &user, status, block).await.map(drop)
        })
        .await;
    }

    async fn set_lifecycle(&self, id: ProjectId, to: Lifecycle) {
        let (member, from) = {
            let state = self.state();
            let Some(open) = state.open.as_ref() else {
                return;
            };
            (
                allowed(
                    open.record.as_deref(),
                    open.standing.as_ref(),
                    Permission::ViewContent,
                ),
                open.listing.lifecycle,
            )
        };
        if !member {
            return;
        }
        let done = match to {
            Lifecycle::Archived if from == Lifecycle::Active => "Archived.",
            Lifecycle::DeletionPending => "Marked for deletion.",
            _ => "Restored.",
        };
        self.change(
            done,
            |s| async move { s.set_lifecycle(&id, to).await.map(drop) },
        )
        .await;
    }

    pub fn new_project(&self) {
        let mut state = self.state();
        state.clear_messages();
        state.open = None;
        state.form = Some(Form {
            editing: None,
            key: uuid::Uuid::new_v4().to_string(),
            local: None,
        });
    }

    pub fn edit_project(&self) {
        let mut state = self.state();
        let editing = state
            .open
            .as_ref()
            .and_then(|o| Some((o.listing.id.clone(), o.record.as_ref()?.revision)));
        if editing.is_none() {
            return;
        }
        state.clear_messages();
        state.form = Some(Form {
            editing,
            key: uuid::Uuid::new_v4().to_string(),
            local: None,
        });
    }

    pub fn cancel_form(&self) {
        let mut state = self.state();
        state.form = None;
        state.clear_messages();
    }

    /// Puts an edit of the open project's text, and the pictures picked with it, into its draft.
    fn keep_listing(&self, id: ProjectId, revision: u64, mut draft: Draft) {
        let mut state = self.state();
        let (dir, address) = state.drafts_dir();
        let Some(open) = state.open.as_mut().filter(|o| o.listing.id == id) else {
            return;
        };
        let kept = open
            .unpublished
            .get_or_insert_with(|| Unpublished::new(revision));
        if let Some(path) = draft.icon.take() {
            kept.record(Change::Upload {
                kind: MediaKind::Icon,
                path,
                caption: String::new(),
            });
        }
        for path in std::mem::take(&mut draft.screenshots) {
            kept.record(Change::Upload {
                kind: MediaKind::Screenshot,
                path,
                caption: String::new(),
            });
        }
        kept.listing = Some(draft);
        let saved = save(&dir, &address, &id, kept);
        open.editing = true;
        state.form = None;
        match saved {
            Ok(()) => {
                state.notice = Some("Kept in your draft. Publish when it's ready.".to_owned())
            }
            Err(error) => state.problem = Some(format!("The draft could not be kept: {error}")),
        }
    }

    /// Sends a draft's text as the project's listing, over the record at `revision`.
    pub(super) async fn send_listing(
        &self,
        service: &Service,
        id: &ProjectId,
        revision: u64,
        draft: Draft,
    ) -> Result<(), Error> {
        let edit = EditListing {
            revision,
            name: draft.name.trim().to_owned(),
            summary: draft.summary.trim().to_owned(),
            about: About {
                description: draft.description,
                category: draft.category,
                tags: tags_of(&draft.tags),
                guidance: draft.guidance,
            },
        };
        let project = service.edit_listing(id, &edit).await?;
        let mut state = self.state();
        if let Some(open) = state.open.as_mut().filter(|o| o.listing.id == *id) {
            open.listing = Listing::from(&project);
            open.record = Some(Box::new(project));
        }
        Ok(())
    }

    /// Creates or saves. What the service refuses is said, and the form stays.
    pub async fn submit(&self, draft: Draft) {
        let Some((service, _)) = self.service() else {
            return;
        };
        let name = draft.name.trim().to_owned();
        let form = {
            let mut state = self.state();
            let Some(form) = state.form.clone() else {
                return;
            };
            if name.is_empty() {
                state.problem = Some("Give the project a name.".to_owned());
                return;
            }
            if let Some(local) = form.local.as_ref().filter(|l| l.blocked()) {
                let first = local
                    .problems
                    .first()
                    .cloned()
                    .or_else(|| {
                        local
                            .findings
                            .iter()
                            .find(|f| f.severity == vivianne_projects::review::Severity::Block)
                            .map(|f| format!("{}: {}", f.path, f.what))
                    })
                    .unwrap_or_default();
                state.problem = Some(format!("Fix this in the folder first: {first}"));
                return;
            }
            state.clear_messages();
            form
        };
        if let Some((id, revision)) = form.editing.clone() {
            self.keep_listing(id, revision, draft);
            return;
        }
        let summary = draft.summary.trim().to_owned();
        let about = About {
            description: draft.description,
            category: draft.category,
            tags: tags_of(&draft.tags),
            guidance: draft.guidance,
        };
        let result = match form.editing {
            Some((id, revision)) => {
                let edit = EditListing {
                    revision,
                    name,
                    summary,
                    about,
                };
                service
                    .edit_listing(&id, &edit)
                    .await
                    .map(|p| (p, "Saved."))
            }
            None => {
                let new = Create {
                    slug: slug_of(&name),
                    name,
                    summary,
                    // A new project is yours alone until you publish it.
                    visibility: Visibility::Private,
                    join_policy: draft.join_policy,
                    about,
                };
                service
                    .create(&new, &form.key)
                    .await
                    .map(|p| (p, "Created. Publish it when you're ready."))
            }
        };
        let mut said_more = None;
        if let (Ok((project, _)), Some(local)) = (&result, &form.local) {
            said_more = Some(match self.adopt_folder(&project.id, project.revision, local).await {
                Ok(()) => "Created, with a .vivianne file added to the folder. Commit and push it, then press Publish to have it checked.".to_owned(),
                Err(error) => format!("Created, but the folder couldn't be linked: {error}"),
            });
        }
        match result {
            Ok((project, said)) => {
                let said = said_more.unwrap_or_else(|| said.to_owned());
                self.show_listing(Listing::from(&project)).await;
                if let Some(path) = draft.icon {
                    self.upload_media(MediaKind::Icon, path, String::new())
                        .await;
                }
                for path in draft.screenshots {
                    self.upload_media(MediaKind::Screenshot, path, String::new())
                        .await;
                }
                let failed = self.state().problem.is_some();
                if !failed {
                    self.state().notice = Some(said);
                }
                self.load_mine().await;
            }
            Err(error) => self.state().failed(&error),
        }
    }
}
