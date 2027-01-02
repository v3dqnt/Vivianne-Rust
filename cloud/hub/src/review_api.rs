//! Publishing through the check (`POST /v1/projects/{id}/publish`), a project's latest check (`GET …/review`), the
//! reviewers' queue (`GET /v1/reviews`, `POST /v1/reviews/{id}`), and the gates that keep the older routes from
//! listing a project the check has not passed. What the check decides is `vivianne_projects::review`; reading the
//! repository from GitHub is `review_answer.rs`, which calls [`publish`] with what it read.

use serde_json::json;
use vivianne_projects::model::{Lifecycle, Project, ProjectId, Visibility};
use vivianne_projects::review::{
    Decision, MAX_FINDINGS, PublishRequest, RepoFacts, ReviewState, check, fingerprint,
    listing_findings, may_list, plain_sha, repository_findings, tidy_sent,
};
use vivianne_projects::service::{Call, Error, Projects};
use vivianne_projects::wire::Listing;

use crate::api::{Request, Response, body, failure, record, refused};
use crate::backend::Backend;
use crate::reviews::QUEUE;

const MAX_NOTE: usize = 500;

fn stored<T>(result: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    result.map_err(|e| refused(&e.into()))
}

fn ok(value: serde_json::Value) -> Response {
    Response {
        status: 200,
        body: value,
    }
}

/// The commit to check, when a repository is linked: a full id the app read from a pushed branch, or empty for the
/// default branch as it is now.
pub(crate) fn sha_for(project: &Project, asked: &PublishRequest) -> Result<String, Response> {
    match &project.repository {
        None => Ok(String::new()),
        Some(_) if asked.sha.is_empty() || plain_sha(&asked.sha) => Ok(asked.sha.clone()),
        Some(_) => Err(failure(400, "that is not a commit id")),
    }
}

/// Checks the project and, when nothing needs a reviewer, lists it. `facts` is what was read of the repository at
/// the commit asked about; `None` when it could not be read (or nothing could read it, as in tests).
pub fn publish<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    id: &ProjectId,
    asked: PublishRequest,
    facts: Option<&RepoFacts>,
) -> Result<Response, Response> {
    let project = projects.publisher(call, id).map_err(|e| refused(&e))?;
    // What was read names the commit when the default branch was asked for.
    let sha = match facts {
        Some(read) if !read.sha.is_empty() => read.sha.clone(),
        _ => sha_for(&project, &asked)?,
    };
    let sent = tidy_sent(asked.findings).map_err(|why| refused(&Error::Invalid(why)))?;
    let mut findings = listing_findings(&project);
    if project.repository.is_some() {
        findings.extend(repository_findings(id, facts));
    }
    findings.extend(sent);
    findings.truncate(MAX_FINDINGS * 2);
    let prior = stored(projects.store.review(id))?;
    let review = check(&project, prior.as_ref(), &sha, findings, call.now);
    stored(projects.store.save_review(id, &review))?;
    let mut project = project;
    if may_list(Some(&review), &project) {
        if project.lifecycle == Lifecycle::Draft {
            project = projects
                .set_lifecycle(call, id, Lifecycle::Active)
                .map_err(|e| refused(&e))?;
        }
        if project.visibility == Visibility::Private {
            project = projects
                .set_visibility(call, id, Visibility::Public)
                .map_err(|e| refused(&e))?;
        }
    }
    Ok(ok(json!({ "review": review, "project": record(&project) })))
}

/// Refuses a change that would list `project` (make it active and public) when its check does not allow it.
pub(crate) fn may_become<B: Backend>(
    db: &B,
    project: &Project,
    lifecycle: Lifecycle,
    visibility: Visibility,
) -> Result<(), Response> {
    let listed = lifecycle == Lifecycle::Active && visibility == Visibility::Public;
    let was = project.lifecycle == Lifecycle::Active && project.visibility == Visibility::Public;
    if !listed || was {
        return Ok(());
    }
    let review = stored(db.review(&project.id))?;
    if may_list(review.as_ref(), project) {
        Ok(())
    } else {
        Err(failure(
            409,
            "a project is listed after it is checked: publish it to have it checked",
        ))
    }
}

/// Refuses new words for a listed project that the check would hold, and keeps its check current otherwise.
pub(crate) fn may_reword(before: &Project, after: &Project) -> Result<(), Response> {
    let listed = before.lifecycle == Lifecycle::Active && before.visibility == Visibility::Public;
    if !listed {
        return Ok(());
    }
    if let Some(first) = listing_findings(after).first() {
        return Err(failure(
            422,
            &format!(
                "a listed project's words are checked, and these need a reviewer: {}",
                first.what
            ),
        ));
    }
    Ok(())
}

/// After new words passed [`may_reword`], the check that let the project be listed covers them too.
pub(crate) fn reworded<B: Backend>(db: &B, project: &Project) -> Result<(), Response> {
    if let Some(mut review) = stored(db.review(&project.id))?
        && matches!(review.state, ReviewState::Checked | ReviewState::Approved)
    {
        review.listing = fingerprint(project);
        stored(db.save_review(&project.id, &review))?;
    }
    Ok(())
}

/// `GET /v1/projects/{id}/review`: the latest check, for those who may publish.
pub(crate) fn latest<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    id: &ProjectId,
) -> Result<Response, Response> {
    projects.publisher(call, id).map_err(|e| refused(&e))?;
    let review = stored(projects.store.review(id))?;
    Ok(ok(json!({ "review": review })))
}

fn reviewer<B: Backend>(db: &B, call: &Call) -> Result<(), Response> {
    if db.reviewers().contains(&call.user) {
        Ok(())
    } else {
        Err(failure(403, "only a reviewer may do that"))
    }
}

/// `/v1/reviews…`: the held projects, and a reviewer's decision on one.
pub(crate) fn route<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    rest: &[&str],
    request: &Request<'_>,
) -> Result<Response, Response> {
    let db = projects.store;
    reviewer(db, call)?;
    match (request.method, rest) {
        ("GET", []) => {
            let mut items = Vec::new();
            for (id, review) in stored(db.held(QUEUE))? {
                if let Some(project) = stored(db.project(&id))? {
                    items.push(json!({ "project": record(&Listing::from(&project)), "repository": project.repository, "review": review }));
                }
            }
            Ok(ok(json!({ "held": items })))
        }
        ("POST", [id]) => {
            let decided: Decision = body(request)?;
            let id = ProjectId((*id).to_owned());
            let note: String = decided
                .note
                .chars()
                .filter(|c| !c.is_control() || *c == '\n')
                .take(MAX_NOTE)
                .collect();
            let mut review = stored(db.review(&id))?
                .ok_or_else(|| failure(404, "nothing is waiting for that project"))?;
            if review.state != ReviewState::Held {
                return Err(failure(409, "that check is not waiting for a reviewer"));
            }
            review.state = if decided.approve {
                ReviewState::Approved
            } else {
                ReviewState::Refused
            };
            review.decided_by = Some(call.user.clone());
            review.note = note;
            stored(db.save_review(&id, &review))?;
            Ok(ok(json!({ "review": review })))
        }
        _ => Err(failure(404, "there is no such call")),
    }
}
