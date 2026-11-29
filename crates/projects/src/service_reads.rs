//! The lists, each behind its own permission and each bounded.

use crate::about::Filter;
use crate::audit;
use crate::join::JoinRequest;
use crate::membership::{Membership, Status};
use crate::model::{Project, ProjectId, UserId};
use crate::permission::{Permission, can_see_listing};
use crate::service::{Call, Error, Projects};
use crate::store::{MAX_PAGE, Store};

/// One project of the caller's.
#[derive(Debug, Clone)]
pub struct Mine {
    pub project: Project,
    pub membership: Membership,
}

impl Mine {
    /// Whether the whole record may be shown: only to an active member.
    #[must_use]
    pub fn inside(&self) -> bool {
        self.membership.status == Status::Active
    }
}

impl<S: Store> Projects<'_, S> {
    /// Public, active projects. Nothing private appears here, and no sign-in is needed.
    pub fn directory(
        &self,
        filter: &Filter,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Project>, Error> {
        Ok(self
            .store
            .public_projects(filter, after, limit.min(MAX_PAGE))?)
    }

    /// The caller's own memberships and invitations, each with its project. What may be shown of a project depends
    /// on the status: see [`Mine::inside`].
    pub fn mine(&self, call: &Call) -> Result<Vec<Mine>, Error> {
        let mut found = Vec::new();
        for membership in self.store.memberships_of(&call.user, MAX_PAGE)? {
            if let Some(project) = self.store.project(&membership.project)? {
                // A deleted project, or one that no longer shows itself to a suspended or invited person, is left out.
                if can_see_listing(&project, Some(&membership)) {
                    found.push(Mine {
                        project,
                        membership,
                    });
                }
            }
        }
        Ok(found)
    }

    /// The caller's requests still waiting, each with its project if they may still see it.
    pub fn my_requests(&self, call: &Call) -> Result<Vec<(JoinRequest, Option<Project>)>, Error> {
        let mut found = Vec::new();
        for request in self
            .store
            .pending_joins_by(&call.user, call.now, MAX_PAGE)?
        {
            // Out of sight is no project; a store that failed is a failure, not an absence (R4.2).
            let project = match self.seen(call, &request.project) {
                Ok((project, _)) => Some(project),
                Err(Error::NotFound) => None,
                Err(other) => return Err(other),
            };
            found.push((request, project));
        }
        Ok(found)
    }

    /// Whether ownership has been offered to the caller and the offer still stands.
    pub fn offered_to_me(&self, call: &Call, id: &ProjectId) -> Result<bool, Error> {
        self.seen(call, id)?;
        Ok(self
            .store
            .transfer(id)?
            .is_some_and(|t| t.to == call.user && call.now < t.expires_at))
    }

    /// What the caller is to a project they can see: their membership, and a request of theirs still waiting.
    pub fn my_standing(
        &self,
        call: &Call,
        id: &ProjectId,
    ) -> Result<(Option<Membership>, Option<JoinRequest>), Error> {
        let (_, membership) = self.seen(call, id)?;
        let request = self
            .store
            .pending_joins_by(&call.user, call.now, MAX_PAGE)?
            .into_iter()
            .find(|r| r.project == *id);
        Ok((membership.filter(|m| m.status != Status::Removed), request))
    }

    pub fn members(
        &self,
        call: &Call,
        id: &ProjectId,
        after: Option<&UserId>,
    ) -> Result<Vec<Membership>, Error> {
        self.allowed(call, id, Permission::ViewContent)?;
        Ok(self.store.members(id, after, MAX_PAGE)?)
    }

    /// Requests waiting for a decision, for those who may decide them.
    pub fn waiting_requests(&self, call: &Call, id: &ProjectId) -> Result<Vec<JoinRequest>, Error> {
        self.allowed(call, id, Permission::ReviewJoinRequests)?;
        Ok(self.store.pending_joins(id, call.now, MAX_PAGE)?)
    }

    /// The audit trail is for those who manage the project, not every member.
    pub fn audit_log(&self, call: &Call, id: &ProjectId) -> Result<Vec<audit::Event>, Error> {
        self.allowed(call, id, Permission::ManagePolicy)?;
        Ok(self.store.audit(id, MAX_PAGE)?)
    }
}
