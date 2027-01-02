//! `POST /v1/projects/{id}/publish`, which reads the linked repository from GitHub at the commit asked about (its
//! files, its install scripts, and its `.vivianne` file) before the check in `review_api.rs` decides. Storage work
//! runs on a blocking thread; the GitHub reads run here.

use std::sync::Arc;

use vivianne_projects::model::ProjectId;
use vivianne_projects::review::PublishRequest;

use crate::answer::Incoming;
use crate::api::{Response, failure, refused};
use crate::backend::Backend;
use crate::page_answer::blocking;
use crate::review_api::{self, sha_for};
use crate::signin::SignIns;

fn which(request: &Incoming) -> Option<ProjectId> {
    let segments: Vec<&str> = request.path.split('/').filter(|s| !s.is_empty()).collect();
    match (request.method.as_str(), segments.as_slice()) {
        ("POST", ["v1", "projects", id, "publish"]) => Some(ProjectId((*id).to_owned())),
        _ => None,
    }
}

pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let id = which(request)?;
    Some(
        publish(db, sign_ins, now, request, id)
            .await
            .unwrap_or_else(|refusal| refusal),
    )
}

async fn publish<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
    id: ProjectId,
) -> Result<Response, Response> {
    let asked: PublishRequest = serde_json::from_slice(&request.body)
        .map_err(|_| failure(400, "say which commit was checked, and what was found"))?;
    let (at, kept) = (id.clone(), asked.clone());
    // Who may publish, and which repository and commit to read: decided before anything is asked of GitHub.
    let target = blocking(db, now, request, move |projects, call| {
        let project = projects.publisher(call, &at).map_err(|e| refused(&e))?;
        let sha = sha_for(&project, &kept)?;
        Ok(project.repository.map(|repo| (repo, sha)))
    })
    .await?;
    let facts = match (&target, sign_ins.github()) {
        (Some((repo, sha)), Some(github)) => match github.facts(repo, sha).await {
            Ok(facts) => Some(facts),
            Err(why) => {
                eprintln!("viv-hub: github check: {why}");
                None
            }
        },
        _ => None,
    };
    blocking(db, now, request, move |projects, call| {
        review_api::publish(projects, call, &id, asked, facts.as_ref())
    })
    .await
}
