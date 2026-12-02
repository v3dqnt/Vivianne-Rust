//! Everything that changes something: joining, deciding, roles, publishing, ownership. What takes something away
//! or shows it to others asks first.

use std::future::Future;

use gpui_kit::{Context, Window};
use vivianne_hub_client::Error;
use vivianne_projects::membership::Status;
use vivianne_projects::model::{Invalid, Lifecycle, ProjectId, Visibility};
use vivianne_projects::permission::{Permission, Role};
use vivianne_projects::repository;

use super::detail::allowed;
use super::people::MemberAction;
use super::{ExploreView, Section, Service};
use crate::confirm::confirm;

impl ExploreView {
    fn open_id(&self) -> Option<ProjectId> {
        self.open.as_ref().map(|o| o.listing.id.clone())
    }

    /// Runs one change, says `done` when it worked, and reads everything again either way.
    pub(super) fn change<F>(
        &mut self,
        done: &'static str,
        work: impl FnOnce(Service) -> F,
        cx: &mut Context<Self>,
    ) where
        F: Future<Output = Result<(), Error>> + Send + 'static,
    {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.clear_messages();
        self.run(
            work(service),
            move |view, result, cx| {
                match result {
                    Ok(()) => view.notice = Some(done.to_owned()),
                    Err(error) => view.failed(&error),
                }
                view.changed(cx);
            },
            cx,
        );
    }

    pub(super) fn pick_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if let Some(open) = self.open.as_mut() {
            open.section = section;
        }
        self.clear_messages();
        self.load_section(section, cx);
        cx.notify();
    }

    /// Reads what a tab shows.
    pub(super) fn load_section(&mut self, section: Section, cx: &mut Context<Self>) {
        let (Some(service), Some(id)) = (self.service.clone(), self.open_id()) else {
            return;
        };
        let asked = id.clone();
        match section {
            Section::Requests => self.run(
                async move { service.waiting(&asked).await },
                move |view, found, _| match (
                    found,
                    view.open.as_mut().filter(|o| o.listing.id == id),
                ) {
                    (Ok(found), Some(open)) => open.requests = Some(found),
                    (Err(error), _) => view.failed(&error),
                    _ => {}
                },
                cx,
            ),
            Section::People => self.run(
                async move { service.members(&asked).await },
                move |view, found, _| match (
                    found,
                    view.open.as_mut().filter(|o| o.listing.id == id),
                ) {
                    (Ok(found), Some(open)) => open.members = Some(found),
                    (Err(error), _) => view.failed(&error),
                    _ => {}
                },
                cx,
            ),
            // The activity names people, so the members are read with it.
            Section::Activity => self.run(
                async move {
                    let audit = service.audit(&asked).await?;
                    Ok::<_, Error>((audit, service.members(&asked).await?))
                },
                move |view, found, _| match (
                    found,
                    view.open.as_mut().filter(|o| o.listing.id == id),
                ) {
                    (Ok((audit, members)), Some(open)) => {
                        open.audit = Some(audit);
                        open.members = Some(members);
                    }
                    (Err(error), _) => view.failed(&error),
                    _ => {}
                },
                cx,
            ),
            Section::Overview | Section::Settings => {}
        }
    }

    pub(super) fn join(&mut self, cx: &mut Context<Self>) {
        let (Some(service), Some(open)) = (self.service.clone(), self.open.as_mut()) else {
            return;
        };
        let key = open
            .key
            .get_or_insert_with(|| uuid::Uuid::new_v4().to_string())
            .clone();
        let id = open.listing.id.clone();
        let note = self.note.read(cx).value().to_string();
        self.clear_messages();
        self.run(
            async move { service.join(&id, &note, &key).await },
            |view, asked, cx| match asked {
                Ok(_) => {
                    view.clear_inputs = true;
                    if let Some(open) = view.open.as_mut() {
                        open.key = None;
                    }
                    view.notice = Some("Your request is sent.".to_owned());
                    view.changed(cx);
                }
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    pub(super) fn withdraw(&mut self, request: String, cx: &mut Context<Self>) {
        self.change(
            "Request withdrawn.",
            |s| async move { s.withdraw(&request).await.map(|_| ()) },
            cx,
        );
    }

    pub(super) fn accept(&mut self, id: ProjectId, cx: &mut Context<Self>) {
        self.change(
            "You've joined.",
            |s| async move { s.accept_invite(&id).await },
            cx,
        );
    }

    pub(super) fn decide(
        &mut self,
        (request, revision): (String, u64),
        approve: Option<Role>,
        cx: &mut Context<Self>,
    ) {
        let done = if approve.is_some() {
            "Approved."
        } else {
            "Declined."
        };
        self.change(
            done,
            |s| async move { s.decide(&request, revision, approve).await.map(|_| ()) },
            cx,
        );
    }

    pub(super) fn give_role(&mut self, user: String, role: Role, cx: &mut Context<Self>) {
        let Some(id) = self.open_id() else {
            return;
        };
        self.change(
            "Role changed.",
            |s| async move { s.set_role(&id, &user, role).await.map(|_| ()) },
            cx,
        );
    }

    /// Names the repository typed. Text that is not one is said so here and sent nowhere.
    pub(super) fn link_repository(&mut self, cx: &mut Context<Self>) {
        let typed = self.repository_input.read(cx).value().to_string();
        let Some(name) = repository::parse(&typed) else {
            self.clear_messages();
            self.problem = Some(Invalid::Repository.to_string());
            cx.notify();
            return;
        };
        self.clear_inputs = true;
        self.set_repository(Some(name), "Repository linked.", cx);
    }

    pub(super) fn unlink_repository(&mut self, cx: &mut Context<Self>) {
        self.set_repository(None, "Repository unlinked.", cx);
    }

    /// Follows the record's revision, so a change made since it was read is a conflict.
    fn set_repository(&mut self, name: Option<String>, done: &'static str, cx: &mut Context<Self>) {
        let Some(record) = self.open.as_ref().and_then(|o| o.record.as_ref()) else {
            return;
        };
        let (id, revision) = (record.id.clone(), record.revision);
        self.change(
            done,
            |s| async move {
                s.set_repository(&id, revision, name.as_deref())
                    .await
                    .map(|_| ())
            },
            cx,
        );
    }

    pub(super) fn send_invite(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_id() else {
            return;
        };
        let user = self.invite.read(cx).value().trim().to_owned();
        if user.is_empty() {
            self.problem = Some("Paste the member id first.".to_owned());
            cx.notify();
            return;
        }
        self.clear_inputs = true;
        self.change(
            "Invitation sent. They'll see it under Yours.",
            |s| async move { s.invite(&id, &user, Role::Contributor).await.map(|_| ()) },
            cx,
        );
    }

    pub(super) fn act_on_member(
        &mut self,
        what: MemberAction,
        user: String,
        shown: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.open_id() else {
            return;
        };
        let (title, detail, yes) = match what {
            MemberAction::Reinstate => {
                self.set_member(id, user, Status::Active, false, "Reinstated.", cx);
                return;
            }
            MemberAction::Suspend => (
                "Suspend them?",
                "They lose access until reinstated.",
                "Suspend",
            ),
            MemberAction::Remove => (
                "Remove them?",
                "They lose access. They may ask to join again.",
                "Remove",
            ),
            MemberAction::Block => (
                "Remove and block them?",
                "They lose access and can't ask again.",
                "Block",
            ),
            MemberAction::Own => (
                "Hand over ownership?",
                "If they accept, they become the owner and you become an admin.",
                "Offer ownership",
            ),
        };
        confirm(
            window,
            cx,
            &format!("{title} ({shown})"),
            detail,
            yes,
            move |view, cx| match what {
                MemberAction::Suspend => {
                    view.set_member(id, user, Status::Suspended, false, "Suspended.", cx);
                }
                MemberAction::Remove => {
                    view.set_member(id, user, Status::Removed, false, "Removed.", cx);
                }
                MemberAction::Block => {
                    view.set_member(id, user, Status::Removed, true, "Removed and blocked.", cx);
                }
                MemberAction::Own => view.change(
                    "Offered. They'll see it on the project's page.",
                    |s| async move { s.offer_ownership(&id, &user).await },
                    cx,
                ),
                MemberAction::Reinstate => {}
            },
        );
    }

    fn set_member(
        &mut self,
        id: ProjectId,
        user: String,
        status: Status,
        block: bool,
        done: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.change(
            done,
            |s| async move { s.set_status(&id, &user, status, block).await.map(|_| ()) },
            cx,
        );
    }

    pub(super) fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(id), Some(user)) = (self.open_id(), self.user.clone()) else {
            return;
        };
        confirm(
            window,
            cx,
            "Leave this project?",
            "You lose access. To come back you'd have to join again.",
            "Leave",
            move |view, cx| {
                view.open = None;
                view.set_member(
                    id,
                    user,
                    Status::Removed,
                    false,
                    "You left the project.",
                    cx,
                );
            },
        );
    }

    pub(super) fn accept_ownership(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.open_id() else {
            return;
        };
        self.change(
            "You're the owner now.",
            |s| async move { s.accept_ownership(&id).await },
            cx,
        );
    }

    /// Makes a draft findable: public, then active. Says what others will see first.
    pub(super) fn publish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.open_id() else {
            return;
        };
        confirm(
            window,
            cx,
            "Publish this project?",
            "Anyone using this service will see its name, summary, description, guidance, category and tags, and can ask to join.",
            "Publish",
            move |view, cx| {
                view.change(
                    "Published.",
                    |s| async move {
                        s.set_lifecycle(&id, Lifecycle::Active).await?;
                        s.set_visibility(&id, Visibility::Public).await.map(|_| ())
                    },
                    cx,
                );
            },
        );
    }

    pub(super) fn change_visibility(
        &mut self,
        public: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.open_id() else {
            return;
        };
        let (to, title, detail, yes, done) = if public {
            (
                Visibility::Public,
                "Make it public?",
                "Anyone using this service will be able to find it and read its description.",
                "Make public",
                "It's public.",
            )
        } else {
            (
                Visibility::Private,
                "Make it private?",
                "It leaves the directory; only members will see it.",
                "Make private",
                "It's private.",
            )
        };
        confirm(window, cx, title, detail, yes, move |view, cx| {
            view.change(
                done,
                |s| async move { s.set_visibility(&id, to).await.map(|_| ()) },
                cx,
            );
        });
    }

    pub(super) fn change_lifecycle(
        &mut self,
        to: Lifecycle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.open_id() else {
            return;
        };
        let Some(open) = &self.open else {
            return;
        };
        if !allowed(open, Permission::ViewContent) {
            return;
        }
        let ask = match to {
            Lifecycle::Archived if open.listing.lifecycle == Lifecycle::Active => Some((
                "Archive this project?",
                "It becomes read-only and takes no new members. You can restore it.",
                "Archive",
                "Archived.",
            )),
            Lifecycle::DeletionPending => Some((
                "Delete this project?",
                "It is taken out of use and marked for deletion.",
                "Delete",
                "Marked for deletion.",
            )),
            _ => None,
        };
        let Some((title, detail, yes, done)) = ask else {
            self.change(
                "Restored.",
                |s| async move { s.set_lifecycle(&id, to).await.map(|_| ()) },
                cx,
            );
            return;
        };
        confirm(window, cx, title, detail, yes, move |view, cx| {
            view.change(
                done,
                |s| async move { s.set_lifecycle(&id, to).await.map(|_| ()) },
                cx,
            );
        });
    }
}
